# Command line

Nearly everything the app does with your library, the `lanti` command can do without opening a window. To install it, see [Working with agents](/docs/agents/#setup), or [Get started](/docs/#cli-only) for the command without the app.

Every command explains itself, as in `lanti lib add --help`. `lanti --help` lists them all.

## Make a project {#init}

```sh
cd my-research
lanti lib init --gitignore
```

Commands you run in this folder, or anywhere below it, now use this project, much as with Git. From elsewhere, name it with `--project FOLDER`. `--global` means your main library.

## Your library {#library}

| Command | What it does |
|---|---|
| `lanti lib add WHAT…` | Add papers: PDFs, EPUBs, DOIs, arXiv IDs, ISBNs, addresses, reference files |
| `lanti lib list` | List papers, by collection, tag, author, venue, date, reading status and more if you like |
| `lanti lib search WORDS…` | Search titles, authors, editors, years, venues, publishers, tags and citation keys |
| `lanti lib show KEY` | Everything about one paper |
| `lanti lib shelf` | The reading shelf: what you’re reading and what’s new |
| `lanti lib bib` | The BibTeX of the whole project, or of the papers named; for another format, `--to ris`, `csl-json` or `endnote-xml`; `--without abstract` leaves a field out |
| `lanti lib fetch` | Download PDFs that aren’t on this computer, and check them |
| `lanti lib complete KEY` | Look up an item to be completed once more |
| `lanti lib rename OLD NEW` | Change a citation key |
| `lanti lib move KEY… --collection PATH` | Move to another collection or project |
| `lanti lib copy KEY… --collection PATH` | Make a separate copy |
| `lanti lib link KEY… --collection PATH` | Add a link in another collection |
| `lanti lib unlink KEY… --collection PATH` | Take out of a collection without deleting |
| `lanti lib delete KEY…` | Move papers or collections to the trash |
| `lanti lib tag add TAG KEY…` | Tag several papers; `tag rename` and `tag remove` change a tag |
| `lanti lib relate KEY KEY…` | Relate papers to each other; `unrelate` takes it back |
| `lanti lib merge KEY KEY…` | Merge copies of one paper |
| `lanti lib collection rename PATH NAME` | Rename a collection; links into it follow |
| `lanti lib relocate KEY` | Find annotations again after the PDF changed |
| `lanti lib export KEY --pdf -o FILE` | Export the PDF with its annotations |
| `lanti lib import zotero` | Import from Zotero |
| `lanti lib import folder DIR` | Copy in every PDF and EPUB of a folder, its folders as collections |
| `lanti lib connector` | Receive papers from the browser extension without the app |
| `lanti lib check` | Check the project for problems |

With `lib search`, give several words without quotes: `lanti lib search attention vaswani`.

A citation key can be written `KEY` or `@KEY`.

Some examples:

```sh
lanti lib add arXiv:1706.03762v7 --collection transformers --tag nlp
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib
lanti lib list --collection transformers --year 2017- --unread
lanti lib bib -o references.bib
```

## Reference files {#ref-files}

A `.bib`, RIS or other reference file by itself, without a project.

| Command | What it does |
|---|---|
| `lanti lib file show FILE` | What is in it |
| `lanti lib file convert FILE -o OUT.ris` | Write it as BibTeX, RIS, CSL JSON or EndNote XML, and say what is lost |
| `lanti lib file rekey FILE.bib` | Give its entries citation keys like Lanti’s; `--dry-run` only lists them |
| `lanti lib file edit FILE.bib KEY --set year=2017` | Change a field, and nothing else in the file |
| `lanti lib file duplicates FILE` | Papers that are in it more than once |
| `lanti default-app` | Which app opens PDF and reference files; `--set bib,ris` makes it Lanti (on Windows it opens the settings, where you choose) |

## Citations and bibliographies {#cite}

Papers in your library, written out in a [citation style](/docs/styles/).

| Command | What it does |
|---|---|
| `lanti lib cite KEY…` | The citation, such as `(Vaswani et al., 2017)` |
| `lanti lib cite KEY… --bibliography` | The bibliography of these papers; without keys, of the whole project |
| `lanti lib cite --collection PATH` | The bibliography of a collection |
| `lanti lib style search WORDS…` | Find a style by name; `--kind numeric` and `--field biology` narrow it down |
| `lanti lib style set STYLE` | Make a style the project’s; `--locale` sets its language, `--copy` puts its file in the project too |
| `lanti lib style unset` | Take the project’s style away again |
| `lanti lib style list` | The styles you added |
| `lanti lib style add FILE` | Add a style from a `.csl` file or a web address |
| `lanti lib style remove ID` | Move a style you added to the trash |
| `lanti lib style check FILE` | Say what is wrong in a `.csl` file, and on which line |

Without `--style` you get the project’s style, or else APA. `--locale en-GB` sets the language.

For a single paper, `--locator "p. 5"` gives the place, `--prefix` and `--suffix` add words before and after, and `--suppress-author` leaves the authors out.

`-o` writes a file: `.rtf`, `.html`, `.md` or `.txt`. Without a file, choose with `--format`. Articles with page numbers get no web address unless you add `--urls`.

## Inside a paper {#pdf}

Wherever a command takes a PDF, `@KEY` means a paper in your library. A file’s path works too.

| Command | What it does |
|---|---|
| `lanti text @KEY --pages 3-5` | Get the text |
| `lanti search @KEY "words"` | Search in one paper |
| `lanti grep "words" "refs/**/*.pdf"` | Search the text of many PDFs |
| `lanti outline @KEY` | The table of contents |
| `lanti render @KEY --pages 1 -o page.png` | Turn a page into a picture |
| `lanti annotate @KEY --quote "text"` | [Highlight a sentence](/docs/agents/#annotate) |
| `lanti annotations @KEY` | List annotations |
| `lanti annotate edit @KEY --id ID --text "…"` | Change an annotation’s comment, or its colour with `--color` |
| `lanti annotate delete @KEY --id ID` | Delete an annotation |
| `lanti annotate export @KEY -o FILE.xfdf` | Export annotations |
| `lanti annotate import FILE --to @KEY` | Import annotations |
| `lanti takeoff @KEY --csv FILE.csv` | Write the measurements as a table |
| `lanti ocr @KEY` | Recognise the text in a scan. On Linux, open a scan in the app once first, to download the models. On Windows that makes it more accurate |

There are dozens more for PDFs in general: merge, split, rotate, compress, encrypt, sign, fill in forms, compare two versions and so on. See `lanti --help`. They never change a PDF in your library, nor write over the files Lanti keeps with it: use `-o` to write another file.

## Settings and logs {#paths}

`lanti paths` prints where the settings file, the logs and the list of your projects are, and which project the current folder is in. Add a name to print one path, for a script:

```sh
cat "$(lanti paths settings)"
tail "$(lanti paths app-log)"
```

## Update {#update}

The command that came with the app is updated with the app. If you installed the command alone, `lanti update` replaces it with the newest release, and `lanti update --check` only tells you whether there is one.

## In scripts {#scripts}

- `--json` gives you JSON. Errors, wrong options included, then come as JSON on standard error, with a code and often a hint.
- Commands that change your library take `--dry-run`, which says what would happen and changes nothing.
- `lanti schema lib-list` describes the output of `lanti lib list`, and so on for the others, and `lanti commands --json` lists every command and option, and every error code.
- `lanti batch` reads many tasks from standard input and runs them at the same time.
- Commands never stop to ask a question.

| Exit code | Meaning |
|---|---|
| 0 | It worked |
| 1 | It ran, and the answer is no: the paper is there already or can’t be identified, `grep` or `lib style search` found nothing, `lib cite` had nothing to cite, `lib check` or `lib style check` found errors, a conversion with `--strict` would lose details, or a rename, move or delete is done but a link to it couldn’t be put right |
| 2 | Wrong options, or no such project, item or collection |
| 3 | A file couldn’t be read or written, or another program kept changing the project |
| 4 | A file is damaged or makes no sense |
| 5 | A password is needed |
| 6 | Another failure |
| 7 | A scanner problem |
| 8 | The network or an online service failed |
