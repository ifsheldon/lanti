# Zitieren

Jeder Artikel hat einen Zitierschlüssel, zum Beispiel `vaswani2017attention`. Damit verweist du beim Schreiben auf den Artikel, und BibTeX kümmert sich um das Literaturverzeichnis. Lanti kann [das Literaturverzeichnis auch selbst erstellen](#styles), in dem Stil, den du brauchst.

## Kopieren {#copy}

Wähle einen Artikel aus und klicke in den Details auf „Zitierschlüssel kopieren“ oder „BibTeX kopieren“. Beides steht auch im Kontextmenü. Sind mehrere Artikel ausgewählt, bekommst du alle auf einmal, die Schlüssel durch Kommas getrennt und damit fertig für `\cite{}`.

## Das ganze Projekt exportieren {#export}

„Datei › BibTeX exportieren …“ schreibt das ganze Projekt in eine einzige `.bib`-Datei. Darin steht immer jeder Artikel, egal welche Sammlung du gerade ansiehst.

Die Befehlszeile macht dasselbe, du kannst das also in das Skript aufnehmen, das deinen Aufsatz baut:

```sh
lanti lib bib -o references.bib
```

## Einige Artikel exportieren {#export-some}

Klicke mit der rechten Maustaste auf einen Artikel, mehrere ausgewählte oder eine Sammlung und wähle „Exportieren“: BibTeX, RIS, CSL JSON oder EndNote XML. Bei einer Sammlung sind die Sammlungen darin mit dabei.

## Felder weglassen {#fields}

Im kopierten BibTeX fehlen die Zusammenfassung und der Pfad der Datei auf deinem Computer. Welche Felder wegfallen, bestimmst du unter „Einstellungen › Allgemein“ bei „Ausgelassene Felder“. In deiner Bibliothek bleibt alles erhalten.

Beim Exportieren siehst du zuerst, welche Felder die Artikel haben. Was du auswählst, kommt nicht in die Datei; die Felder aus den Einstellungen sind schon ausgewählt.

In der Befehlszeile nennst du die Felder selbst:

```sh
lanti lib bib --without abstract,file -o references.bib
```

## In deinem Text {#write}

**LaTeX**

```tex
Der Transformer kommt allein mit Attention aus~\cite{vaswani2017attention}.

\bibliographystyle{plain}
\bibliography{references}
```

**Typst**

```typ
Der Transformer kommt allein mit Attention aus @vaswani2017attention.

#bibliography("references.bib")
```

**Markdown (Pandoc, Quarto)**

```md
Der Transformer kommt allein mit Attention aus [@vaswani2017attention].
```

Wie die Zitationen aussehen, bestimmen diese Programme.

## Literaturverzeichnisse und Zitierstile {#styles}

Lanti kann Zitationen und Literaturverzeichnisse auch selbst schreiben, in [mehr als 11.000 Stilen](/de/docs/styles/). Kopiere sie und füge sie in Word, LibreOffice, Google Docs oder eine E-Mail ein.

Plugins für diese Programme gibt es nicht, deshalb ändert sich das Eingefügte nicht von selbst. Wenn du in Markdown schreibst, kann Pandoc die Word-Datei erzeugen, mit denselben `.csl`-Stilen:

```sh
pandoc article.md --citeproc --bibliography references.bib --csl my-journal.csl -o article.docx
```

## Zwischen TeX und PDF springen {#synctex}

Schreibst du in LaTeX, kann Lanti den Aufsatz anzeigen, an dem du arbeitest, und mit deinem Editor im Gleichschritt halten. Baue ihn mit `-synctex=1`; `latexmk -synctex=1` geht auch.

- **Vom PDF zur Quelle:** Halte ⇧⌘ (Ctrl+Shift) gedrückt und klicke, oder klicke mit der rechten Maustaste und wähle „Zur TeX-Quelle springen“. Wähle vorher unter „Einstellungen › Reader“ deinen Editor: VS Code, Cursor, Zed, Sublime Text, Emacs, VimTeX oder ein anderes Programm.
- **Von der Quelle zum PDF:** Lass deinen Editor diesen Befehl ausführen, mit seinen eigenen Platzhaltern für Datei und Zeile:

```sh
lanti synctex forward --open --source main.tex --line 42 main.pdf
```

## Zitierschlüssel {#keys}

Der Schlüssel entsteht, wenn du einen Artikel hinzufügst: aus dem Nachnamen des Erstautors, dem Jahr und dem ersten aussagekräftigen Wort des Titels. Bei chinesischen Namen und Titeln wird Pinyin verwendet. Ist der Schlüssel schon vergeben, kommt ein `a` oder `b` dahinter.

Danach ändert er sich nie von selbst, denn vielleicht hast du ihn schon in deinem Text verwendet.

Um ihn zu ändern, klicke in den Details auf den Zitierschlüssel, gib einen neuen ein und drücke die Eingabetaste. Der Ordner, der Name des PDFs und der Schlüssel im BibTeX ändern sich gemeinsam. Dein eigenes Manuskript passt du selbst an.

Ein Schlüssel kann Buchstaben, Ziffern, `_`, `-` und `.` enthalten und beginnt mit einem Buchstaben oder einer Ziffer.

## Die Angaben ändern {#edit}

Ändere sie in den Details, oder öffne `ref.bib` im Ordner des Eintrags mit einem beliebigen Editor. Was Lanti online findet, überschreibt deine Änderungen nicht.

In den Details schreibst du ganz normalen Text, so wie er zu sehen ist. Was BibTeX braucht, ergänzt Lanti: geschweifte Klammern um Wörter, deren Großbuchstaben erhalten bleiben müssen, zum Beispiel `{BERT}`, und einen Backslash vor Zeichen wie `&` und `%`. Was du nicht änderst, bleibt so geschrieben, wie es war.
