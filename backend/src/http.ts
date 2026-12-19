// The one place that talks to the network. Everything outgoing (the Zotero
// translators' requests included, through the `Zotero.HTTP` adapter in
// zotero.ts) goes through `send`.
//
// Record/replay: with READER_BACKEND_FIXTURES=<dir> requests are answered from
// recordings in <dir> and the network is never touched; a missing recording is
// an error. With READER_BACKEND_RECORD=1 as well, the real request is made and
// its reply written to <dir>.

import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";

export interface HttpRequest {
  method: string;
  url: string;
  headers: Record<string, string>;
  body?: string | null;
  timeoutMs: number;
}

export interface HttpResponse {
  status: number;
  /** Final URL after redirects. */
  url: string;
  /** Lower-case names. Only content-type survives a recording. */
  headers: Record<string, string>;
  body: string;
}

/** The request never got an HTTP reply: DNS, connection, timeout, abort. */
export class NetworkError extends Error {}

/** A recording that replay mode needed and could not find. */
export class MissingRecordingError extends Error {}

/**
 * What happened on the wire during this process, so that "no translator found
 * anything" can be told apart from "the sources could not be reached": the
 * translate framework swallows per-translator failures and only reports that
 * no items came back.
 */
export const wire = {
  networkFailures: 0,
  serverErrors: 0, // 5xx and 429
  missingRecordings: 0,
  /** Message for the first missing recording, kept because the framework swallows the error. */
  firstMissing: "",
};

// Generic client string; deliberately no contact address or user data.
const USER_AGENT = "reader-backend/0.1 (bibliographic identifier lookup)";

// Responses larger than this are refused (a metadata record is a few KB).
const MAX_BODY_BYTES = 5 * 1024 * 1024;

let deadlineSignal: AbortSignal | undefined;

/** Abort every request in flight (and refuse new ones) once `signal` fires. */
export function setDeadline(signal: AbortSignal) {
  deadlineSignal = signal;
}

function fixturesDir(): string | undefined {
  return process.env.READER_BACKEND_FIXTURES || undefined;
}

function recording(): boolean {
  return process.env.READER_BACKEND_RECORD === "1";
}

/** Recording file name: readable host prefix plus a hash of what identifies the request. */
export function recordingName(method: string, url: string, body?: string | null): string {
  const host = (() => {
    try {
      return new URL(url).hostname;
    } catch {
      return "invalid";
    }
  })();
  const hash = createHash("sha256")
    .update(`${method.toUpperCase()} ${url}\n${body ?? ""}`)
    .digest("hex")
    .slice(0, 16);
  return `${host}-${hash}.json`;
}

interface Recording {
  request: { method: string; url: string; body?: string };
  response: HttpResponse;
}

export async function send(req: HttpRequest): Promise<HttpResponse> {
  const dir = fixturesDir();
  if (dir && !recording()) {
    return replay(dir, req);
  }
  const res = await live(req);
  if (res.status >= 500 || res.status === 429) wire.serverErrors++;
  if (dir) {
    mkdirSync(dir, { recursive: true });
    const rec: Recording = {
      request: { method: req.method.toUpperCase(), url: req.url, ...(req.body ? { body: req.body } : {}) },
      response: res,
    };
    writeFileSync(join(dir, recordingName(req.method, req.url, req.body)), JSON.stringify(rec, null, 1) + "\n");
  }
  return res;
}

function replay(dir: string, req: HttpRequest): HttpResponse {
  const file = join(dir, recordingName(req.method, req.url, req.body));
  if (!existsSync(file)) {
    const message = `no recording for ${req.method} ${req.url} (${file})`;
    if (!wire.missingRecordings++) wire.firstMissing = message;
    throw new MissingRecordingError(message);
  }
  const rec = JSON.parse(readFileSync(file, "utf8")) as Recording;
  if (rec.response.status >= 500 || rec.response.status === 429) wire.serverErrors++;
  return rec.response;
}

async function live(req: HttpRequest): Promise<HttpResponse> {
  const signals = [AbortSignal.timeout(req.timeoutMs)];
  if (deadlineSignal) signals.push(deadlineSignal);
  const headers: Record<string, string> = { "User-Agent": USER_AGENT, Accept: "*/*", ...req.headers };
  let res: Response;
  try {
    res = await fetch(req.url, {
      method: req.method,
      headers,
      body: req.body ?? undefined,
      redirect: "follow",
      signal: AbortSignal.any(signals),
    });
  } catch (e) {
    wire.networkFailures++;
    throw new NetworkError(`${req.method} ${req.url}: ${(e as Error).message}`);
  }
  let bytes: ArrayBuffer;
  try {
    const declared = Number(res.headers.get("content-length") ?? "0");
    if (declared > MAX_BODY_BYTES) throw new Error("response too large");
    bytes = await res.arrayBuffer();
    if (bytes.byteLength > MAX_BODY_BYTES) throw new Error("response too large");
  } catch (e) {
    wire.networkFailures++;
    throw new NetworkError(`${req.method} ${req.url}: ${(e as Error).message}`);
  }
  const contentType = res.headers.get("content-type") ?? "";
  return {
    status: res.status,
    url: res.url || req.url,
    headers: contentType ? { "content-type": contentType } : {},
    body: decode(bytes, contentType),
  };
}

function decode(bytes: ArrayBuffer, contentType: string): string {
  const charset = /charset="?([^";\s]+)/i.exec(contentType)?.[1];
  try {
    return new TextDecoder(charset || "utf-8").decode(bytes);
  } catch {
    // Unknown label: the sources used here all send UTF-8.
    return new TextDecoder("utf-8").decode(bytes);
  }
}
