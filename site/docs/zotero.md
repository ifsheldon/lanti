# Moving from Zotero

Lanti can copy your whole Zotero library: items, collections, tags, notes, files and the annotations on your PDFs. Nothing in Zotero changes, and you can keep using both.

## Import {#import}

1. The first time you open Lanti, it offers this if you have Zotero. Later, choose “Import from Zotero…” in the File menu, or click it in an empty library.
2. Lanti finds your Zotero library by itself. If it doesn’t, choose the folder with `zotero.sqlite` in it.
3. Choose what to import. Besides My Library you can pick group libraries, and each goes into a collection of its own name.
4. Click “Import”.

Zotero can stay open. Libraries from Zotero 5 and later work. If you stop halfway, import again and Lanti brings in the rest.

It works from the command line too. Do a dry run first to see what would come over:

```sh
lanti lib import zotero --dry-run
lanti lib import zotero
```

## What becomes what {#mapping}

| In Zotero | In Lanti |
|---|---|
| Collections | Collections, which are folders. Empty ones come too |
| An item in several collections | It goes in one of them, with a [link](/docs/library/#links) in each of the others |
| Items | BibTeX in `ref.bib` |
| Citation keys | Keys from Zotero or Better BibTeX are kept where they can be. Others are made anew, and the result lists them |
| Tags you added | Tags |
| Automatic tags | The `keywords` field in BibTeX |
| Related items | [Related papers](/docs/library/#related) |
| The paper’s PDF or EPUB | `KEY.pdf`, `KEY.epub` |
| Other PDFs, EPUBs, documents | The item’s attachments |
| Videos, recordings, pictures, web snapshots | The item’s `assets/` folder |
| Linked files | Copied in |
| Notes | Markdown files in `assets/` |
| Highlights, underlines, notes, drawings and areas on PDFs and EPUBs | Lanti’s annotations, in the same place and colour |
| The page you were on | You carry on from there |

## What stays behind {#left-out}

- Items in Zotero’s trash, and feeds.
- Citation styles you added to Zotero yourself. [More than 11,000](/docs/styles/) come with Lanti. To add another, drop its `.csl` file on the window where you choose a style.
- Files that can’t be found. The item still comes over, and the result says what is missing. You can [add them later](#again).
- Papers your library has already, by DOI or arXiv ID, and for books by ISBN. On the command line, `--force` brings them in anyway.

## When you add more papers in Zotero {#again}

Import again. What came over before stays as you have it in Lanti. Changes you make in Zotero to items already imported don’t come over. An item you deleted in Lanti does come back if it is still in Zotero, so delete it there too.

Files that couldn’t be found the last time are added if they are there now. Their annotations and notes are in Lanti already. If you see a missing file in the result, put it back in Zotero and import again.
