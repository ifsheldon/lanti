# Lanti

English · [简体中文](README.zh-CN.md)

Lanti collects, reads and cites your papers. It is a reference manager and PDF reader for macOS and Linux: light, fast, and made to be shared with the agents you already use.

Your papers stay yours. Each project is a folder of your own, and each paper in it is a folder of plain files: the PDF, its BibTeX, your tags and your annotations. Keep it in git beside your code, or sync it any way you like.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/library-dark.webp">
  <img alt="The library: collections and tags on the left, the papers in a table, and the selected paper's details on the right" src="docs/images/library-light.webp">
</picture>

> **Status:** 0.1.0-alpha.1, an early version. There are no downloads yet; [build it from source](#build). It is used on macOS and Linux. The Windows build hasn't been tried.

## What it does

**The library**

- Add a paper by dropping its PDF on the window, or by pasting a DOI, an arXiv id, an ISBN or a link. Its bibliographic data is looked up, and an arXiv paper's PDF is downloaded.
- Import reference files: BibTeX, RIS, EndNote, CSL JSON, MARC and the other formats Zotero reads.
- Sort papers into collections, which are ordinary subfolders, and tag them. A paper can be in several collections and is still one paper. Search by title, author, venue or tag; Chinese also matches by pinyin.
- Copy a paper's citation key or BibTeX, or write the whole project's `.bib`.

**Reading**

- Highlights, underlines, notes and ink on a library paper are saved beside it in a text file. The PDF itself is never changed.
- The reading shelf keeps the papers you are reading, the page you stopped at and what to read next.
- Any other PDF opens in a full reader and editor: tabs, search, text recognition for scans, page editing, forms and signatures.

**With your agents**

- `lanti` on the command line does what the app does, without a window and with JSON output. Codex, Claude and others use it to find papers and highlight passages.
- What they add shows up in the app right away, and each highlight records who made it.
- Lanti itself has no AI features: nothing summarises, chats or calls a model.

## How fast

| | Lanti | Zotero |
|---|---:|---:|
| Start, to the first reference on screen | 86 ms | 876 ms |
| Search, to the results on screen | 41 ms | 79 ms |
| Memory, with ten PDFs open | 372 MB | 1536 MB |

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

With [Nix](https://nixos.org) (flakes), `nix build` makes the app and the command line, `nix build .#cli` the command line alone, `nix run . -- file.pdf` runs the app, and `nix develop` opens a shell with the toolchain.

## The command line

```sh
lanti lib init --gitignore                              # make this folder a project; leave PDFs out of git
lanti lib add arXiv:1706.03762v7 --collection transformers
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib   # DOIs, PDFs, reference files
lanti lib list
lanti search @vaswani2017attention "scaled dot-product attention"
lanti annotate @vaswani2017attention --page 2 --quote "the Transformer, a model architecture" --by reviewer
lanti lib check                                         # report anything wrong in the project
lanti lib bib -o references.bib
```

`@key` names a paper wherever a command takes a PDF. Add `--json` for output to parse, and see `lanti --help` for every command, including those for PDFs outside a library.

The command comes with the app. On macOS, turn it on in the first screen or in Settings, General: it adds a link in `~/.local/bin`. Everywhere it is updated with the app.

For agents such as Claude Code and Codex, [`skills/lanti`](skills/lanti/SKILL.md) is a skill that explains how to use the command on a project. The app installs it too, or run `lanti skill install`.

## What leaves your computer

- **Recognising a PDF.** The text of its first 5 pages, its file name and its embedded metadata are sent to Zotero's recognition service. A PDF that carries arXiv's stamp is identified by the stamp and isn't sent. For PDFs dropped on the window you can turn this off, on the first screen or in Settings.
- **Looking up a paper.** Its DOI, arXiv id or ISBN is sent to doi.org, arXiv or library catalogues, and its PDF is downloaded from the address it was found at.
- **Text recognition.** Nothing: it runs on your computer. macOS has its own recogniser; on Linux, `crates/ocr/scripts/fetch-models.sh` downloads the models.

- **Checking for updates.** Once a day, a released app asks GitHub for the newest version, and downloads it when there is one. GitHub sees what any download shows it, and which version you have. A build from source doesn't check, and `READER_DISABLE_UPDATES=1` turns it off.

There is no account and no telemetry.

## Built on Darkline

Lanti is built on top of [Darkline](https://github.com/anomalyco/darkline), a native PDF reader written in Rust; most of the reader is its work. The interface is drawn by [Rune](https://github.com/anomalyco/rune). Bibliographic lookup and the reference formats are ported from [Zotero](https://www.zotero.org)'s translators.

The website is in [`site`](site), as plain files that need no build; `scripts/try.sh` makes its page to try Lanti in a browser. The design documents are in [`docs`](docs), mostly in Chinese, and [`AGENTS.md`](AGENTS.md) has the rules for working on the code. To report a problem or send a change, see [`CONTRIBUTING.md`](CONTRIBUTING.md).

## License

This project as a whole is distributed under the [GNU Affero General Public License, version 3](LICENSE) (AGPL-3.0-only). The code that comes from upstream remains available under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE) from upstream, with both texts kept here; [NOTICE](NOTICE) says which parts are which.
