// Three parts play once when they come into view: the chart's columns rise, a chat with an agent goes
// on until its highlight appears on the page beside it, and a PDF is dropped into the window. Without
// this script each shows how it ends.
// `data-play` may give the wait before it starts, in milliseconds. What has to come into view is the
// part itself, or what is marked `data-watch` in it. A button `.again` in the part, or right after it,
// plays it again.
if (!matchMedia("(prefers-reduced-motion: reduce)").matches && "IntersectionObserver" in window) {
  const waiting = new Map();
  const watched = (el) => el.querySelector("[data-watch]") ?? el;
  const play = (el, wait) => {
    clearTimeout(waiting.get(el));
    waiting.set(el, setTimeout(() => {
      el.classList.replace("wait", "play");
      const again = el.querySelector(".again") ?? el.nextElementSibling;
      if (again?.matches(".again")) again.hidden = false;
    }, wait));
  };
  const seen = new IntersectionObserver((entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      seen.unobserve(e.target);
      const el = e.target.closest("[data-play]");
      play(el, Number(el.dataset.play) || 500);
    }
  }, { threshold: 0.55 });
  for (const el of document.querySelectorAll("[data-play]")) { el.classList.add("wait"); seen.observe(watched(el)); }
  for (const again of document.querySelectorAll(".again")) {
    again.addEventListener("click", () => {
      const el = again.closest("[data-play]") ?? again.previousElementSibling;
      el.classList.remove("play");
      el.classList.add("wait");
      // On a phone the chat is above the button, and starts before the picture changes.
      if (watched(el) !== el) watched(el).scrollIntoView({ block: "nearest", behavior: "smooth" });
      // Long enough to see that it went back: the highlight takes half a second to fade.
      play(el, 700);
    });
  }
}
