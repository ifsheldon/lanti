// The page on the site where the app can be tried (scripts/try.sh puts it together): a library of
// one paper. A phone, which has the reader alone, opens it at once.
//
// Nothing of the app, nor the paper, is downloaded until the browser has said that it draws with
// WebGPU. Without it the app would draw on the CPU, too slowly to judge it by, so the page says to
// use another browser instead.
//
// The app takes the paper as it takes a PDF an installed copy is opened with: from
// globalThis.__readerPwa (src/pwa.rs), pwa.js's place in the browser app. This page can't be
// installed and keeps nothing for offline use, so it has no pwa.js or service worker.

(() => {
  // Fetched from arXiv, which lets any page read its PDFs, and not kept on the site: the paper's
  // licence lets arXiv hand it out, and nobody else.
  const PAPER = "https://arxiv.org/pdf/1706.03762";
  const TITLE = "Attention Is All You Need";

  const touch = matchMedia("(pointer: coarse)").matches;
  // Every language's words, put here by scripts/try.sh (scripts/site/try.json), with the folder of the
  // site that is in it.
  const WORDS = {};
  const written = (tag) => {
    const { language, script } = new Intl.Locale(tag).maximize();
    return language === "zh" ? language + script : language;
  };
  const ours = (tags) => {
    for (const tag of tags) {
      try {
        const found = Object.keys(WORDS).find((t) => written(t) === written(tag));
        if (found) return found;
      } catch {}
    }
  };
  // The app's own setting, where it keeps it (src/store/web.rs), read by boot.js too.
  const KEY = `reader-app:${new URL("./", document.baseURI).pathname}:settings:v1`;
  const LINE = /^language\s*=\s*"([^"]*)".*$/m;
  const kept = () => {
    try {
      return localStorage.getItem(KEY) ?? "";
    } catch {
      return "";
    }
  };
  // The site's pages lead here with their own language (scripts/site-docs.py), and the app is set to
  // it. Come upon some other way: the language chosen in the app before, else the browser's.
  const from = ours([new URLSearchParams(location.search).get("lang") ?? ""]);
  if (from) {
    const line = `language = "${from}"`;
    const text = kept();
    try {
      localStorage.setItem(KEY, LINE.test(text) ? text.replace(LINE, line) : `${line}\n${text || "version = 1\n"}`);
    } catch {}
  }
  let lang = from ?? ours([LINE.exec(kept())?.[1] ?? "", ...(navigator.languages ?? [navigator.language])]) ?? "en";
  let words = WORDS[lang];
  document.documentElement.lang = lang;

  let files = [];
  let wake = null;
  let missing = false;
  let wanted = false;
  let opened = false;
  globalThis.__readerPwa = {
    listen(f) {
      wake = f;
    },
    takeLaunched() {
      return files.splice(0);
    },
    /** The paper is opened in the library and isn't in yet: whether it's still coming. */
    paperWanted() {
      wanted = !missing;
      say();
      return wanted;
    },
    /** The paper is opened from the library: the card no longer says how. */
    paperOpened() {
      opened = true;
      say();
    },
    /** The app's language, as it starts and when another is chosen in its settings: the page's too, and
     *  the one it has when it's loaded again. */
    language(tag) {
      if (!WORDS[tag] || tag === lang) return;
      lang = tag;
      words = WORDS[tag];
      document.documentElement.lang = tag;
      const here = new URL(location.href);
      if (here.searchParams.has("lang")) {
        here.searchParams.set("lang", tag);
        history.replaceState(history.state, "", here);
      }
      dress();
    },
    state: () => ({ phase: "idle", version: "", next: null, error: null }),
  };

  /** The paper, under the name the library's one item has it (src/library/sample.rs). */
  function paper() {
    fetch(PAPER)
      .then((response) => {
        if (!response.ok) throw new Error(`${response.status} ${response.statusText}`);
        return response.arrayBuffer();
      })
      .then((buffer) => {
        files.push([`${TITLE}.pdf`, new Uint8Array(buffer)]);
        opened ||= wanted;
        wanted = false;
        say();
        wake?.();
      })
      .catch((error) => {
        console.warn(`the paper: ${error}`);
        missing = true;
        say();
      });
  }

  /** Whether the browser draws with WebGPU, on a graphics card rather than one it imitates. */
  async function draws() {
    try {
      const adapter = await navigator.gpu?.requestAdapter();
      return adapter != null && !(adapter.info?.isFallbackAdapter ?? adapter.isFallbackAdapter);
    } catch {
      return false;
    }
  }

  /** In the app's place: what the browser is missing. */
  function unsupported() {
    document.getElementById("boot")?.remove();
    document.getElementById("try")?.remove();
    document.getElementById("home").remove();
    document.getElementById("no").hidden = false;
  }

  const drawing = draws();
  drawing.then((yes) => yes && paper());
  // The browser had WebGPU and the app couldn't draw with it after all.
  let gave = false;
  addEventListener("runegpufallback", (event) => {
    event.preventDefault();
    if (gave) return;
    gave = true;
    unsupported();
  });

  /** The card's line: what this page is for, or that the paper is missing. */
  function say() {
    const line = document.querySelector("#try p");
    if (!line) return;
    line.textContent = missing ? (touch ? words.failed_touch : words.failed) : wanted ? words.coming : opened ? words.read : words.try;
    line.parentElement.classList.toggle("missing", missing);
  }

  /** The page's words and links, in its language, in what is still there of it. */
  function dress() {
    const put = (at, text, href) => {
      const el = document.querySelector(at);
      if (el) el.textContent = text;
      if (el && href) el.href = href;
    };
    for (const id of ["home", "try", "no"]) document.getElementById(id)?.setAttribute("dir", lang === "ar" ? "rtl" : "ltr");
    put("#opening", words.opening);
    document.getElementById("home")?.setAttribute("href", words.home);
    put("#home span", words.way);
    put("#try a", words.get, `${words.home}download/`);
    document.querySelector("#try button")?.setAttribute("aria-label", words.close);
    put("#no h1", words.no);
    put("#no p", words.why);
    put("#no a", words.back, words.home);
    say();
  }

  document.addEventListener("DOMContentLoaded", () => {
    dress();
    document.querySelector("#try button").addEventListener("click", () => document.getElementById("try").remove());
    drawing.then((yes) => {
      if (yes) document.head.append(document.getElementById("app-start").content.cloneNode(true));
      else unsupported();
    });
  });
  // Once the app is on screen.
  addEventListener("runepresent", () => document.getElementById("try")?.removeAttribute("hidden"), { once: true });
})();
