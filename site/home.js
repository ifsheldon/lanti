// Three pictures play once when they come into view: the chart's columns rise, the agent's highlight
// appears, and a PDF is dropped into the window. Without this script each shows how it ends.
// `data-play` may give the wait before it starts, in milliseconds. A picture followed by a button
// `.again` plays again when it's pressed.
if (!matchMedia("(prefers-reduced-motion: reduce)").matches && "IntersectionObserver" in window) {
  const waiting = new Map();
  const play = (el, wait) => {
    clearTimeout(waiting.get(el));
    waiting.set(el, setTimeout(() => {
      el.classList.replace("wait", "play");
      const again = el.nextElementSibling;
      if (again?.matches(".again")) again.hidden = false;
    }, wait));
  };
  const seen = new IntersectionObserver((entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      seen.unobserve(e.target);
      play(e.target, Number(e.target.dataset.play) || 500);
    }
  }, { threshold: 0.55 });
  for (const el of document.querySelectorAll("[data-play]")) { el.classList.add("wait"); seen.observe(el); }
  for (const again of document.querySelectorAll(".again")) {
    again.addEventListener("click", () => {
      const el = again.previousElementSibling;
      el.classList.remove("play");
      el.classList.add("wait");
      // Long enough to see that it went back: the highlight takes half a second to fade.
      play(el, 700);
    });
  }
}
