// The page on the site where the reader can be tried (scripts/try.sh puts it together): one paper,
// open at once. A classic script at the top of the head, so the paper starts downloading beside the
// app and is usually in first.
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
      }
    : {
        opening: `Opening ${TITLE}`,
        try: "Have a read. The full app also collects and cites your papers.",
        failed: "The paper didn’t arrive. Drop in a PDF of your own.",
        get: "Download for free",
        href: "/download/",
        close: "Close",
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
  });
  // Once the app is on screen.
  addEventListener("runepresent", () => document.getElementById("try")?.removeAttribute("hidden"), { once: true });
})();
