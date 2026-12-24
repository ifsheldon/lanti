// The button on a command that copies it. Without this script, or where the page may not write to the
// clipboard, there is no button and the text is selected by hand.
if (navigator.clipboard) {
  const zh = document.documentElement.lang.startsWith("zh");
  const COPY = zh ? "复制" : "Copy", COPIED = zh ? "已复制" : "Copied", FAILED = zh ? "没能复制" : "Couldn’t copy";
  const icon = (d) => `<svg viewBox="0 0 24 24" aria-hidden="true">${d}</svg>`;
  const sheets = icon('<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V6a2 2 0 0 1 2-2h8"/>');
  const tick = icon('<path d="m5 12.5 4.5 4.5L19 7.5"/>');
  for (const pre of document.querySelectorAll("pre.run")) {
    // Around the block, not in it: a long command scrolls under the button
    const box = document.createElement("div");
    box.className = "copy";
    pre.replaceWith(box);
    const b = document.createElement("button");
    b.type = "button";
    const say = (words, picture) => { b.innerHTML = picture; b.title = words; b.setAttribute("aria-label", words); };
    say(COPY, sheets);
    box.append(pre, b);
    let back;
    b.addEventListener("click", async () => {
      let done = true;
      try { await navigator.clipboard.writeText(pre.textContent.trim()); } catch { done = false; }
      say(done ? COPIED : FAILED, done ? tick : sheets);
      clearTimeout(back);
      back = setTimeout(say, 2000, COPY, sheets);
    });
  }
}
