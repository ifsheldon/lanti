#!/usr/bin/env bash
# The short stories of the trial's library, one for each language, put where the site serves them:
# site/<language>/story/ gets story.pdf, story.bib and cover.jpg (the top of its first page, shown with
# a link to it). The pages that share them are made from these (scripts/site-docs.py), and the trial
# gets their names and entries (scripts/try.sh).
# They come from docs/sample-stories/, a folder for each language: story.pdf and story.bib, and
# annotation.jsonc if it has any. Run it again when one changes, and commit what it writes. Annotations
# are drawn into the PDF, as a copy to send has them: the browser has no library to keep them beside it,
# and a phone's reader shows them too.
set -euo pipefail
ROOT=$(git rev-parse --show-toplevel)
cd "$ROOT"
. scripts/brand.sh
cli=$ROOT/target/debug/$LOWER
[[ -x $cli ]] || { echo "$cli is missing: cargo build -p $LOWER-cli" >&2; exit 1; }
"${PYTHON:-python3}" - "$cli" <<'PY'
import json, os, pathlib, re, shutil, subprocess, sys, tempfile
source, cli = pathlib.Path("docs/sample-stories"), sys.argv[1]
tags = json.loads(pathlib.Path("scripts/site/try.json").read_text(encoding="utf-8")).keys()
plain = lambda text: re.sub(r"\s", "", text)

def run(*args, **more):
    return subprocess.run([cli, *map(str, args)], check=True, capture_output=True, text=True, **more).stdout

def marked(tmp, tag, pdf, bib, notes):
    """The PDF with the annotations on it, each still on the words it quotes."""
    key = re.search(r"@\w+\{([^,\s]+),", bib.read_text(encoding="utf-8"))[1]
    root = pathlib.Path(tmp) / tag
    item = root / "refs" / key
    item.mkdir(parents=True)
    # The CLI's settings and list of projects stay out of it.
    env = os.environ | {"RUNE_DIRS_ROOT": str(pathlib.Path(tmp) / "dirs")}
    run("lib", "init", cwd=root, env=env)
    for file, name in ((pdf, f"{key}.pdf"), (bib, "ref.bib"), (notes, "annotation.jsonc")):
        shutil.copyfile(file, item / name)
    out = root / "marked.pdf"
    run("lib", "export", "--pdf", f"@{key}", "-o", out, cwd=root, env=env)
    quotes = re.findall(r'"quote": ("(?:[^"\\]|\\.)*")', notes.read_text(encoding="utf-8"))
    on = plain(run("annotations", out))
    for quote in map(json.loads, quotes):
        if plain(quote) not in on:
            sys.exit(f"{tag}: an annotation isn't on the words it quotes any more: {quote}")
    print(f"{tag}: {len(quotes)} annotations")
    return out

with tempfile.TemporaryDirectory() as tmp:
    for tag in tags:
        pdf, bib, notes = (source / tag / name for name in ("story.pdf", "story.bib", "annotation.jsonc"))
        to = pathlib.Path("site") / {"en": "", "zh-Hans": "zh"}.get(tag, tag.lower()) / "story"
        to.mkdir(exist_ok=True)
        shutil.copyfile(marked(tmp, tag, pdf, bib, notes) if notes.is_file() else pdf, to / "story.pdf")
        shutil.copyfile(bib, to / "story.bib")
        # From below the margin, where most of them show their first heading whole.
        width = float(json.loads(run("info", "--json", to / "story.pdf"))["pages"][0]["width"])
        run("render", to / "story.pdf", "--pages", "1", "--region", f"0,22,{width},{width * 630 / 1200}", "--width", "1200", "--format", "jpeg", "--quality", "88", "-o", to / "cover.jpg")
PY
python3 scripts/site-docs.py
