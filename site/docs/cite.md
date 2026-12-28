# Citing

Every paper has a citation key, such as `vaswani2017attention`. You use it to point to the paper as you write, and BibTeX takes care of the bibliography. Lanti can also [make the bibliography itself](#styles), in the style you need.

## Copy {#copy}

Select a paper and click “Copy citation key” or “Copy BibTeX” in its details. Both are in the right-click menu too. With several papers selected you get them all, the keys separated by commas, ready for `\cite{}`.

## Export the whole project {#export}

“File › Export BibTeX…” writes the whole project to one `.bib` file. It always has every paper, whichever collection you’re looking at.

The command line does the same, so you can put it in the script that builds your article:

```sh
lanti lib bib -o references.bib
```

## Export some papers {#export-some}

Right-click a paper, several you’ve selected, or a collection, and choose “Export”: BibTeX, RIS, CSL JSON or EndNote XML. A collection’s export includes the collections inside it.

## Leave fields out {#fields}

BibTeX you copy goes without the abstract and without the path of the file on your computer. Choose the fields yourself under “Settings › General”, in “Fields left out”. Your library keeps them all.

An export first shows which fields the papers have. The ones you tick aren’t written to the file; those from Settings are ticked to begin with.

On the command line, name the fields:

```sh
lanti lib bib --without abstract,file -o references.bib
```

## In your writing {#write}

**LaTeX**

```tex
The Transformer relies on attention alone~\cite{vaswani2017attention}.

\bibliographystyle{plain}
\bibliography{references}
```

**Typst**

```typ
The Transformer relies on attention alone @vaswani2017attention.

#bibliography("references.bib")
```

**Markdown (Pandoc, Quarto)**

```md
The Transformer relies on attention alone [@vaswani2017attention].
```

These tools decide how citations look.

## Bibliographies and citation styles {#styles}

Lanti can also write out citations and bibliographies itself, in [more than 11,000 styles](/docs/styles/). Copy them and paste them into Word, LibreOffice, Google Docs or an email.

There are no plugins for these programs, so what you’ve pasted doesn’t change by itself. If you write in Markdown, Pandoc can make the Word file, with the same `.csl` styles:

```sh
pandoc article.md --citeproc --bibliography references.bib --csl my-journal.csl -o article.docx
```

## Jump between TeX and the PDF {#synctex}

If you write LaTeX, Lanti can show the article you’re writing and keep it in step with your editor. Build it with `-synctex=1`; `latexmk -synctex=1` works too.

- **From the PDF to the source:** hold ⇧⌘ (Ctrl+Shift) and click, or right-click and choose “Jump to TeX source”. Choose your editor first, under “Settings › Reader”: VS Code, Cursor, Zed, Sublime Text, Emacs, VimTeX or another program.
- **From the source to the PDF:** have your editor run this command, with its own words for the file and line:

```sh
lanti synctex forward --open --source main.tex --line 42 main.pdf
```

## Citation keys {#keys}

A key is made when you add a paper: the first author’s surname, the year, and the first meaningful word of the title. Chinese names and titles use pinyin. If the key is taken, `a` or `b` is added.

After that it never changes by itself, because you may have used it in your writing.

To change it, click the citation key in the details, type a new one and press Return. The folder, the PDF’s name and the key in the BibTeX change together. Update your own manuscript yourself.

A key can have letters, digits, `_`, `-` and `.`, and starts with a letter or digit.

## Change the details {#edit}

Edit them in the details, or open `ref.bib` in the item’s folder with any editor. Lanti doesn’t overwrite your changes with what it finds online.

In the details you type plain text, just as it shows. Lanti adds what BibTeX needs: braces around words that must keep their capitals, such as `{BERT}`, and a backslash before signs like `&` and `%`. What you don’t change stays as it was written.
