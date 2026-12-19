// Sets up the environment Zotero's translate framework expects outside the
// Zotero client, the way zotero/translation-server does for Node: a global
// `Zotero` object, the vendored framework and utilities loaded onto it, and
// our own implementations of the pieces a consumer must provide
// (`Zotero.HTTP`, `Zotero.Translators`, `Zotero.Translate.ItemSaver`/
// `ItemGetter`, `Zotero.Debug`, `Zotero.Prefs`).
//
// The vendored files are CommonJS scripts that read and extend the global
// `Zotero`, so they are loaded with `require`, in dependency order, after the
// global exists.

import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { JSDOM } from "jsdom";
import { send, type HttpResponse } from "./http.ts";

const VENDOR = join(import.meta.dir, "..", "vendor", "zotero");
const TRANSLATE = join(VENDOR, "translate", "src");
const UTILITIES = join(VENDOR, "utilities");
const TRANSLATORS = join(VENDOR, "translators");

// Per-request timeout for translator HTTP calls. The overall deadline in
// main.ts cuts everything off earlier if needed.
const REQUEST_TIMEOUT_MS = 10_000;

const g = globalThis as any;

function debugEnabled(): boolean {
  return !!process.env.READER_BACKEND_DEBUG;
}

function log(message: unknown, level = 3) {
  if (!debugEnabled()) return;
  let text: string;
  if (typeof message === "string") text = message;
  else if (message instanceof Error) text = message.stack ?? String(message);
  else {
    try {
      text = JSON.stringify(message);
    } catch {
      text = String(message);
    }
  }
  // stdout carries only the reply; logs go to stderr.
  process.stderr.write(`zotero(${level}): ${text}\n`);
}

// Values the framework and utilities read through Zotero.Prefs. Everything
// else is undefined, which the callers treat as "off" (e.g. no snapshot
// downloads, no failure reports, titles not recapitalised).
const prefs: Record<string, unknown> = {
  capitalizeTitles: false,
  downloadAssociatedFiles: false,
  automaticSnapshots: false,
  reportTranslationFailure: false,
};

export interface Zotero {
  [key: string]: any;
}

let zotero: Zotero | undefined;

/** Builds the global `Zotero` once per process and returns it. */
export function loadZotero(): Zotero {
  if (zotero) return zotero;

  const Z: Zotero = {
    isNode: true,
    isServer: true,
    isConnector: false,
    isBookmarklet: false,
    isFx: false,
    locale: "en-US",
    version: "7.0.0",
    debug: (message: unknown, level?: number) => log(message, level),
    logError: (err: unknown) => log(err, 1),
    log: (message: unknown) => log(message, 1),
    setTimeout,
    getSystemInfo: async () => "",
  };
  g.Zotero = Z;
  // Referenced by the web/bookmarklet and export-to-file paths only.
  g.ZOTERO_CONFIG = { ID: "zotero", BOOKMARKLET_URL: "", REPOSITORY_URL: "" };

  Z.Prefs = {
    get: (pref: string) => prefs[pref],
    set: (pref: string, value: unknown) => void (prefs[pref] = value),
    clear: (pref: string) => void delete prefs[pref],
  };
  Z.Debug = {
    enabled: true,
    init() {},
    log: (message: unknown, level?: number) => log(message, level),
    filterStack: (stack: string) => stack,
  };

  // One jsdom window supplies the DOM globals translators use directly
  // (`new DOMParser()`, XPathResult constants). jsdom has native XPath, so no
  // XPath polyfill is needed.
  const dom = new JSDOM("<html></html>");
  g.DOMParser = dom.window.DOMParser;
  g.XMLSerializer = dom.window.XMLSerializer;
  g.XPathResult = dom.window.XPathResult;
  g.Node = dom.window.Node;

  Z.Promise = require(join(TRANSLATE, "promise.js"));

  const utilities = require(join(UTILITIES, "utilities.js"));
  Z.Utilities = {
    ...utilities,
    XRegExp: require(join(UTILITIES, "xregexp-all.js")),
    Item: require(join(UTILITIES, "utilities_item.js")),
  };
  require(join(UTILITIES, "xregexp-unicode-zotero.js"))(Z.Utilities.XRegExp);
  Z.Schema = require(join(UTILITIES, "schema.js"));
  Z.Schema.init(readFileSync(join(UTILITIES, "resource", "schema", "global", "schema.json"), "utf8"));
  Z.Date = require(join(UTILITIES, "date.js"));
  Z.Date.init(JSON.parse(readFileSync(join(UTILITIES, "resource", "dateFormats.json"), "utf8")));
  Z.OpenURL = require(join(UTILITIES, "openurl.js"));
  Object.assign(Z, require(join(UTILITIES, "cachedTypes.js")));
  Z.setTypeSchema(require(join(UTILITIES, "resource", "zoteroTypeSchemaData.js")));
  // Must come after Zotero.Utilities, Date and OpenURL exist: it builds its
  // prototype from them.
  Z.Utilities.Translate = require(join(TRANSLATE, "utilities_translate.js"));

  Z.HTTP = makeHttp();
  Z.Translator = require(join(TRANSLATE, "translator.js"));
  Z.Translators = makeTranslators(require(join(TRANSLATE, "translators.js")));

  const Translate = require(join(TRANSLATE, "translation", "translate.js"));
  Z.Translate = Translate;
  Translate.SandboxManager = require(join(TRANSLATE, "translation", "sandboxManager.js"));
  Translate.ItemSaver = ItemSaver;
  Translate.ItemGetter = ItemGetter;

  zotero = Z;
  return Z;
}

// ---------------------------------------------------------------------------
// Zotero.HTTP: the subset the framework and the vendored translators call,
// on top of http.ts.

class StatusError extends Error {
  status: number;
  responseText: string;
  xmlhttp: unknown;
  constructor(url: string, res: HttpResponse) {
    super(`HTTP request to ${url} rejected with status ${res.status}`);
    this.status = res.status;
    this.responseText = res.body;
  }
}

function isSuccess(status: number, successCodes: number[] | false | null | undefined): boolean {
  if (Array.isArray(successCodes)) return successCodes.includes(status);
  if (successCodes === false) return true;
  return status >= 200 && status < 300;
}

function isXmlType(contentType: string): boolean {
  const essence = contentType.split(";")[0]!.trim().toLowerCase();
  return essence.endsWith("/xml") || essence.endsWith("+xml");
}

function makeHttp() {
  const HTTP: any = {
    StatusError,
    UnexpectedStatusException: StatusError,
    TimeoutError: class TimeoutError extends Error {},
  };

  HTTP.request = async function (method: string, url: string, options: any = {}) {
    let body = options.body ?? null;
    const headers: Record<string, string> = { ...(options.headers ?? {}) };
    if (body != null && typeof body !== "string") body = JSON.stringify(body);
    if (body != null && !Object.keys(headers).some((h) => h.toLowerCase() === "content-type")) {
      headers["Content-Type"] = "application/x-www-form-urlencoded";
    }
    log(`HTTP ${method} ${url}`);
    const res = await send({
      method,
      url: new URL(url).href,
      headers,
      body,
      timeoutMs: options.timeout ?? REQUEST_TIMEOUT_MS,
    });
    if (!isSuccess(res.status, options.successCodes)) {
      throw new StatusError(url, res);
    }
    const contentType = res.headers["content-type"] ?? "";
    const xhr: any = {
      status: res.status,
      responseURL: res.url,
      responseText: res.body,
      response: res.body,
      getAllResponseHeaders: () =>
        Object.entries(res.headers)
          .map(([k, v]) => `${k}: ${v}\r\n`)
          .join(""),
      getResponseHeader: (name: string) => res.headers[name.toLowerCase()] ?? null,
    };
    const type = options.responseType || "text";
    if (type === "json") {
      xhr.response = JSON.parse(res.body);
    } else if (type === "document") {
      const dom = new JSDOM(res.body, {
        url: res.url,
        contentType: isXmlType(contentType) ? "application/xml" : "text/html",
      });
      xhr.response = dom.window.document;
    }
    return xhr;
  };

  HTTP.processDocuments = async function (urls: string | string[], processor: Function, options: any = {}) {
    const list = typeof urls === "string" ? [urls] : urls;
    const results = [];
    for (const url of list) {
      const xhr = await HTTP.request("GET", url, { responseType: "document", headers: options.headers });
      results.push(await processor(xhr.response, xhr.responseURL));
    }
    return results;
  };

  // Deprecated callback forms, still used by some translators (ZU.doGet).
  HTTP.doGet = function (url: string, onDone: Function, responseCharset?: string, _cookies?: unknown, headers?: object) {
    HTTP.request("GET", url, { headers, successCodes: false }).then(
      onDone,
      (e: any) => onDone({ status: e.status ?? 0, responseText: e.responseText ?? "" }),
    );
    return true;
  };
  HTTP.doPost = function (url: string, body: string, onDone: Function, headers?: object) {
    HTTP.request("POST", url, { body, headers, successCodes: false }).then(
      onDone,
      (e: any) => onDone({ status: e.status ?? 0, responseText: e.responseText ?? "" }),
    );
    return true;
  };
  return HTTP;
}

// ---------------------------------------------------------------------------
// Zotero.Translators: the translators vendored next to the framework, read
// from disk once, code included.

const TRANSLATOR_TYPES: Record<string, number> = { import: 1, export: 2, web: 4, search: 8 };

function makeTranslators(base: any) {
  const Z = g.Zotero;
  const byId: Record<string, any> = {};
  const byType: Record<string, any[]> = { import: [], export: [], web: [], search: [] };

  for (const file of readdirSync(TRANSLATORS).sort()) {
    if (!file.endsWith(".js")) continue;
    let code = readFileSync(join(TRANSLATORS, file), "utf8");
    if (code.charCodeAt(0) === 0xfeff) code = code.slice(1);
    // The metadata block is the leading JSON object, ending before the first
    // line that starts with "}" (same assumption translation-server makes).
    const end = code.indexOf("\n}");
    const info = JSON.parse(code.slice(0, end + 2));
    info.code = code;
    info.cacheCode = true;
    const translator = new Z.Translator(info);
    byId[translator.translatorID] = translator;
    for (const [type, bit] of Object.entries(TRANSLATOR_TYPES)) {
      if (translator.translatorType & bit) byType[type]!.push(translator);
    }
  }
  for (const list of Object.values(byType)) list.sort((a, b) => a.priority - b.priority);

  return Object.assign(base, {
    _initialized: true,
    init: async () => {},
    get: (id: string) => byId[id] ?? false,
    getAllForType: async (type: string) => (byType[type] ?? []).slice(),
    getCodeForTranslator: Z.Promise.method((translator: any) => {
      if (translator.code) return translator.code;
      throw new Error(`Code for translator ${translator.translatorID} is missing`);
    }),
    getWebTranslatorsForLocation: async () => [[], []],
  });
}

// ---------------------------------------------------------------------------
// Item saving/getting: nothing is stored; translated items are collected and
// handed back by translate(). Mirrors translation-server's translate_item.js.

function ItemSaver(this: any, _options: unknown) {
  this.items = [];
}
ItemSaver.ATTACHMENT_MODE_IGNORE = 0;
ItemSaver.ATTACHMENT_MODE_DOWNLOAD = 1;
ItemSaver.ATTACHMENT_MODE_FILE = 2;
ItemSaver.prototype.saveItems = async function (jsonItems: any[]) {
  this.items = this.items.concat(jsonItems);
  return jsonItems;
};
ItemSaver.prototype.saveCollection = function () {};

function ItemGetter(this: any) {
  this._itemsLeft = [];
  this._itemID = 1;
  this.legacy = false;
}
ItemGetter.prototype.setItems = function (items: any[]) {
  this._itemsLeft = items.slice();
  this.numItems = items.length;
};
ItemGetter.prototype.nextItem = function () {
  if (!this._itemsLeft.length) return false;
  let item = this._itemsLeft.shift();
  if (this.legacy) item = g.Zotero.Utilities.Item.itemToLegacyExportFormat(item);
  item.attachments ??= [];
  item.notes ??= [];
  // Export translators expect single-field creators as lastName + fieldMode 1.
  for (const creator of item.creators ?? []) {
    if (creator.name) {
      creator.lastName = creator.name;
      creator.firstName = "";
      delete creator.name;
      creator.fieldMode = 1;
    }
  }
  item.itemID = this._itemID++;
  return item;
};
ItemGetter.prototype.nextCollection = () => false;
ItemGetter.prototype.exportFiles = () => {};
Object.defineProperty(ItemGetter.prototype, "numItemsRemaining", {
  get() {
    return this._itemsLeft.length;
  },
});
