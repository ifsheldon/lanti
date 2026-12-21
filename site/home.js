// Three pictures play once when they come into view: the chart's columns rise, the agent's highlight
// appears, and a PDF is dropped into the window. Without this script each shows how it ends.
// `data-play` may give the wait before it starts, in milliseconds.
if (!matchMedia("(prefers-reduced-motion: reduce)").matches && "IntersectionObserver" in window) {
  const seen = new IntersectionObserver((entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      seen.unobserve(e.target);
      setTimeout(() => { e.target.classList.remove("wait"); e.target.classList.add("play"); }, Number(e.target.dataset.play) || 500);
    }
  }, { threshold: 0.55 });
  for (const el of document.querySelectorAll("[data-play]")) { el.classList.add("wait"); seen.observe(el); }
}
