// The light and dark button. The page follows the system until the visitor picks the other theme;
// picking the system's own again goes back to following it. Loaded in the head, before anything is
// drawn, so a page never shows the wrong theme first.
{
  const root = document.documentElement;
  const system = matchMedia("(prefers-color-scheme: dark)");
  const DARK = "(prefers-color-scheme: dark)";
  let kept = null;
  try { kept = localStorage.getItem("theme"); } catch {}
  if (kept !== "light" && kept !== "dark") kept = null;
  const dark = () => (kept ? kept === "dark" : system.matches);

  // A picture's dark version is chosen by its media query, which only knows the system's theme:
  // with a theme picked, the query is swapped for one that always, or never, matches.
  const source = (s) => {
    s.dataset.media ??= s.media;
    if (!s.dataset.media.includes(DARK)) return;
    const want = kept ? s.dataset.media.replace(DARK, kept === "dark" ? "(min-width: 0)" : "(max-width: 0)") : s.dataset.media;
    if (s.media !== want) s.media = want;
  };
  const show = () => {
    if (kept) root.dataset.theme = kept; else delete root.dataset.theme;
    document.querySelectorAll("source").forEach(source);
    const b = document.querySelector(".theme");
    if (!b) return;
    b.hidden = false;
    b.classList.toggle("to-light", dark());
    b.setAttribute("aria-label", dark() ? b.dataset.light : b.dataset.dark);
    b.title = b.getAttribute("aria-label");
  };
  show();
  // Pictures are set as they are read, so the wrong one is never drawn. The browser may still
  // fetch the first of them ahead, by the system's theme.
  const reading = new MutationObserver(show);
  reading.observe(root, { childList: true, subtree: true });
  addEventListener("DOMContentLoaded", () => {
    reading.disconnect();
    show();
    document.querySelector(".theme").addEventListener("click", () => {
      const next = dark() ? "light" : "dark";
      kept = next === (system.matches ? "dark" : "light") ? null : next;
      try { kept ? localStorage.setItem("theme", kept) : localStorage.removeItem("theme"); } catch {}
      show();
    });
  });
  system.addEventListener("change", show);
}
