// Beside the button that lists the languages, the name of the one the visitor's browser is set to, when
// this page isn't in it: a link to this same page, never a jump on its own. Loaded in the head and put
// in as the row is read: a moment later, and the words before it would jump aside on every page.
{
  const parts = (tag) => { const { language, script } = new Intl.Locale(tag).maximize(); return language + (language === "zh" ? script : ""); };
  const name = () => {
    const links = [...document.querySelectorAll("#languages a")];
    const here = parts(document.documentElement.lang);
    for (const wanted of navigator.languages ?? []) {
      let tag;
      try { tag = parts(wanted); } catch { continue; }
      if (tag === here) break;
      const found = links.find((a) => parts(a.lang) === tag);
      if (!found) continue;
      const link = found.cloneNode(true);
      link.className = "yours";
      document.querySelector(".languages").before(link);
      break;
    }
  };
  const reading = new MutationObserver(() => {
    // What comes after the list is there, so the whole list is.
    if (!document.querySelector("header .theme")) return;
    reading.disconnect();
    name();
  });
  reading.observe(document.documentElement, { childList: true, subtree: true });
}
