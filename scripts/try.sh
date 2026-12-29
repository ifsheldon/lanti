#!/usr/bin/env bash
# The page on the site where the reader can be tried, served at /try/ beside site/: the browser
# build (scripts/web.sh) with a library of a paper and a short story (scripts/site-stories.sh), and
# none of what only an app of its own needs (the first visit's notice, installing, offline use,
# Google Drive, text recognition).
#   scripts/try.sh                 # into target/try
#   scripts/try.sh --out D
#   scripts/try.sh --from B        # from a browser build already in B, which is left as it is
#   scripts/try.sh --online        # not a new one: the one that is online now, as it is
#   scripts/try.sh --online --site U   # online at another address than the website's, to try this on
#
# The site is deployed whole, and compiling the trial takes half an hour, so what is online is also
# where it is kept: files.json lists its files with their checksums, and the commit it is from.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
out=target/try from= online= site=
while (($#)); do
  case $1 in
    --out) out=${2:?--out needs a directory}; shift 2 ;;
    --from) from=${2:?--from needs a directory}; shift 2 ;;
    --online) online=1; shift ;;
    --site) site=${2:?--site needs an address}; shift 2 ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
done
if [[ -n $online ]]; then
  [[ -z $from ]] || { echo "--online takes the trial as it is, so there is nothing to make it --from" >&2; exit 2; }
  site=${site:-$(sed -n 's/^pub const WEBSITE: &str = "\(.*\)";/\1/p' apps/desktop/src/brand.rs)}
  exec python3 - "${site:?no WEBSITE in brand.rs}/try/" "$out" <<'PY'
import hashlib, json, pathlib, shutil, sys, tempfile, time, urllib.error, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor
base, out = sys.argv[1], pathlib.Path(sys.argv[2])
if out.exists() and not (out / "try.js").exists():
    sys.exit(f"{out} is there and isn't a page this script made")
def get(name):
    url = base + urllib.parse.quote(name)
    for wait in (2, 5, None):
        try:
            with urllib.request.urlopen(url, timeout=120) as r:
                return r.read()
        except OSError as e:
            if wait is None or isinstance(e, urllib.error.HTTPError) and e.code == 404:
                sys.exit(f"{url}: {e}" + ("\nThe trial online has no list of its files: deploy the site with a new one first." if name == "files.json" else ""))
        time.sleep(wait)
listing = get("files.json")
trial = json.loads(listing)
out.parent.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory(dir=out.parent, prefix="try-") as tmp:
    tmp = pathlib.Path(tmp).resolve()
    def fetch(entry):
        name, sum_ = entry
        path = (tmp / name).resolve()
        if not path.is_relative_to(tmp):
            sys.exit(f"files.json names a file outside the trial: {name}")
        data = get(name)
        if hashlib.sha256(data).hexdigest() != sum_:
            sys.exit(f"{base}{name} isn't the file files.json lists")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    with ThreadPoolExecutor(8) as pool:
        list(pool.map(fetch, trial["files"].items()))
    (tmp / "files.json").write_bytes(listing)
    if out.exists():
        shutil.rmtree(out)
    shutil.copytree(tmp, out)
print(f"{out}: the trial that is online, of {trial['commit']}, {len(trial['files'])} files")
PY
fi
if [[ -z $from ]]; then
  from=target/web
  # The signing code's C (ring) is packed for the linker by `ar`, and macOS's own makes an empty
  # archive of WebAssembly objects, which only shows as missing symbols minutes later.
  if [[ $(uname) == Darwin && -z ${AR_wasm32_unknown_unknown:-} ]]; then
    sysroot=$("${CARGO_HOME:-$HOME/.cargo}/bin/rustc" --print sysroot)
    ar=$(find "$sysroot/lib/rustlib" -name llvm-ar | head -n 1)
    [[ -n $ar ]] || { echo "llvm-ar is missing: rustup component add llvm-tools" >&2; exit 1; }
    export AR_wasm32_unknown_unknown=$ar
  fi
  bash scripts/web.sh --opt --out "$from"
fi
python3 - "$from" "$out" "$(git rev-parse HEAD)" <<'PY'
import hashlib, html, json, pathlib, re, shutil, sys
src, out = map(pathlib.Path, sys.argv[1:3])
web = pathlib.Path("apps/desktop/assets/web")
if out.exists() and not (out / "try.js").exists():
    sys.exit(f"{out} is there and isn't a page this script made")
if out.exists():
    shutil.rmtree(out)
# Of the icons only icon-512.png, which the About window fetches.
shutil.copytree(src, out, ignore=shutil.ignore_patterns(
    "ocr", ".*", "*.d.ts", "*.br", "notice.js", "pwa.js", "sw.js", "drive.js", "manifest.webmanifest", "icon-[!5]*.png", "apple-touch-icon.png", "favicon.svg"))
# The page's words, those the site's own pages have among them (scripts/site-docs.py).
site = pathlib.Path("scripts/site")
folder = lambda tag: {"en": "/", "zh-Hans": "/zh/"}.get(tag, f"/{tag.lower()}/")
words = json.loads((site / "try.json").read_text(encoding="utf-8"))
# One language there is one here, in the app and on the site: each opens the other in its own.
app = {"en", *json.loads(re.search(r"^const LOCALES = (\[.*?\]);", (web / "boot.js").read_text(encoding="utf-8"), re.M).group(1))}
pages = set(re.findall(r'<a href="[^"]*" lang="([^"]+)" hreflang=', pathlib.Path("site/index.html").read_text(encoding="utf-8")))
if not words.keys() == app == pages:
    sys.exit(f"the languages differ: try.json {sorted(words)}, the app {sorted(app)}, the site {sorted(pages)}")
for tag, w in words.items():
    bib = pathlib.Path(f"site{folder(tag)}story/story.bib").read_text(encoding="utf-8")
    title = re.sub(r"[{}]", "", re.search(r"^\s*title = \{(.*)\},?$", bib, re.M)[1])
    w |= {"get": html.unescape(json.loads((site / f"{tag}.json").read_text(encoding="utf-8"))["get"]), "home": folder(tag), "story": f"{title}.pdf", "bib": bib}
# The library tells them apart by the name.
if len({w["story"] for w in words.values()}) != len(words) or any("/" in w["story"] for w in words.values()):
    sys.exit(f"the stories need titles of their own, without a slash: {[w['story'] for w in words.values()]}")
script = (web / "try.js").read_text(encoding="utf-8")
if script.count("const WORDS = {};") != 1:
    sys.exit("try.js: the place for its words isn't there")
(out / "try.js").write_text(script.replace("const WORDS = {};", f"const WORDS = {json.dumps(words, ensure_ascii=False)};"), encoding="utf-8")
page = (out / "index.html").read_text(encoding="utf-8")
def swap(pattern, to, n=1):
    """Every change must find its place: a merge that moves one stops the build here."""
    global page
    page, found = re.subn(pattern, lambda _: to, page, flags=re.S)
    if found != n:
        sys.exit(f"index.html: {pattern!r} found {found} times, not {n}")
swap(r'<link rel="(?:manifest|icon|apple-touch-icon)"[^>]*>\n', "", 5)
swap(r'<script type="module" src="./pwa.js"></script>\n', "")
swap(r'<script src="./notice.js"></script>\n', "")
swap(r'<div id="notice".*</div>\n(?=</html>)', (web / "try.html").read_text(encoding="utf-8"))
swap(r'(?<=<meta charset="utf-8">\n)', '<script src="./try.js"></script>\n<link rel="icon" href="/favicon.svg" type="image/svg+xml">\n')
swap(r'</style>\n(?=<div id="boot">)', (web / "try.css").read_text(encoding="utf-8") + "</style>\n")
# What starts the app's download waits in a template until try.js knows the browser can draw it.
starts = r'<script type="module" src="./boot.js"></script>\n|<link rel="(?:preload|modulepreload)"[^>]*>\n'
app = "".join(re.findall(starts, page))
if 'app_bg.wasm' not in app or 'src="./boot.js"' not in app or './app.js' not in app:
    sys.exit("index.html: what starts the app isn't where it was")
page = re.sub(starts, "", page)
swap(r'(?=</html>)', f'<template id="app-start">\n{app}</template>\n')
# The mark and the name as the site draws them, in place of the icon.
name = lambda f: re.search(r'<a class="name"[^>]*>(<svg.*?</svg>)</a>', pathlib.Path(f).read_text(encoding="utf-8")).group(1)
swap(r'<img src="data:[^>]*>', f'<div id="name"><span lang="zh-Hans">{name("site/zh/index.html")}</span><span lang="en">{name("site/index.html")}</span></div>')
swap(r'(?<=<div id="note" aria-hidden="true">Loading</div>\n)', '      <div id="opening"></div>\n')
(out / "index.html").write_text(page, encoding="utf-8")
files = {f.relative_to(out).as_posix(): hashlib.sha256(f.read_bytes()).hexdigest() for f in sorted(out.rglob("*")) if f.is_file()}
(out / "files.json").write_text(json.dumps({"commit": sys.argv[3], "files": files}, indent=1) + "\n", encoding="utf-8")
print(f"{out}: {sum(f.stat().st_size for f in out.rglob('*') if f.is_file()):,} bytes")
PY
