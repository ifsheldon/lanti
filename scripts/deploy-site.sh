#!/usr/bin/env bash
# scripts/deploy-site.sh [--try DIR] [--prod | --check | --check-pages]
# Get the trial with scripts/try.sh first: a new one, or with --online the one that is on the site. Deploy
# to the existing project in the current Vercel scope, without linking this checkout or connecting Git.
# --check puts the files together and checks them, and deploys nothing; --check-pages does it without a
# trial. Every way of it asks GitHub for the files the download pages link to, and stops if one isn't
# there. The Site and Trial workflows (.github/workflows/{site,trial}.yml) run this too.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
export PATH="$HOME/.cargo/bin:$PATH"
. "$ROOT/scripts/brand.sh"

trial=$ROOT/target/try
environment=preview
while (($#)); do
  case $1 in
    --try) trial=${2:?--try needs a directory}; shift 2 ;;
    --prod) environment=production; shift ;;
    --check) environment=; shift ;;
    --check-pages) environment= trial=; shift ;;
    *) echo "Usage: $0 [--try DIR] [--prod | --check | --check-pages]" >&2; exit 2 ;;
  esac
done
if [[ -n $trial && ! -f "$trial/index.html" ]]; then
  echo "Missing $trial/index.html. Run scripts/try.sh first or pass --try DIR." >&2
  exit 1
fi

"${PYTHON:-python3}" - "$ROOT" "$trial" "$LOWER" "$environment" <<'PY'
import hashlib
import json
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

root, trial, project, environment = sys.argv[1:]
root = Path(root)
target = root / "target"
if target.is_symlink() or trial and target.is_relative_to(Path(trial).resolve()):
    sys.exit("Expected a local target directory outside the trial.")
target.mkdir(exist_ok=True)

# Keep the upload separate from the checkout, including local Vercel links.
def copy(source, dest):
    if source.is_symlink() or not source.is_dir():
        sys.exit(f"Expected a directory, got {source}")
    dest.mkdir()
    for path in source.iterdir():
        if path.name.startswith(".") or path.name in ("dist", "node_modules"):
            continue
        if path.is_symlink():
            sys.exit(f"Refusing to deploy a symlink: {path}")
        if path.is_dir():
            copy(path, dest / path.name)
        elif path.is_file():
            shutil.copyfile(path, dest / path.name)
        else:
            sys.exit(f"Expected a regular file, got {path}")

with tempfile.TemporaryDirectory(dir=target, prefix="deploy-") as tmp:
    site = Path(tmp) / "site"
    copy(root / "site", site)
    if trial:
        copy(Path(trial), site / "try")

    def require(name):
        path = site / name
        if not path.is_file() or not path.stat().st_size:
            sys.exit(f"Missing or empty deployment file: {name}")
        return path

    # English at the root, and a folder for each other language (scripts/site-docs.py).
    for lang in ("", *(f"{f.parent.name}/" for f in sorted(site.glob("*/llms.txt")))):
        for name in ("index.html", "docs/index.html", "download/index.html", "llms.txt", "llms-full.txt"):
            require(lang + name)
    for name in ("vercel.json", "install-cli.sh", "install-cli.ps1", "pics/share-en.png", "pics/share-zh.png"):
        require(name)

    if trial:
        for name in ("try.js", "boot.js", "app.js", "app.data"):
            require(f"try/{name}")
        # The next deployment takes the trial from the site by this list, so it has to be right.
        listed = json.loads(require("try/files.json").read_text(encoding="utf-8"))["files"]
        there = {p.relative_to(site / "try").as_posix(): p for p in (site / "try").rglob("*") if p.is_file()}
        del there["files.json"]
        wrong = [n for n in sorted(listed.keys() | there.keys()) if n not in there or hashlib.sha256(there[n].read_bytes()).hexdigest() != listed.get(n)]
        if wrong:
            sys.exit("These aren't as try/files.json lists them. Run scripts/try.sh again.\n" + "\n".join(wrong))
        # Check the exact binary requested by this page before caching it for a year.
        html = require("try/index.html").read_text(encoding="utf-8")
        match = re.search(r'<meta name="wasm-path" content="\./wasm/([0-9a-f]{64})/app_bg\.wasm">', html)
        if not match:
            sys.exit("Missing hashed WASM path in try/index.html. Run scripts/try.sh first.")
        digest = match[1]
        if listed.get(f"wasm/{digest}/app_bg.wasm") != digest:
            sys.exit(f"The WASM file try/index.html asks for isn't there, or is another: {digest}. Run scripts/try.sh again.")

    # The site isn't deployed with a release, and the version its pages name can be one that isn't out.
    def answer(url):
        for wait in (2, 5, None):
            try:
                with urllib.request.urlopen(urllib.request.Request(url, method="HEAD"), timeout=30) as r:
                    return r.status
            except urllib.error.HTTPError as e:
                if e.code < 500 and e.code != 429 or wait is None:
                    return e.code
            except OSError as e:
                if wait is None:
                    return e
            time.sleep(wait)

    links = sorted({l for page in site.rglob("*.html") for l in re.findall(r'https://github\.com/[^/"]+/[^/"]+/releases/[^"<\s]+', page.read_text(encoding="utf-8"))})
    with ThreadPoolExecutor(8) as pool:
        dead = [f"{url}: {got}" for url, got in zip(links, pool.map(answer, links)) if got != 200]
    if dead or not links:
        sys.exit("The site links to files that aren't in a published release:\n" + "\n".join(dead or ["(no link found)"]))

    size = sum(p.stat().st_size for p in site.rglob("*") if p.is_file())
    if size > 100_000_000:
        sys.exit(f"Upload is {size:,} bytes, over the 100 MB Hobby limit.")
    if not environment:
        print(f"{size:,} bytes, ready to deploy to {project}" + ("" if trial else ", without a trial"), file=sys.stderr)
        sys.exit()
    print(f"Deploying {size:,} bytes to {project} ({environment})", file=sys.stderr)
    # An explicit project avoids linking a new temporary directory on each run.
    result = subprocess.run(["vercel", "deploy", "--non-interactive",
                             "--project", project, "--environment", environment], cwd=site)
    sys.exit(result.returncode)
PY
