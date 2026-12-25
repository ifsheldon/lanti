#!/usr/bin/env bash
# scripts/deploy-site.sh [--try DIR] [--prod | --check]
# Build the trial with scripts/try.sh first. Deploy to the existing project in
# the current Vercel scope, without linking this checkout or connecting Git.
# --check puts the files together and checks them, and deploys nothing. The Site workflow
# (.github/workflows/site.yml) runs this too.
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
    *) echo "Usage: $0 [--try DIR] [--prod | --check]" >&2; exit 2 ;;
  esac
done
if [[ ! -f "$trial/index.html" ]]; then
  echo "Missing $trial/index.html. Run scripts/try.sh first or pass --try DIR." >&2
  exit 1
fi

"${PYTHON:-python3}" - "$ROOT" "$trial" "$LOWER" "$environment" <<'PY'
import hashlib
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

root, trial, project, environment = sys.argv[1:]
root = Path(root)
target = root / "target"
if target.is_symlink() or target.is_relative_to(Path(trial).resolve()):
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
    for name in ("vercel.json", "install-cli.sh", "install-cli.ps1", "pics/share-en.png", "pics/share-zh.png", "try/try.js", "try/boot.js", "try/app.js", "try/app.data"):
        require(name)

    # Check the exact binary requested by this page before caching it for a year.
    html = require("try/index.html").read_text(encoding="utf-8")
    match = re.search(r'<meta name="wasm-path" content="\./wasm/([0-9a-f]{64})/app_bg\.wasm">', html)
    if not match:
        sys.exit("Missing hashed WASM path in try/index.html. Run scripts/try.sh first.")
    digest = match[1]
    wasm = require(f"try/wasm/{digest}/app_bg.wasm")
    if hashlib.sha256(wasm.read_bytes()).hexdigest() != digest:
        sys.exit(f"Wrong SHA-256 for {wasm}. Run scripts/try.sh again.")

    size = sum(p.stat().st_size for p in site.rglob("*") if p.is_file())
    if size > 100_000_000:
        sys.exit(f"Upload is {size:,} bytes, over the 100 MB Hobby limit.")
    if not environment:
        print(f"{size:,} bytes, ready to deploy to {project}", file=sys.stderr)
        sys.exit()
    print(f"Deploying {size:,} bytes to {project} ({environment})", file=sys.stderr)
    # An explicit project avoids linking a new temporary directory on each run.
    result = subprocess.run(["vercel", "deploy", "--non-interactive",
                             "--project", project, "--environment", environment], cwd=site)
    sys.exit(result.returncode)
PY
