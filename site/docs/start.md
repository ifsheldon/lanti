# Get started

Lanti helps you collect, read and cite papers. This page takes you through installing it, adding a first paper, highlighting a sentence and citing the paper in your own writing.

## Install {#install}

Installers for the first version are on their way, for macOS (Apple silicon), Windows and Linux. They will be on the [download page](/download/).

To use Lanti today, build it yourself. Install Rust with [rustup](https://rustup.rs), then run:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop
```

The last line opens the app. The command-line program is `lanti` in the same folder. On Linux, install `libxkbcommon-dev` before you build.

To have a look first, [try it in your browser](/try/), with nothing to install. The trial has one paper in it, you can’t add your own, and your browser needs WebGPU.

## The first time you open it {#first-launch}

Lanti asks a few things. You can press Return all the way through and change any of it later in Settings:

1. **What to call you.** Your name goes on the annotations you add, to tell them from those an agent adds. You can leave it empty.
2. **How it looks.** Language, light or dark, and a colour.
3. **Where your library goes.** A `Lanti` folder in Documents, unless you choose another. If the folder you choose has a library in it already, Lanti uses that one.
4. **How it fits into your computer.** Whether to open PDFs, and `.bib` and `.ris` files, with Lanti, install the `lanti` command and the instructions for agents, and, on macOS, stay in the background.

## Add your first paper {#first-paper}

Any of these works:

- Drag a PDF into the window.
- Copy a DOI, an arXiv ID or a paper’s address, and paste it in the library.
- Click “Add…” in the toolbar and type it in.

The title, authors, year and so on are looked up for you. A paper added from arXiv comes with its PDF.

No paper at hand? An empty library offers “Try it with a sample paper”.

![The library: collections and tags on the left, the papers in the middle, the details of the selected paper on the right](/pics/en-lib-light.webp)

## Read and highlight {#read}

Double-click a paper to open it. Select a sentence and click “Highlight” in the toolbar. It’s saved right away, and the PDF itself doesn’t change.

When you open the paper again, you’re back where you left off. The papers you’re reading are on the [reading shelf](/docs/read/#shelf).

## Cite {#cite}

Back in the library, select the paper and click “Copy BibTeX” or “Copy citation key” in the details on the right, then paste it where you’re writing. To get the whole project at once, choose “File › Export BibTeX…”. There’s more in [Citing](/docs/cite/).

## Where to go next {#next}

- Coming from Zotero: [Moving from Zotero](/docs/zotero/)
- Saving papers with one click: [Saving from the browser](/docs/browser/)
- Getting help from Codex or Claude: [Working with agents](/docs/agents/)
- Using several computers: [Sync and backup](/docs/sync/)
