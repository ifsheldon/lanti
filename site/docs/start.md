# Get started

Lanti helps you collect, read and cite papers. This page takes you through installing it, adding a first paper, highlighting a sentence and citing the paper in your own writing.

## Install {#install}

Get it from the [download page](/download/).

- **macOS:** open the `.dmg` and drag Lanti to Applications. You need a Mac with Apple silicon and macOS 13 or later.
- **Windows:** run the installer. It isn’t signed yet, so Windows shows a warning: click “More info”, then “Run anyway”. Once it’s in, Explorer shows the first page of a PDF and previews it.
- **Linux:** run the command below, or download a package and install it with `sudo apt install ./FILE.deb` or `sudo dnf install ./FILE.rpm`. You need Ubuntu 22.04, Debian 12, Fedora 35 or later.

```sh
curl -fsSL https://github.com/ifsheldon/lanti/releases/latest/download/install.sh | sh
```

On macOS, on Windows and with this command, Lanti updates itself. With a Linux package, it tells you about a new version and you download it.

On Windows, you can also install it by running this in PowerShell:

```powershell
irm https://github.com/ifsheldon/lanti/releases/latest/download/install.ps1 | iex
```

To have a look first, [try it in your browser](/try/), with nothing to install. The trial has a short story and a paper in it, you can’t add your own, and your browser needs WebGPU.

## The command line alone {#cli-only}

The app comes with the `lanti` command. Where you don’t need the app, on a server for example, you can install the command by itself.

On macOS and Linux, run this in a terminal:

```sh
curl -fsSL https://lanti.reify.ing/install-cli.sh | sh
```

On Windows, run this in PowerShell:

```powershell
irm https://lanti.reify.ing/install-cli.ps1 | iex
```

You don’t need to be an administrator. A Mac needs Apple silicon; any Linux distribution will do. To update it later, run `lanti update`.

On macOS and Linux, the command goes in `~/.local/bin`. If your terminal can’t find `lanti`, add that folder to your `PATH`.

## Build it yourself {#build}

Install Rust with [rustup](https://rustup.rs), and on Linux also `libxkbcommon-dev`. Then run:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop
```

The last line opens the app. The command is `lanti` in the same folder.

## The first time you open it {#first-launch}

Lanti asks a few things. You can press Return all the way through and change any of it later in Settings:

1. **What to call you.** Your name goes on the annotations you add, to tell them from those an agent adds. You can leave it empty.
2. **How it looks.** Language, light or dark, and a colour.
3. **Where your library goes.** A `Lanti` folder in Documents, unless you choose another. If the folder you choose has a library in it already, Lanti uses that one. It also asks whether to recognise PDFs automatically, which [sends their first pages to Zotero’s service](/docs/privacy/).
4. **Your Zotero library**, if there is one on this computer: [copy it into Lanti](/docs/zotero/) now, or skip this and do it later from the File menu.
5. **How it fits into your computer.** Whether to open PDFs, and `.bib` and `.ris` files, with Lanti, install the `lanti` command and the instructions for agents, and, on macOS, stay in the background.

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

Back in the library, select the paper and click “Copy BibTeX” or “Copy citation key” in the details on the right, then paste it where you’re writing. For Word, right-click the paper and choose “Copy as › Bibliography”: what you paste is a finished reference. To get the whole project at once, choose “File › Export BibTeX…”. There’s more in [Citing](/docs/cite/) and [Citation styles](/docs/styles/).

## Where to go next {#next}

- Coming from Zotero: [Moving from Zotero](/docs/zotero/)
- Saving papers with one click: [Saving from the browser](/docs/browser/)
- Getting help from Codex or Claude: [Working with agents](/docs/agents/)
- Using several computers: [Sync and backup](/docs/sync/)
