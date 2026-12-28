// The page on the site where the app can be tried (scripts/try.sh puts it together): a library with a
// paper, and a short story in the page's language. A phone, which has the reader alone, opens the
// paper at once.
//
// With ?read=story the story is what opens at once, anywhere. That is where each story's own address
// leads (/story/, /zh/story/ and so on: scripts/site-docs.py).
//
// Nothing of the app, nor a PDF, is downloaded until the browser has said that it draws with
// WebGPU. Without it the app would draw on the CPU, too slowly to judge it by, so the page says to
// use another browser instead.
//
// The app takes the PDFs as it takes one an installed copy is opened with: from
// globalThis.__readerPwa (src/pwa.rs), pwa.js's place in the browser app. This page can't be
// installed and keeps nothing for offline use, so it has no pwa.js or service worker.

(() => {
  // Fetched from arXiv, which lets any page read its PDFs, and not kept on the site: the paper's
  // licence lets arXiv hand it out, and nobody else.
  const PAPER = { name: "Attention Is All You Need.pdf", from: "https://arxiv.org/pdf/1706.03762" };

  const touch = matchMedia("(pointer: coarse)").matches;
  // Every language's words, put here by scripts/try.sh (scripts/site/try.json), with the folder of the
  // site that is in it, and its story: `story` is the PDF's name in the library, `bib` its entry.
  const WORDS = {};
  const story = (tag) => ({ name: WORDS[tag].story, from: `${WORDS[tag].home}story/story.pdf` });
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
  const asked = new URLSearchParams(location.search);
  const from = ours([asked.get("lang") ?? ""]);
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
  // What is fetched, by its name: "coming", "here" or "missing".
  const got = new Map();
  // The name of what opens as soon as it's here.
  const reading = asked.get("read") === "story";
  let wanted = reading ? story(lang).name : null;
  let opened = false;
  // The app has a library, not the reader alone.
  let library = false;
  globalThis.__readerPwa = {
    listen(f) {
      wake = f;
    },
    takeLaunched() {
      return files.splice(0);
    },
    /** Every language's story, for the library: the language, the PDF's name, its BibTeX. */
    stories() {
      library = true;
      fetchPdf(PAPER);
      fetchPdf(story(lang));
      say();
      return Object.entries(WORDS).map(([tag, w]) => [tag, w.story, w.bib]);
    },
    /** One is opened in the library and isn't in yet: whether it's still coming. */
    paperWanted(name) {
      wanted = name;
      say();
      return got.get(name) !== "missing";
    },
    /** One the library now has: whether to open it. */
    paperCame(name) {
      if (wanted !== name) return false;
      this.paperOpened();
      return true;
    },
    /** One is opened from the library: the card no longer says how. */
    paperOpened() {
      opened = true;
      wanted = null;
      say();
    },
    /** How much of the window's foot the card takes: the library's sidebar ends above it. So it does from
     *  the first frame, before the card shows. */
    cardHeight() {
      const card = document.getElementById("try");
      return card && !touch ? Math.ceil(innerHeight - card.getBoundingClientRect().top) + 8 : 0;
    },
    /** The app's language, as it starts and when another is chosen in its settings: the page's too, and
     *  the one it has when it's loaded again. */
    language(tag) {
      if (!WORDS[tag] || tag === lang) return;
      if (wanted === story(lang).name) wanted = story(tag).name;
      lang = tag;
      if (library) fetchPdf(story(tag));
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

  /** A PDF, once, under the name its item in the library has it (src/library/first_run/sample.rs). */
  function fetchPdf({ name, from }) {
    if (got.has(name)) return;
    got.set(name, "coming");
    fetch(from)
      .then((response) => {
        if (!response.ok) throw new Error(`${response.status} ${response.statusText}`);
        return response.arrayBuffer();
      })
      .then((buffer) => {
        files.push([name, new Uint8Array(buffer)]);
        got.set(name, "here");
        say();
        wake?.();
      })
      .catch((error) => {
        console.warn(`${name}: ${error}`);
        got.set(name, "missing");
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
  // What a phone opens; the rest once the app says it has a library to put it in.
  drawing.then((yes) => yes && fetchPdf(reading ? story(lang) : PAPER));
  // The browser had WebGPU and the app couldn't draw with it after all.
  let gave = false;
  addEventListener("runegpufallback", (event) => {
    event.preventDefault();
    if (gave) return;
    gave = true;
    unsupported();
  });

  /** The card's line: what this page is for, or that what was opened is missing. */
  function say() {
    const line = document.querySelector("#try p");
    if (!line) return;
    const missing = wanted && got.has(wanted) ? got.get(wanted) === "missing" : [...got.values()].every((x) => x === "missing") && got.size > 0;
    // The reader alone opens what comes by itself.
    line.textContent = missing ? (touch ? words.failed_touch : words.failed) : wanted && library ? words.coming : opened || !library ? words.read : words.try;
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
    put("#no .back", words.back, words.home);
    // Who came for the story can still read it.
    put("#no .pdf", words.pdf, story(lang).from);
    document.querySelector("#no .pdf")?.toggleAttribute("hidden", !reading);
    say();
  }

  document.addEventListener("DOMContentLoaded", () => {
    dress();
    document.querySelector("#try button").addEventListener("click", () => {
      document.getElementById("try").remove();
      wake?.();
    });
    drawing.then((yes) => {
      if (yes) document.head.append(document.getElementById("app-start").content.cloneNode(true));
      else unsupported();
    });
  });
  // Once the app is on screen.
  addEventListener("runepresent", () => document.getElementById("try")?.removeAttribute("hidden"), { once: true });
})();
