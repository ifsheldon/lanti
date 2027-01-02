# The project folder

A project is an ordinary folder, and its files are the library itself. There’s no database hidden elsewhere. Edit them in an editor, process them with scripts or let an agent change them, and Lanti shows the result right away.

## What it looks like {#layout}

```
my-research/
  lanti.toml                      marks the project, holds its settings
  refs/                           the papers are in here
    transformers/                 a collection
      vaswani2017attention/       a paper, named by its citation key
        vaswani2017attention.pdf
        ref.bib                   its details
        metadata.toml             tags and when it was added
        lock.toml                 where the PDF came from, and its checksum
        annotation.jsonc          annotations
        assets/                   notes, slides, videos
    course/week1/                 another collection
      vaswani2017attention/
        link.toml                 a link to the paper above
```

Your manuscript and code can be in the project folder too. Lanti only looks after `refs/`.

## Each file {#each}

| File | What’s in it | Can I edit it? |
|---|---|---|
| `lanti.toml` | The project’s name, citation style and other settings | Yes |
| `KEY.pdf`, `KEY.epub` | The paper | Better not: annotations would no longer be in the right place |
| `ref.bib` | One BibTeX entry | Yes |
| `metadata.toml` | Tags and when it was added | Yes |
| `annotation.jsonc` | Annotations | Yes |
| `KEY.pdf.ocr.json` | Text recognised in a scan | Written by Lanti |
| `assets/` | Anything else about the paper | Yes, put in what you like |
| `lock.toml` | Each PDF’s download address and checksum | Written by Lanti |
| `link.toml` | Points to an item in another collection | Written by Lanti |

After editing, check that everything still reads:

```sh
lanti lib check
```

Change a citation key in the app or with `lanti lib rename`, not by renaming the folder: the key is written in several of the files.

## The project’s settings {#project}

```toml
name = "Thesis"
refs = ["refs"]
style = "apa"
locale = "en-GB"
related = [
  ["he2016deep", "vaswani2017attention"],
]
```

This is `lanti.toml`. Every line is optional, and an empty file will do.

- `name` is what the app calls the project. Without it, that’s the folder’s name.
- `refs` are the folders with the papers in them.
- `style` is the [citation style](/docs/styles/#project), so that everyone who has the project gets the same citations. For a style that doesn’t come with Lanti, put its `.csl` file beside `lanti.toml` and write the file’s name here.
- `locale` is the language of citations, for styles that don’t set their own.
- `related` has the [papers you’ve related](/docs/library/#related), a group to a line.

Comments you write in it are kept.

## Details {#bib}

```bibtex
@misc{vaswani2017attention,
  author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki},
  title = {Attention {Is} {All} {You} {Need}},
  year = {2017},
  doi = {10.48550/arXiv.1706.03762},
}
```

There’s one entry to a file, and its key is the folder’s name. Write accented and Chinese characters as they are. When BibTeX has no type for something, such as a film or a talk, its entry is a `@misc`, and `entrysubtype` says what it is.

## Tags {#metadata}

```toml
tags = ["nlp", "read closely"]
track = ["notes.md"]
added = 2026-12-22T13:32:53Z
```

`track` is optional. Files in `assets/` listed there get a checksum in `lock.toml` as well.

## Annotations {#annotations}

Each annotation is on a line of its own, so Git shows which one was added or changed.

```json
{
  "version": 1,
  "annotations": [
    {"id": "2tpc", "file": "vaswani2017attention.pdf", "page": 2, "kind": "highlight", "color": "#ffb702", "quads": [[209.84, 481.27, 363.91, 481.27, 209.84, 492.23, 363.91, 492.23]], "quote": "the Transformer, a model architecture", "comment": "core claim", "by": "Claude", "created": "2026-12-22T13:32:54Z"}
  ]
}
```

- `quote` is the marked text, `comment` the comment on it, and `by` who added it.
- Positions, such as `quads`, are in the PDF’s own coordinates. To add an annotation, [`lanti annotate`](/docs/agents/#annotate) is easier, since it works out the position for you.
- On a book, `chapter` and `at` take the place of `page` and `quads`: which chapter it is in, and which characters there.
- You can write `//` comments. Those on a line of their own are kept.

To see the full format of any of these files, run for example:

```sh
lanti schema annotation.jsonc
```

## What isn’t in the project {#outside}

The page you’re on, what you’ve read, how windows and lists are laid out, and your settings are kept on this computer only, outside the project. If these are lost, your papers and annotations are still there.

| System | Settings | The rest | Log |
|---|---|---|---|
| macOS | `~/Library/Application Support/reifying.lanti` | the same folder | `~/Library/Logs/reifying.lanti` |
| Windows | `%APPDATA%\reifying.lanti` | `%LOCALAPPDATA%\reifying.lanti` | `Logs` in the folder before |
| Linux | `~/.config/reifying.lanti` | `~/.local/state/reifying.lanti` | `logs` in the folder before |

To print where they are on your computer, run:

```sh
lanti paths
```

- **Settings** are in `settings.toml`. It lists every one with its default and a comment, including a few that the Settings window leaves out. Edit it, and the change shows when you come back to Lanti’s window.
- **The log** keeps the last 3 days. You can change that under “Settings › Troubleshooting”.
