// The page on the site where the app can be tried (scripts/try.sh puts it together): a library of
// one paper, open at once.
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

  const zh = /^zh\b/i.test(navigator.languages?.[0] ?? navigator.language ?? "");
  const words = zh
    ? {
        opening: `正在打开 ${TITLE}`,
        try: "先读读看。完整的兰亭还能帮你收集和引用论文。",
        failed: "论文没取到。拖一篇你自己的 PDF 进来试试。",
        get: "免费下载",
        href: "/zh/download/",
        close: "关闭",
        no: "这个浏览器打不开兰亭",
        why: "在线试用需要 WebGPU，当前浏览器不支持。请换一个浏览器。",
        back: "返回首页",
        home: "/zh/",
      }
    : {
        opening: `Opening ${TITLE}`,
        try: "Have a read. The full app also collects and cites your papers.",
        failed: "The paper didn’t arrive. Drop in a PDF of your own.",
        get: "Download for free",
        href: "/download/",
        close: "Close",
        no: "Lanti can’t run in this browser",
        why: "Trying it online needs WebGPU, which this browser doesn’t support. Please use another browser.",
        back: "Back to the site",
        home: "/",
      };
  document.documentElement.lang = zh ? "zh" : "en";

  let files = [];
  let wake = null;
  let missing = false;
  globalThis.__readerPwa = {
    listen(f) {
      wake = f;
    },
    takeLaunched() {
      return files.splice(0);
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
    const layer = document.getElementById("no");
    layer.querySelector("h1").textContent = words.no;
    layer.querySelector("p").textContent = words.why;
    const back = layer.querySelector("a");
    back.textContent = words.back;
    back.href = words.home;
    layer.hidden = false;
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
    if (line) line.textContent = missing ? words.failed : words.try;
  }

  document.addEventListener("DOMContentLoaded", () => {
    document.getElementById("opening").textContent = words.opening;
    const card = document.getElementById("try");
    const get = card.querySelector("a");
    get.textContent = words.get;
    get.href = words.href;
    const close = card.querySelector("button");
    close.setAttribute("aria-label", words.close);
    close.addEventListener("click", () => card.remove());
    say();
    drawing.then((yes) => {
      if (yes) document.head.append(document.getElementById("app-start").content.cloneNode(true));
      else unsupported();
    });
  });
  // Once the app is on screen.
  addEventListener("runepresent", () => document.getElementById("try")?.removeAttribute("hidden"), { once: true });
})();
