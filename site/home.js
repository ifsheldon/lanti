// Two pictures play once when they come into view: the agent's highlight appears, and a PDF is
// dropped into the window. Without this script both show how they end.
if (!matchMedia("(prefers-reduced-motion: reduce)").matches && "IntersectionObserver" in window) {
  const seen = new IntersectionObserver((entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      seen.unobserve(e.target);
      setTimeout(() => { e.target.classList.remove("wait"); e.target.classList.add("play"); }, 500);
    }
  }, { threshold: 0.55 });
  for (const el of document.querySelectorAll("[data-play]")) { el.classList.add("wait"); seen.observe(el); }
}
