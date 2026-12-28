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
  const query = (s, theme) => {
    const own = (s.dataset.media ??= s.media);
    return theme ? own.replace(DARK, theme === "dark" ? "(min-width: 0)" : "(max-width: 0)") : own;
  };
  const source = (s) => {
    const want = query(s, kept);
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
  // The pictures on the screen as the other theme has them, fetched before it is shown: they would
  // change after everything else.
  const others = () => {
    const other = dark() ? "light" : "dark";
    const seen = [...document.querySelectorAll("picture")].filter((p) => {
      const r = p.getBoundingClientRect();
      return r.bottom > 0 && r.top < innerHeight;
    });
    return Promise.all(seen.map((p) => {
      const s = [...p.querySelectorAll("source")].find((s) => matchMedia(query(s, other)).matches);
      const picture = new Image();
      picture.src = s ? s.srcset : p.querySelector("img").src;
      return picture.decode().catch(() => {});
    }));
  };
  show();
  // Pictures are set as they are read, so the wrong one is never drawn. The browser may still
  // fetch the first of them ahead, by the system's theme.
  const reading = new MutationObserver(show);
  reading.observe(root, { childList: true, subtree: true });
  addEventListener("DOMContentLoaded", () => {
    reading.disconnect();
    show();
    const button = document.querySelector(".theme");
    button.addEventListener("pointerenter", others);
    button.addEventListener("click", async () => {
      // A slow network isn't waited for.
      await Promise.race([others(), new Promise((r) => setTimeout(r, 300))]);
      const next = dark() ? "light" : "dark";
      kept = next === (system.matches ? "dark" : "light") ? null : next;
      try { kept ? localStorage.setItem("theme", kept) : localStorage.removeItem("theme"); } catch {}
      // How it turns is in style.css.
      if (document.startViewTransition) document.startViewTransition(show); else show();
    });
  });
  system.addEventListener("change", show);
}
