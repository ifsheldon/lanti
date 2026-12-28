# Citare

Ogni articolo ha una chiave di citazione, come `vaswani2017attention`. Mentre scrivi, la usi per rimandare all’articolo, e alla bibliografia pensa BibTeX. Lanti può anche [creare da sé la bibliografia](#styles), nello stile che ti serve.

## Copiare {#copy}

Seleziona un articolo e fai clic su “Copia chiave di citazione” o “Copia BibTeX” nei dettagli. Trovi entrambi anche nel menu del clic destro. Se selezioni più articoli li ottieni tutti, con le chiavi separate da virgole, pronte per `\cite{}`.

## Esportare tutto il progetto {#export}

“File › Esporta BibTeX…” scrive tutto il progetto in un unico file `.bib`. Contiene sempre tutti gli articoli, qualunque raccolta tu stia guardando.

Dalla riga di comando si ottiene lo stesso risultato, quindi puoi metterlo nello script che compila il tuo articolo:

```sh
lanti lib bib -o references.bib
```

## Esportare alcuni articoli {#export-some}

Fai clic destro su un articolo, su più articoli selezionati o su una raccolta, e scegli “Esporta”: BibTeX, RIS, CSL JSON o EndNote XML. L’esportazione di una raccolta comprende le raccolte al suo interno.

## Omettere dei campi {#fields}

Il BibTeX che copi non contiene l’abstract né il percorso del file sul tuo computer. Scegli tu i campi in “Impostazioni › Generali”, alla voce “Campi omessi”. Nella tua libreria resta tutto.

Quando esporti, vedi prima quali campi hanno gli articoli. Quelli che selezioni non vengono scritti nel file; quelli delle impostazioni sono già selezionati.

Dalla riga di comando, indica i campi:

```sh
lanti lib bib --without abstract,file -o references.bib
```

## Nel tuo testo {#write}

**LaTeX**

```tex
Il Transformer si basa solo sull’attenzione~\cite{vaswani2017attention}.

\bibliographystyle{plain}
\bibliography{references}
```

**Typst**

```typ
Il Transformer si basa solo sull’attenzione @vaswani2017attention.

#bibliography("references.bib")
```

**Markdown (Pandoc, Quarto)**

```md
Il Transformer si basa solo sull’attenzione [@vaswani2017attention].
```

L’aspetto delle citazioni lo decidono questi strumenti.

## Bibliografie e stili di citazione {#styles}

Lanti può anche scrivere da sé citazioni e bibliografie, in [più di 11.000 stili](/it/docs/styles/). Copiale e incollale in Word, LibreOffice, Google Docs o in un’email.

Non ci sono plugin per questi programmi, quindi quello che hai incollato non cambia da solo. Se scrivi in Markdown, Pandoc può creare il file Word con gli stessi stili `.csl`:

```sh
pandoc article.md --citeproc --bibliography references.bib --csl my-journal.csl -o article.docx
```

## Passare dal TeX al PDF e viceversa {#synctex}

Se scrivi in LaTeX, Lanti può mostrare l’articolo a cui stai lavorando e seguire il tuo editor. Compila con `-synctex=1`; va bene anche `latexmk -synctex=1`.

- **Dal PDF al sorgente:** tieni premuto ⇧⌘ (Ctrl+Shift) e fai clic, oppure fai clic destro e scegli “Vai al sorgente TeX”. Prima scegli l’editor in “Impostazioni › Lettore”: VS Code, Cursor, Zed, Sublime Text, Emacs, VimTeX o un altro programma.
- **Dal sorgente al PDF:** fai eseguire all’editor questo comando, con le sue variabili al posto del file e della riga:

```sh
lanti synctex forward --open --source main.tex --line 42 main.pdf
```

## Chiavi di citazione {#keys}

La chiave viene creata quando aggiungi un articolo: cognome del primo autore, anno e prima parola significativa del titolo. Per nomi e titoli cinesi si usa il pinyin. Se la chiave è già presa, viene aggiunta una `a`, una `b` e così via.

Da quel momento non cambia mai da sola, perché potresti averla usata in quello che scrivi.

Per cambiarla, fai clic sulla chiave di citazione nei dettagli, scrivi quella nuova e premi Invio. La cartella, il nome del PDF e la chiave nel BibTeX cambiano insieme. Il tuo manoscritto lo aggiorni tu.

Una chiave può contenere lettere, cifre, `_`, `-` e `.`, e inizia con una lettera o una cifra.

## Modificare i dati {#edit}

Modificali nei dettagli, oppure apri `ref.bib` nella cartella dell’elemento con un editor qualsiasi. Lanti non sovrascrive le tue modifiche con quello che trova online.

Nei dettagli scrivi testo normale, così come lo vedi. Lanti aggiunge quello che serve a BibTeX: parentesi graffe attorno alle parole che devono mantenere le maiuscole, come `{BERT}`, e una barra rovesciata davanti a segni come `&` e `%`. Quello che non modifichi resta scritto com’era.
