#!/usr/bin/env -S uv run --script
# /// script
# dependencies = ["pillow"]
# ///
"""The screenshots of the home page (site/pics/<language>-<view>-<theme>.webp), of the two READMEs and of the
newest release's page (docs/images): the real app on a sample project.

  scripts/site-pics.py <the desktop app's program> <the command> [<a folder for the papers' PDFs>]

Run it on Linux when the app looks different (on a Mac the window is a Mac's), with a release's two programs
or your own build's. The project is made anew, in English and in Chinese: its papers are in
scripts/site/pics.bib, and what else it shows is below. The PDFs are other people's, so they aren't in this
repository: they come from arXiv, 17 MB, and stay in the folder given for the next time. So does the book, which
is out of copyright and comes from Project Gutenberg. The app draws
without a window or a graphics card (`--snap`), in a folder of its own, and goes online for nothing.

Then look at the pictures, run scripts/site-share.py and scripts/site-docs.py, look at the page, and commit.
"""
import contextlib
import datetime
import json
import os
import pathlib
import re
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.request

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
BIB = ROOT / "scripts/site/pics.bib"
NAME = re.search(r'pub const NAME: &str = "([^"]+)"', (ROOT / "apps/desktop/src/brand.rs").read_text(encoding="utf-8"))[1]
NAMES = {
    "en": {"language": "en", "project": "Thesis", "models": "Language models", "vision": "Vision", "classics": "Classics", "physics": "Geometry & physics", "must": "must read", "method": "method", "cite": "to cite",
           "note": "Reading notes", "comment": "Does this hold for texts longer than those it was trained on?"},
    "zh": {"language": "zh-Hans", "project": "毕业论文", "models": "语言模型", "vision": "图像", "classics": "经典", "physics": "物理与几何", "must": "必读", "method": "方法", "cite": "待引用",
           "note": "阅读笔记", "comment": "比训练时更长的文本，也是这样吗？"},
}
# The last added first: key, collection, tags, the PDF on arXiv, and the page it was left at (0: not opened).
PAPERS = [
    ("shao2024deepseekmath", "models", ["cite"], "2402.03300v3", 0),
    ("vaswani2017attention", "models", ["must", "method"], "1706.03762v7", 9),
    ("hu2022lora", "models", ["method"], "2106.09685v2", 7),
    ("chevalier2023adapting", "models", ["cite"], "2305.14788v2", 6),
    ("dosovitskiy2021image", "vision", ["method"], "2010.11929v2", 0),
    ("bulatov2022recurrent", "models", [], "2207.06881v2", 0),
    ("perelman2002entropy", "physics", ["must"], "math/0211159v1", 11),
    ("kingma2014auto", "vision", [], "1312.6114v11", 13),
    ("maldacena1998large", "physics", [], "hep-th/9711200v3", 20),
    ("lecun2015deep", None, [], None, 0),
    ("he2016deep", "vision", [], None, 0),
    ("shannon1948mathematical", "classics", ["must"], None, 0),
    ("turing1950computing", "classics", [], None, 0),
    ("knuth1984literate", "classics", [], None, 0),
    ("bush1945as", "classics", [], None, 0),
]
# Always the same day, so that a picture changes only when the app does. The rows of an item's files alone show
# the day the pictures are taken, for a file's birth can't be set.
LAST_ADDED = datetime.date(2026, 12, 20)
# The papers opened, the last first; those read to the end aren't on the shelf.
OPENED = ["vaswani2017attention", "chevalier2023adapting", "perelman2002entropy", "hu2022lora", "kingma2014auto", "maldacena1998large"]
FINISHED = {"kingma2014auto", "maldacena1998large"}
# The paper that is dropped in, and the one an agent marks.
DROPPED, MARKED = "shao2024deepseekmath", "vaswani2017attention"
QUOTE = "The Transformer allows for significantly more parallelization and can reach a new state of the art in translation quality after being trained for as little as twelve hours on eight P100 GPUs."
# What else that paper has where its row is unfolded: the text marked and its colour, the last with a comment; and
# a note. The release's page shows them all, the home page and the READMEs all but the last.
MARKS = [
    ("We propose a new simple network architecture, the Transformer, based solely on attention mechanisms, dispensing with recurrence and convolutions entirely.", "green"),
    ("Multi-head attention allows the model to jointly attend to information from different representation subspaces at different positions.", "blue"),
    ("We chose this function because we hypothesized it would allow the model to easily learn to attend by relative positions", "purple"),
]
NOTE = "# {note}\n\n> We propose a new simple network architecture, the Transformer, based solely on attention mechanisms.\n"
# The book on the release's page: where it is, its entry, the text marked in it and how, and the page shown.
BOOK = "https://www.gutenberg.org/ebooks/1228.epub3.images"
BOOK_KEY = "darwin1859origin"
BOOK_BIB = "@book{%s, author={Darwin, Charles}, title={On the Origin of Species}, publisher={John Murray}, address={London}, year={1859}}" % BOOK_KEY
BOOK_MARKS = [
    ("I have called this principle, by which each slight variation, if useful, is preserved, by the term of Natural Selection", "--color", "yellow", "--comment", "The term, and why he chose it"),
    ("Natural Selection, as we shall hereafter see, is a power incessantly ready for action", "--color", "blue"),
]
AWAY = {"t": 1.0, "type": "move", "x": 700, "y": 780}
KEY = lambda t, name, **held: {"t": t, "type": "key", "name": name, **held}
# Unfolds the row that is selected, and the one of its PDF, which is selected then.
UNFOLD = [KEY(0.9, "ArrowRight"), KEY(1.1, "ArrowDown"), KEY(1.3, "ArrowRight")]


def fetch(folder):
    """The papers' PDFs, by key: from arXiv, those that aren't in the folder yet."""
    folder.mkdir(parents=True, exist_ok=True)
    pdfs = {}
    for key, _, _, arxiv, _ in PAPERS:
        if not arxiv:
            continue
        pdfs[key] = file = folder / (arxiv.replace("/", "_") + ".pdf")
        if not file.exists():
            print(f"arXiv:{arxiv}", flush=True)
            with urllib.request.urlopen(f"https://arxiv.org/pdf/{arxiv}", timeout=60) as reply:
                data = reply.read()
            if not data.startswith(b"%PDF"):
                sys.exit(f"https://arxiv.org/pdf/{arxiv} isn't a PDF")
            file.write_bytes(data)
            time.sleep(3)  # What arXiv asks of a program.
    return pdfs


def fetch_book(folder):
    file = folder / f"{BOOK_KEY}.epub"
    if not file.exists():
        print(BOOK, flush=True)
        with urllib.request.urlopen(BOOK, timeout=60) as reply:
            file.write_bytes(reply.read())
    return file


class Sample:
    def __init__(self, app, cli, pdfs, book, tag, folder):
        self.app, self.cli, self.pdfs, self.book, self.tag, self.names = app, cli, pdfs, book, tag, NAMES[tag]
        self.dirs, self.project = folder / "dirs", folder / self.names["project"]
        (folder / "offline").mkdir(parents=True)
        self.png = folder / "shot.png"
        self.env = os.environ | {
            "RUNE_DIRS_ROOT": str(self.dirs), "XDG_DATA_HOME": str(self.dirs / "data"), "READER_LANGUAGE": self.names["language"],
            f"{NAME.upper()}_NET_FAKE": str(folder / "offline"), "READER_DISABLE_UPDATES": "1", "READER_GPU": "0", "READER_SESSION": "1",
        }
        self.lib("init", self.project, "--name", self.names["project"], "--set-global")
        for i, (key, collection, tags, _, _) in enumerate(PAPERS):
            self.lib("add", BIB, "--only", key, *(["--collection", self.names[collection]] if collection else []))
            if key in pdfs:
                self.lib("add", "--to", key, pdfs[key])
            # A paper a day, and the tags in this order: the first is the one a narrow column shows.
            file = self.item(key) / "metadata.toml"
            text = re.sub(r"(?m)^tags = .*$", lambda _: "tags = " + json.dumps([self.names[t] for t in tags], ensure_ascii=False), file.read_text(encoding="utf-8"))
            file.write_text(re.sub(r"(?m)^added = .*$", f"added = {LAST_ADDED - datetime.timedelta(days=i)}T09:30:00Z", text), encoding="utf-8")
        self.mark(QUOTE, "--by", "Claude")
        # The app's folder has the name the command gave it.
        self.state = self.dirs / "state" / next(self.dirs.glob("config/*/projects.toml")).parent.name
        self.state.mkdir(parents=True)
        panes = {"side": 220.0, "detail": 320.0, "side_open": True, "detail_open": True}
        library = {"sort": "added", "descending": True, "widths": [], "project": str(self.project), "panes": panes}
        (self.state / "state.json").write_text(json.dumps({"last_seen_version": "9.9.9", "library": library}), encoding="utf-8")

    def run(self, *args):
        done = subprocess.run([str(a) for a in args], env=self.env, capture_output=True, text=True, timeout=120)
        if done.returncode:
            sys.exit(f"{' '.join(map(str, args))}\n{done.stderr}")

    def lib(self, what, *args):
        self.run(self.cli, "lib", what, *args, *([] if what == "init" else ["--project", self.project]))

    def mark(self, quote, *how):
        self.run(self.cli, "annotate", f"@{MARKED}", "--quote", quote, *how, "--project", self.project)

    def item(self, key):
        return next(self.project.glob(f"refs/**/{key}/ref.bib")).parent

    def left_at(self, pages):
        """Where the papers were left, as the app remembers it."""
        with contextlib.closing(sqlite3.connect(self.state / "state.db")) as db, db:
            for key in self.pdfs:
                file = re.search(r'hash = "([^"]+)"', (self.item(key) / "lock.toml").read_text(encoding="utf-8"))[1]
                if key in OPENED:
                    i = OPENED.index(key)
                    row = (file, pages[key] - 1, 0.0, "width", "read" if key in FINISHED else "reading", int(time.time()) - i * 86400, 100 - i)
                else:
                    row = (file, None, None, None, "unread", None, None)
                db.execute("insert or replace into attachment(hash, page, offset, fit, status, opened_at, opened_seq) values(?, ?, ?, ?, ?, ?, ?)", row)

    def snap(self, view, size, *script, paper=None, how=()):
        file = self.png.with_name("script.json")
        file.write_text(json.dumps(script), encoding="utf-8")
        for theme in ("light", "dark"):
            self.png.unlink(missing_ok=True)
            self.run(self.app, "--snap", self.png, "--size", size, "--scale", "2", "--settle", "--theme", theme, "--script", file, *how, *([paper] if paper else []))
            if view:
                out = ROOT / f"{view}-{theme}.webp"
                Image.open(self.png).convert("RGB").save(out, quality=84)
                print(f"{out.relative_to(ROOT)}: {out.stat().st_size:,} bytes", flush=True)

    def take(self):
        site = f"site/pics/{self.tag}"
        self.snap(None, "1280x800")  # The first run makes the app's own files.
        pages = {key: page for key, _, _, _, page in PAPERS}
        self.left_at(pages)
        at = lambda t, what, **more: {"t": t, "type": what, **more}
        shelf, row = at(0.6, "tap", x=132, y=22), lambda y: at(0.6, "tap", x=420, y=y)
        self.snap(f"{site}-shelf", "1280x760", shelf, AWAY)
        self.snap(f"{site}-shelf-s", "520x860", shelf, AWAY)
        self.snap(f"{site}-after", "1280x800", row(136), AWAY)
        item = self.item(DROPPED)
        away = item.rename(self.project.with_name(DROPPED))
        self.snap(f"{site}-before", "1280x800")
        drag = lambda t, x, y: {"t": t, "drag_files": {"paths": [str(self.pdfs[DROPPED])], "at": [x, y]}}
        self.snap(f"{site}-drag", "1280x800", drag(0.8, 640, 650), drag(1.3, 660, 660))
        away.rename(item)
        # The paper that is marked, its row unfolded.
        paper = self.item(MARKED)
        marks = paper / "annotation.jsonc"
        one = marks.read_bytes()
        for quote, colour in MARKS[:-1]:
            self.mark(quote, "--color", colour)
        note = paper / "assets" / f"{self.names['note']}.md"
        note.parent.mkdir()
        note.write_text(NOTE.format(**self.names), encoding="utf-8")
        whole = [row(168), *UNFOLD, KEY(1.5, "ArrowUp"), AWAY | {"t": 1.8}]
        self.snap(f"{site}-lib", "1280x800", *whole)
        self.snap("docs/images/library" + ("" if self.tag == "en" else f"-{self.tag}"), "1400x680", *whole)
        if self.tag == "en":
            quote, colour = MARKS[-1]
            self.mark(quote, "--color", colour, "--comment", self.names["comment"])
            self.snap("docs/images/rows", "1400x680", row(168), *UNFOLD, AWAY | {"t": 2.0})
            command = [KEY(0.9, "p", cmd=True, shift=True), at(1.3, "type", text="Export BibTeX"), KEY(2.2, "Enter")]
            self.snap("docs/images/export", "1400x680", row(168), *command, AWAY | {"t": 2.6})
        note.unlink()
        note.parent.rmdir()
        marks.write_bytes(one)
        self.left_at(pages | {MARKED: 2})
        self.snap(f"{site}-read1", "1040x820", paper=paper / f"{MARKED}.pdf")
        marks.unlink()
        self.snap(f"{site}-read0", "1040x820", paper=paper / f"{MARKED}.pdf")
        if self.tag == "en":
            self.take_book()

    def take_book(self):
        """The book, marked, at its note."""
        bib = self.dirs.with_name("book.bib")
        bib.write_text(BOOK_BIB, encoding="utf-8")
        self.lib("add", bib, "--collection", self.names["classics"])
        self.lib("add", "--to", BOOK_KEY, self.book)
        for quote, *how in BOOK_MARKS:
            self.run(self.cli, "annotate", f"@{BOOK_KEY}", "--quote", quote, *how, "--project", self.project)
        # By the clock on the wall: what is clicked is there once the book is laid out.
        script = [{"t": 1.5, "type": "tap", "x": 1327, "y": 71}, {"t": 4.0, "type": "tap", "x": 1270, "y": 290}, KEY(5.0, "Escape"), AWAY | {"t": 5.4}]
        self.snap("docs/images/book", "1400x860", *script, paper=self.item(BOOK_KEY) / f"{BOOK_KEY}.epub", how=["--realtime"])


if len(sys.argv) not in (3, 4):
    sys.exit(__doc__)
app, cli = (pathlib.Path(p).resolve() for p in sys.argv[1:3])
with tempfile.TemporaryDirectory() as tmp:
    tmp = pathlib.Path(tmp)
    folder = pathlib.Path(sys.argv[3]).resolve() if sys.argv[3:] else tmp / "papers"
    pdfs, book = fetch(folder), fetch_book(folder)
    for tag in NAMES:
        Sample(app, cli, pdfs, book, tag, tmp / tag).take()
