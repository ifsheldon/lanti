#!/usr/bin/env python3
"""Writes THIRD-PARTY-NOTICES.txt, the notices every package carries beside the apps (LICENSE,
LICENSE-MIT, LICENSE-APACHE and NOTICE go with it):

  python3 scripts/third-party-notices.py <out file> [<target triple>] [<package>...]

The target defaults to this machine's (several, with commas between them, give one file for them
all), the packages to the desktop app and the CLI (the
Windows setup adds its own). The crates are the ones `cargo tree` lists for that target,
normal dependencies with default features, as apps/desktop/build.rs lists them for About:
registry and git crates and vendor/'s, not the workspace's own. For each it prints the name,
version, licence expression and source, then every licence text the crate ships: the licence,
copying, copyright and notice files at its root and below it (vendored assets, bundled fonts),
and for a crate of a git workspace without its own, the workspace root's. Identical texts are
printed once, after the list of crates that ship them. A crate that ships none gets the
standard text of its licence (packaging/licenses/<SPDX id>.txt, the first alternative of an OR
that has one) and is named on stderr; a crate with no licence at all fails the script.

Offline and deterministic: cargo tree runs --offline --locked (cargo metadata reads every crate
in Cargo.lock, other platforms' too, and fails offline in a fresh CARGO_HOME, as build.rs says),
and the sources are read where cargo put them, under CARGO_HOME (scripts/release-linux.sh sets
the one its Docker builds used). Text rather than HTML: it opens in any viewer, the in-app link
included, and diffs from one release to the next.
"""

import os
import re
import subprocess
import sys
import textwrap
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CARGO = os.environ.get("CARGO", "cargo")
# CI asks cargo for colours even in a pipe: their codes around "(*)" would end up in a licence.
os.environ["CARGO_TERM_COLOR"] = "never"
CARGO_HOME = Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo")

# The apps' crates' names, which carry the product's: read, never written here.
DESKTOP, CLI, SETUP = (tomllib.loads((ROOT / d / "Cargo.toml").read_text())["package"]["name"] for d in ("apps/desktop", "apps/cli", "apps/setup"))

# Third-party material that isn't a crate of its own, by the package it ships in: fonts the apps
# draw with and the OCR models they fetch (or a package bundles). vendor/'s assets come with
# their crates. A fourth word names the one system whose package has it.
MATERIAL = [
    (DESKTOP, "Dancing Script (typed signatures)", "apps/desktop/assets/DancingScript-OFL.txt"),
    ("reader-ops", "Caladea (fonts for edited text)", "crates/ops/fonts/LICENSE-Caladea.txt"),
    ("reader-ops", "Carlito (fonts for edited text)", "crates/ops/fonts/LICENSE-Carlito.txt"),
    ("reader-ops", "Liberation (fonts for edited text)", "crates/ops/fonts/LICENSE-Liberation.txt"),
    (DESKTOP, "PP-OCR models (text recognition)", "models/ocr/NOTICE.txt"),
    ("%s-styles" % CLI.split("-")[0], "Citation styles (CSL project, Chinese Zotero community), journal abbreviations (MEDLINE, ISSN)", "crates/styles/NOTICE.txt"),
    (SETUP, "Inter (the Windows setup)", "apps/setup/assets/Inter-LICENSE.txt"),
    (DESKTOP, "dxcompiler.dll (shaders on Windows)", "apps/desktop/assets/dxcompiler-LICENSE.txt", "windows"),
    # The handwritten signature hands: pen paths drawn from these fonts, built into reader-ink
    # and the bundled handwriting plugin.
    ("reader-ink", "Mr Dafoe (handwritten signatures)", "crates/plugins/examples/handwriting/rush-OFL.txt"),
    ("reader-ink", "Dancing Script (handwritten signatures)", "crates/plugins/examples/handwriting/loop-OFL.txt"),
    ("reader-ink", "Alex Brush (handwritten signatures)", "crates/plugins/examples/handwriting/draft-OFL.txt"),
    ("reader-ink", "Allura (handwritten signatures)", "crates/plugins/examples/handwriting/note-OFL.txt"),
    ("reader-ink", "Playball (handwritten signatures)", "crates/plugins/examples/handwriting/flourish-OFL.txt"),
]

LICENCE_NAME = re.compile(r"licen[cs]e|copying|copyright|notice|^ofl|^unlicense", re.I)
# Licence files have no extension or a text one; LICENSE-MIT's "-MIT" isn't one.
TEXT_EXT = {"", ".txt", ".md", ".rst", ".markdown", ".mit", ".apache", ".apache2", ".bsd", ".zlib"}
# Not what ships: tests', examples' and benchmarks' fixtures, build output.
SKIP_DIRS = {"tests", "test", "testdata", "benches", "examples", "fuzz", "target", "node_modules", ".git", ".github"}


def die(message):
    print(f"third-party-notices.py: {message}", file=sys.stderr)
    sys.exit(1)


def host_target():
    out = subprocess.run(["rustc", "-vV"], capture_output=True, text=True, check=True).stdout
    return next(l.split(": ", 1)[1] for l in out.splitlines() if l.startswith("host: "))


def crates(target, packages):
    """(name, version, source, licence) for every third-party crate, sorted; and the names of all, the workspace's own too."""
    args = [CARGO, "tree", "--locked", "--offline", "-e", "normal", "--prefix", "none", "-f", "{p}\t{l}"]
    for t in target.split(","):
        args += ["--target", t]
    for p in packages:
        args += ["-p", p]
    tree = subprocess.run(args, cwd=ROOT, capture_output=True, text=True)
    if tree.returncode != 0:
        die(f"cargo tree failed:\n{tree.stderr}")
    vendor = (ROOT / "vendor").resolve()
    rows, names = set(), set()
    for line in tree.stdout.splitlines():
        p, _, licence = line.rstrip().removesuffix(" (*)").partition("\t")
        p = p.removesuffix(" (proc-macro)")
        name, _, rest = p.partition(" v")
        if not rest:
            continue  # the blank line between two packages' trees
        names.add(name)
        version, _, source = rest.partition(" ")
        source = source.strip("()")
        if source and "://" not in source and not Path(source).resolve().is_relative_to(vendor):
            continue  # the workspace's own
        rows.add((name, version, source, licence.strip().replace("/", " OR ")))
    return sorted(rows), names


def git_index(checkout):
    """name -> crate directory, for every Cargo.toml of a git checkout."""
    index = {}
    for dirpath, dirnames, filenames in os.walk(checkout):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS)
        if "Cargo.toml" in filenames:
            try:
                name = tomllib.loads(Path(dirpath, "Cargo.toml").read_text()).get("package", {}).get("name")
            except (tomllib.TOMLDecodeError, UnicodeDecodeError):
                continue
            if name:
                index.setdefault(name, Path(dirpath))
    return index


GIT = {}


def crate_dir(name, version, source):
    """The crate's source directory and, for a git crate, its checkout's root."""
    if not source:
        for registry in sorted((CARGO_HOME / "registry" / "src").glob("*")):
            d = registry / f"{name}-{version}"
            if d.is_dir():
                return d, None
        die(f"{name} {version} isn't under {CARGO_HOME}/registry/src (build first, with this CARGO_HOME)")
    if "://" not in source:
        return Path(source), None
    rev = source.rpartition("#")[2][:7]
    for checkout in sorted((CARGO_HOME / "git" / "checkouts").glob(f"*/{rev}")):
        if checkout not in GIT:
            GIT[checkout] = git_index(checkout)
        if name in GIT[checkout]:
            return GIT[checkout][name], checkout
    die(f"{name} {version} ({source}) isn't under {CARGO_HOME}/git/checkouts")


def is_licence(path):
    return LICENCE_NAME.search(path.name) and path.suffix.lower() in TEXT_EXT and path.is_file()


def licence_files(d, checkout):
    """The crate's licence files, as (path shown, path read)."""
    root = sorted(f for f in d.iterdir() if is_licence(f))
    found = [(f.name, f) for f in root]
    if not root and checkout:
        # A git workspace's member often has none of its own: the workspace's root has them.
        up = d
        while up != checkout and not found:
            up = up.parent
            found = [(f.name, f) for f in sorted(up.iterdir()) if is_licence(f)]
    for dirpath, dirnames, filenames in os.walk(d):
        dirnames[:] = sorted(x for x in dirnames if x not in SKIP_DIRS)
        if Path(dirpath) == d:
            continue
        for f in sorted(filenames):
            path = Path(dirpath, f)
            if is_licence(path):
                found.append((str(path.relative_to(d)), path))
    return found


def fallback(licence):
    """The standard texts for a licence expression: the first alternative whose ids all have one."""
    for alternative in re.split(r"\s+OR\s+", licence.replace("(", "").replace(")", "")):
        ids = re.split(r"\s+AND\s+", alternative.strip())
        paths = [ROOT / "packaging" / "licenses" / f"{i}.txt" for i in ids]
        if all(p.is_file() for p in paths):
            return [(f"standard {i} text", p) for i, p in zip(ids, paths)]
    return []


def authors(d):
    try:
        return tomllib.loads((d / "Cargo.toml").read_text()).get("package", {}).get("authors", [])
    except (OSError, tomllib.TOMLDecodeError, UnicodeDecodeError):
        return []


def normal(text):
    lines = [l.rstrip() for l in text.replace("\r\n", "\n").replace("\r", "\n").split("\n")]
    return "\n".join(lines).strip("\n")


def main():
    # A terminal that another program left non-blocking takes only part of the list below, and the
    # print then fails: the bundle stopped there, unsigned.
    if os.name != "nt":
        os.set_blocking(sys.stderr.fileno(), True)
    if len(sys.argv) < 2:
        die("usage: python3 scripts/third-party-notices.py <out file> [<target triple>] [<package>...]")
    out = Path(sys.argv[1])
    target = sys.argv[2] if len(sys.argv) > 2 else host_target()
    packages = sys.argv[3:] or [DESKTOP, CLI]
    rows, present = crates(target, packages)
    if not rows:
        die("cargo tree listed no crates")

    texts = {}  # normalised text -> list of "crate version (file)"
    order = []
    index = []
    fallbacks = []
    missing = []
    for name, version, source, licence in rows:
        d, checkout = crate_dir(name, version, source)
        files = licence_files(d, checkout)
        where = source if source and "://" in source else (str(Path(source).resolve().relative_to(ROOT)) if source else "crates.io")
        note = ""
        if not files:
            if not licence:
                manifest = tomllib.loads((d / "Cargo.toml").read_text()).get("package", {})
                if manifest.get("license-file"):
                    files = [(manifest["license-file"], d / manifest["license-file"])]
            if not files:
                files = fallback(licence)
                if not files:
                    missing.append(f"{name} {version} ({licence or 'no licence expression'})")
                    continue
                fallbacks.append(f"{name} {version} ({licence})")
                by = authors(d)
                note = "  [ships no licence file: the standard text" + (f"; authors: {', '.join(by)}" if by else "") + "]"
        index.append(f"{name} {version}  {licence or 'see its licence file'}  ({where}){note}")
        for shown, path in files:
            text = normal(path.read_bytes().decode("utf-8", errors="replace"))
            if not text:
                continue
            if text not in texts:
                texts[text] = []
                order.append(text)
            texts[text].append(f"{name} {version} ({shown})")
    if missing:
        die("no licence expression or text for:\n  " + "\n  ".join(missing))

    rule = "=" * 78
    intro = [
        "The app and its command-line tool are free software under the GNU Affero General Public License, version 3 (LICENSE, beside this file). The PDF reader they are built on is also available under the MIT or Apache 2.0 licence (LICENSE-MIT, LICENSE-APACHE); NOTICE says which parts are which.",
        f"They are built for {' and '.join(target.split(','))} with the {len(rows)} open-source crates below, and carry the other material after them. Every licence text these ship follows, each text once, after the crates and files it comes with.",
    ]
    parts = ["Third-party notices", rule]
    for paragraph in intro:
        parts += ["", *textwrap.wrap(paragraph, 78)]
    parts += [
        "",
        "",
        "Crates",
        rule,
        "",
        *index,
        "",
        "",
        "Other material",
        rule,
    ]
    for package, what, path, *system in MATERIAL:
        if package in present and all(s in target for s in system):
            parts += ["", what, "-" * len(what), "", normal((ROOT / path).read_text())]
    parts += ["", "", "Licence texts", rule]
    for text in order:
        parts += ["", rule, *textwrap.wrap("Shipped with: " + ", ".join(texts[text]), 78, break_on_hyphens=False), rule, "", text]
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(parts) + "\n", encoding="utf-8")
    print(f"{out}: {len(rows)} crates, {len(order)} distinct texts, {out.stat().st_size} bytes", file=sys.stderr)
    if fallbacks:
        print("Standard texts for the crates that ship none:\n  " + "\n  ".join(fallbacks), file=sys.stderr)


if __name__ == "__main__":
    main()
