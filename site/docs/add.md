# Adding papers

Drag it in, paste it, or click once in your browser. Lanti looks up the details for you.

## Drag in PDFs {#pdf}

Drag one or more PDFs over the window. Before you let go, it shows where they’ll end up:

- Over the list of papers: in the current collection.
- Over a collection on the left: in that collection.
- Over another project on the left: in that project.
- Over an item without a PDF: as its attachment.
- Over “Open only” on the right: just opened, not added to the library.

![Dragging a PDF: the window shows where it will be added](/pics/en-drag-light.webp)

Lanti copies the PDF and leaves your original where it is.

It then finds out which paper this is and looks up the details. PDFs from arXiv have their number printed on the first page, so that is used directly. Others go to Zotero’s recognition service, which gets the contents of the first 5 pages. You can [turn that off](/docs/privacy/). If you drop many PDFs at once, they’re done one after another. If you quit before they’re done, Lanti asks first, and can quit by itself once they are.

## Add a book {#books}

Drag in an EPUB the same way. Lanti reads what the book says about itself, and if that includes an ISBN or DOI, it looks up the rest. Nothing of the book’s text is sent.

An item can have both a PDF and an EPUB. Double-clicking it opens the PDF.

Books with copy protection (DRM) can be added, but Lanti can’t open them.

## Add a whole folder {#folder}

Choose “File › Import a folder of PDFs or EPUBs…”, or drag the folder over the window. Lanti first tells you how many it found. When you confirm, it copies them into the current project, and the folders inside become collections.

The folder itself stays as it is and doesn’t become a project. To use a folder where it is, [add it as a project](/docs/library/#projects). Import the same folder again later, and only what’s new is added.

## Paste an identifier or address {#identifiers}

Paste it in the library, or click “Add…” and type it in. Lanti understands:

- DOIs, such as `10.1109/CVPR.2016.90`
- arXiv IDs, such as `1706.03762`, or one version: `1706.03762v7`
- ISBNs
- Addresses of DOIs and arXiv papers
- The address of a PDF or an EPUB

An arXiv ID brings the PDF too. A DOI brings only the details: drag the PDF onto the item yourself.

## Import reference files {#files}

Drag in a file exported from other software or a database, or paste its contents. Lanti looks at what’s inside, so a wrong file extension doesn’t matter.

- **Common formats:** BibTeX, RIS, CSL JSON, EndNote, PubMed (nbib), RefWorks, Web of Science
- **Library catalogues:** MARC, MARCXML, MAB2, MODS, METS
- **Others:** Zotero RDF, OVID, Citavi, Primo, DSpace, Crossref, JSON from DataCite and OpenAlex, bookmarks exported from a browser

Citation keys in BibTeX are kept where they can be. Files need to be in UTF-8 or UTF-16. Adding from a reference file doesn’t go online or download PDFs. If a file has fields the library has no place for, Lanti names those it left out.

## Open without adding {#open-file}

A `.bib`, RIS or similar file can also be opened by itself, without adding it to the library: drop it on “Open only” on the right, or use “File › Open…”. Then you can:

- Change fields and citation keys, and save with ⌘S (Ctrl+S). In a `.bib` only what you changed is rewritten, so comments and layout stay. Other formats are saved as a new `.bib`.
- Convert it to BibTeX, RIS, CSL JSON or EndNote XML. If something doesn’t fit, you see a list before it’s saved.
- Find duplicates, and give entries citation keys that follow one rule.
- Add some of the entries, or all of them, to your library.

To open these files with a double-click, tick the kinds you want under “Settings › General”. An app you built yourself doesn’t have this.

## Start from an empty item {#blank}

Choose a kind under “File › New item”, such as journal article, book or PhD thesis, and fill in the details on the right. Tab takes you to the next field. Once there’s a title or an author, Lanti offers a proper citation key.

## Items to be completed {#incomplete}

If a PDF isn’t recognised, or you’re offline when you add it, it’s added all the same and marked “To be completed”. Select it, then:

- click “Try again” to look it up once more,
- find its DOI, type it into the DOI field and click “Try again”, or
- fill in the details yourself.

A DOI, arXiv ID or ISBN needs the network. If you’re offline, nothing is added, and you can click “Try again” later.

You can also drop or paste something that isn’t a reference, such as a picture or a Word document. Lanti asks first, then makes an item of it for you to complete.

The citation key doesn’t change by itself afterwards. Lanti asks whether you want the new one.

## Papers you already have {#duplicates}

- **The same paper.** With the same file, DOI or arXiv ID, or for a book the same ISBN, it isn’t added again and you’re taken to the one you have. If you do want two, click “Add anyway”.
- **Perhaps the same paper.** With the same title, first author and year, it’s added, and Lanti tells you which one it looks like.
- **Another version of an arXiv paper.** Lanti asks whether to replace the PDF or keep both. When you replace it, your annotations move to where their text is now. Any whose text can’t be found are marked “Unlocated”.
