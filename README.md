<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="site/pics/icon-dark.svg">
    <img alt="Lanti’s icon: an open book with orchid leaves cut out of its pages" src="site/pics/icon-light.svg" width="112" height="112">
  </picture>
</p>

<h1 align="center">Lanti</h1>

<p align="center">English · <a href="README.zh-CN.md">简体中文</a></p>

Lanti collects, reads and cites your papers. It is a reference manager and PDF reader for macOS, Windows and Linux: light, fast, and made to be shared with the agents you already use.

Your papers stay yours. Each project is a folder of your own, and each paper in it is a folder of plain files: the PDF, its BibTeX, your tags and your annotations. Keep it in git beside your code, or sync it any way you like.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/library-dark.webp">
  <img alt="The library: collections and tags on the left, the papers in a table, and the selected paper's details on the right" src="docs/images/library-light.webp">
</picture>

> **Status:** 0.1.3, an early version. Published versions are on the [releases page](https://github.com/ifsheldon/lanti/releases); you can also [try it in your browser](https://lanti.reify.ing/try/) or [build it from source](#build). The Windows build isn't signed yet, so Windows shows a warning when you install it.

## What it does

**The library**

- Add a paper or a book by dropping its PDF or EPUB on the window, or by pasting a DOI, an arXiv id, an ISBN or a link. Its bibliographic data is looked up, and an arXiv paper's PDF is downloaded.
- Import reference files: BibTeX, RIS, EndNote, CSL JSON, MARC and the other formats Zotero reads.
- Save a paper from its page in Chrome, Edge, Safari or Firefox, after you confirm where it goes. Get the extension from the [Chrome Web Store](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip) or [Microsoft Edge Add-ons](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok); Safari's comes with the macOS app. Firefox's isn't in the store yet; [build it yourself](site/docs/browser.md#install) until then.
- Sort papers into collections, which are ordinary subfolders, and tag them. A paper can be in several collections and is still one paper. Search by title, author, venue or tag; Chinese also matches by pinyin.
- Open a paper right in the list to see its PDFs, its notes and what you highlighted, and double-click a highlight to go to its page.
- Merge copies of the same paper, shown side by side; the PDFs, notes and marks of each are kept. Relate papers that belong together, such as a preprint and its journal version.
- Cite in any of 11,000 styles, or your journal's own: copy a citation or a bibliography into Word, print it, or save it as RTF, HTML or Markdown. A project can name its style, so that your co-authors get the same.
- Copy a paper's citation key or BibTeX, or write the whole project's `.bib`.
- Open a `.bib` or RIS file by itself, without adding it to the library: change entries and citation keys, find duplicates, or convert between BibTeX, RIS, CSL JSON and EndNote XML. It says what a conversion would lose.

**Reading**

- Highlights, notes, boxes, text and handwriting on a library paper are saved beside it in a text file. The PDF itself is never changed.
- The reading shelf keeps the papers you are reading, the page you stopped at and what to read next.
- Drag a tab out to give it a window of its own. A paper open in two windows shows the same marks in both.
- Books in EPUB open in the same window: set the size of their text and its typeface, highlight and add notes.
- Exchange annotations with other PDF programs as XFDF, or export a copy of the paper with them on its pages.
- Writing in LaTeX, jump from a line in your editor to its place in the PDF and back, with SyncTeX.
- Any other PDF opens in a full reader and editor: tabs, search, text recognition for scans, editing of text and pages, forms, signatures, measuring, and two versions laid over each other.

**With your agents**

- `lanti` on the command line does what the app does, without a window and with JSON output. Codex, Claude and others use it to find papers and highlight passages.
- What they add shows up in the app right away, and each highlight records who made it.
- Lanti itself has no AI features: nothing summarises, chats or calls a model.

## How fast

| | Lanti | Zotero |
|---|---:|---:|
| Start, to the first reference on screen | 115 ms | 864 ms |
| Search, to the results on screen | 33 ms | 78 ms |
| Memory, with ten PDFs open | 365 MB | 1548 MB |

A development version of Lanti and Zotero 11.0 on the same Linux computer with an NVIDIA graphics card, each with the same 500 references. Medians of ten runs for startup and search and of five for memory, which leaves out the graphics card’s own; yours will differ. The search is timed by itself: after the last key Zotero first waits half a second in case you type on, and that isn’t counted. [How to run it](docs/perf/README.md) (in Chinese).

## A project on disk

```
my-research/
  lanti.toml                      marks the project, and says where its papers are
  refs/
    transformers/                 a collection
      vaswani2017attention/       a paper, named by its citation key
        vaswani2017attention.pdf
        ref.bib                   its BibTeX entry
        metadata.toml             tags
        lock.toml                 where the PDF came from, and its hash
        annotation.jsonc          your annotations, one per line
        assets/                   anything else: notes, slides, a talk
```

These files are the library. The app keeps its search data and your reading history outside the project, so neither shows up in a diff. When the PDFs aren't in git, `lanti lib fetch` downloads the ones that came from the web again and checks their hashes.

**Syncing.** Lanti doesn't sync by itself. Keep the folder in iCloud or another cloud drive, or manage it with git, and open it on your other computer. The page you reached is remembered on each computer and doesn't travel.

**Coming from Zotero.** Choose "Import from Zotero…" in an empty library or in the menu, or run `lanti lib import zotero`. Items, collections, tags, notes, files (videos and recordings too) and PDF annotations are copied into your folder; Zotero's own library stays as it is.

## Build

Rust comes from `rust-toolchain.toml`; use rustup's `cargo`. On Linux, linking needs `libxkbcommon-dev` (and X11 needs `libxkbcommon-x11-0` at run time).

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop        # the app
target/release/lanti --help         # the command line
```

On macOS, `scripts/bundle-macos.sh` makes an app bundle, `target/dist/Lanti.app`.

With [Nix](https://nixos.org) (flakes), `nix build` makes the app and the command line, `nix build .#cli` the command line alone, `nix run . -- file.pdf` runs the app, and `nix develop` opens a shell with the toolchain. They need Rust 1.101, which nixpkgs doesn't have yet.

## The command line

```sh
lanti lib init --gitignore                              # make this folder a project; leave PDFs and EPUBs out of git
lanti lib add arXiv:1706.03762v7 --collection transformers
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib   # DOIs, PDFs, reference files
lanti lib list
lanti search @vaswani2017attention "scaled dot-product attention"
lanti annotate @vaswani2017attention --page 2 --quote "the Transformer, a model architecture" --by reviewer
lanti lib check                                         # report anything wrong in the project
lanti lib bib -o references.bib
lanti lib style set ieee                                # cite this project in IEEE's style, for all who have it
lanti lib cite --bibliography -o references.html
```

`@key` names a paper wherever a command takes a PDF. Add `--json` for output to parse, and see `lanti --help` for every command, including those for PDFs outside a library.

The command comes with the app and is updated with it. On macOS, turn it on in the welcome or in Settings, General: it adds a link in `~/.local/bin`.

For agents such as Claude Code and Codex, [`skills/lanti`](skills/lanti/SKILL.md) is a skill that explains how to use the command on a project. The app installs it too, or run `lanti skill install`.

## What leaves your computer

In the app, recognising, looking up, downloading PDFs and checking for updates each have a switch in Settings, General, under Network. A command you type isn't affected by them.

- **Recognising a PDF.** The text of its first 5 pages, its file name and its embedded metadata are sent to Zotero's recognition service. A PDF that carries arXiv's stamp is identified by the stamp and isn't sent.
- **Looking up a paper.** Its DOI, arXiv id or ISBN is sent to doi.org, arXiv or library catalogues, and its PDF is downloaded from the address it was found at.
- **Text recognition.** Nothing: it runs on your computer. macOS has its own recogniser; on Windows and Linux, the app downloads the models (31 MB) from Darkline's servers the first time a scan needs them.
- **Saving from the browser.** The extension gives what it reads to Lanti on the same computer. Like Lanti, it can ask doi.org, arXiv and catalogues about a paper. A PDF opened by itself is recognised as above.
- **Checking for updates.** Once a day, a released app asks GitHub for the newest version, and downloads it when there is one. GitHub sees what any download shows it, and which version you have. A build from source doesn't check, and `READER_DISABLE_UPDATES=1` turns off every check. The `lanti` command asks only when you run `lanti update`.

There is no account and no telemetry.

## Built on Darkline

Lanti is built on top of [Darkline](https://github.com/anomalyco/darkline), a native PDF reader written in Rust; most of the reader is its work.

The website is in [`site`](site), as plain files that need no build; `scripts/try.sh` makes its page to try Lanti in a browser. The design documents are in [`docs`](docs), mostly in Chinese, and [`AGENTS.md`](AGENTS.md) has the rules for working on the code. To report a problem or send a change, see [`CONTRIBUTING.md`](CONTRIBUTING.md).

## License and thanks

This project as a whole is distributed under the [GNU Affero General Public License, version 3](LICENSE) or any later version (AGPL-3.0-or-later). The code that comes from upstream remains available under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE) from upstream, with both texts kept here; [NOTICE](NOTICE) says which parts are which.

Lanti is made possible by many open source projects, whose authors share their work for anyone to use and build on. We are grateful to all of them, and above all to:

- [Darkline](https://github.com/anomalyco/darkline), the PDF reader Lanti is built on.
- [Zotero](https://www.zotero.org) and the many authors of its [translators](https://github.com/zotero/translators). Bibliographic lookup and the reference formats are ported from Zotero's code, and the browser extension is a modified [Zotero Connector](https://github.com/zotero/zotero-connectors). Lanti isn't made or endorsed by the Zotero project.
- The [Citation Style Language project](https://citationstyles.org) and the [Chinese Zotero community](https://github.com/zotero-chinese/styles), whose volunteers wrote the citation styles, and Frank Bennett's [citeproc-js](https://github.com/Juris-M/citeproc-js), from which the code that follows them is ported.
- [Rune](https://github.com/anomalyco/rune), which draws the whole interface on every system.
- [Hayro](https://github.com/LaurenzV/hayro), which reads PDFs, and [Vello](https://github.com/linebender/vello), which draws their pages.
- [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) and [RTen](https://github.com/robertknight/rten), which recognise text in scans.
- [Rust](https://github.com/rust-lang/rust) and the authors of the hundreds of other libraries Lanti uses.

[Built on open source](https://lanti.reify.ing/docs/open-source/) says more about what each does here. The app lists every library under "Acknowledgements" in "About Lanti", and every release carries their licences in full. If Lanti is useful to you, please consider giving something back to these projects too.
