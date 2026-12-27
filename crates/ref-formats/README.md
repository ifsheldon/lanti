# ref-formats

Reads bibliographic records in the formats reference managers, databases and library catalogues export,
and writes them as BibTeX, RIS, CSL JSON or EndNote XML.

Most of the readers and writers are ports of [Zotero](https://www.zotero.org)'s translators, so a file gives
what it gives there. The crate is part of [Lanti](https://github.com/ifsheldon/lanti), a reference manager and PDF reader.
It has no network, touches no files, and contains no unsafe code.

## Convert a file

```rust
use ref_formats::export::{self, Target};

let ris = b"TY  - JOUR\nAU  - Vaswani, Ashish\nTI  - Attention is all you need\nPY  - 2017\nER  - \n";

// The format is recognised by the content. The extension only settles a tie.
let file = ref_formats::read(ris, Some("ris"))?;
assert_eq!(file.format.name, "RIS");

// A record that can't be read is an error of its own; the others are kept.
let items: Vec<_> = file.records.items().into_iter().filter_map(Result::ok).collect();
assert_eq!(items[0].get("title"), Some("Attention is all you need"));

let json = export::write(&items, &file.comments, Target::CslJson);
assert!(json.contains("\"article-journal\""));
# Ok::<(), ref_formats::ReadError>(())
```

An `Item` is Zotero's: a type (`journalArticle`), fields by Zotero's names (`title`, `DOI`), creators, tags, notes and links
to files. `Item::to_saved` puts every field under its type's own name, as Zotero shows it.

`export::loses` says what a record would lose in another format, before you write it. The comments of a file go into the
formats that have a place for them; those of a `.bib` are in what `bibtex::parse_loose` gives.

## Formats

| | Read | Written |
|---|---|---|
| BibTeX and BibLaTeX | ✓ | ✓ |
| RIS | ✓ | ✓ |
| CSL JSON | ✓ | ✓ |
| EndNote XML | ✓ | ✓ |
| EndNote tagged, Refer, BibIX | ✓ | |
| PubMed XML, MEDLINE/nbib | ✓ | |
| RefWorks, Web of Science, OVID tagged | ✓ | |
| MARC, MARCXML, MAB2, MODS, METS | ✓ | |
| Zotero RDF, Bibliontology RDF | ✓ | |
| Crossref XML, DataCite JSON, OpenAlex JSON | ✓ | |
| Citavi XML, Primo, DSpace, OpenURL ContextObjects | ✓ | |
| A browser's bookmarks file | ✓ | |

Text has to be UTF-8, or UTF-16 with a byte-order mark. Older encodings are refused and not guessed.

## Change a `.bib` in place

`bibtex_edit` changes someone's file and leaves the rest of it byte for byte as it was: comments, `@string`s, the order
of the fields. A key that is renamed is renamed where other entries name it, too.

```rust
use ref_formats::{bibtex, bibtex_edit};

let text = "% my papers\n@book{old, title = {One}}\n@inbook{b, crossref = {old}}\n";
let file = bibtex::parse_loose(text);
let new = bibtex_edit::rekey(text, &file, &[(0, "knuth1984".into())])?;
assert_eq!(new, "% my papers\n@book{knuth1984, title = {One}}\n@inbook{b, crossref = {knuth1984}}\n");
# Ok::<(), bibtex_edit::EditError>(())
```

A key, a name or a value that would break the file is an error, and nothing is written.

There is more for BibTeX (`bibtex`, `latex`, `names`), for DOIs, ISBNs and ISSNs (`ids`), and for what a conversion loses (`audit`).

## Versions

Until 1.0 a new minor version (0.2, 0.3) may change the interface, and a patch version doesn't. What a file is read as may
change in any version, since Zotero's translators are followed.

## Licence

AGPL-3.0-or-later, because the code it is ported from is. Each file names what it comes from and carries its copyright.
