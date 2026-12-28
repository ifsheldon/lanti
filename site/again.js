// A link to the page that is open goes back to its top. Loading the page again would change nothing.
addEventListener("click", (e) => {
  const link = e.target.closest?.("a[href]");
  if (!link || link.hash || link.target || e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
  if (link.href !== location.href.split("#")[0]) return;
  e.preventDefault();
  if (location.hash) history.pushState(null, "", link.href);
  scrollTo({ top: 0 });
});
