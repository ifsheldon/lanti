# Befehlszeile

Fast alles, was die App mit deiner Bibliothek macht, kann auch der Befehl `lanti`, ganz ohne Fenster. Wie du ihn installierst, steht unter [Arbeiten mit Agenten](/de/docs/agents/#setup), oder unter [Erste Schritte](/de/docs/#cli-only), wenn du ihn ohne die App möchtest.

Jeder Befehl erklärt sich selbst, zum Beispiel mit `lanti lib add --help`. `lanti --help` listet alle auf.

## Ein Projekt anlegen {#init}

```sh
cd my-research
lanti lib init --gitignore
```

Befehle, die du in diesem Ordner oder irgendwo darunter ausführst, verwenden jetzt dieses Projekt, ähnlich wie bei Git. Von anderswo gibst du es mit `--project ORDNER` an. `--global` steht für deine Hauptbibliothek.

## Deine Bibliothek {#library}

| Befehl | Was er tut |
|---|---|
| `lanti lib add WAS…` | Artikel hinzufügen: PDFs, EPUBs, DOIs, arXiv-IDs, ISBNs, Adressen, Literaturdateien |
| `lanti lib list` | Artikel auflisten, auf Wunsch nach Sammlung, Schlagwort, Autor, Zeitschrift oder Tagung, Datum, Lesestatus und mehr |
| `lanti lib search WÖRTER…` | In Titeln, Autoren, Herausgebern, Jahren, Zeitschriften und Tagungen, Verlagen, Schlagwörtern und Zitierschlüsseln suchen |
| `lanti lib show KEY` | Alles über einen Artikel |
| `lanti lib shelf` | Das Leseregal: was du gerade liest und was neu ist |
| `lanti lib bib` | Das BibTeX des ganzen Projekts oder nur der genannten Artikel; für ein anderes Format `--to ris`, `csl-json` oder `endnote-xml`; `--without abstract` lässt ein Feld weg |
| `lanti lib fetch` | PDFs herunterladen, die nicht auf diesem Computer sind, und sie prüfen |
| `lanti lib complete KEY` | Einen noch zu vervollständigenden Eintrag erneut nachschlagen |
| `lanti lib rename ALT NEU` | Einen Zitierschlüssel ändern |
| `lanti lib move KEY… --collection PFAD` | In eine andere Sammlung oder ein anderes Projekt verschieben |
| `lanti lib copy KEY… --collection PFAD` | Eine eigenständige Kopie anlegen |
| `lanti lib link KEY… --collection PFAD` | In einer anderen Sammlung eine Verknüpfung hinzufügen |
| `lanti lib unlink KEY… --collection PFAD` | Aus einer Sammlung herausnehmen, ohne zu löschen |
| `lanti lib delete KEY…` | Artikel oder Sammlungen in den Papierkorb legen |
| `lanti lib tag add TAG KEY…` | Mehreren Artikeln ein Schlagwort geben; `tag rename` und `tag remove` ändern eines |
| `lanti lib relate KEY KEY…` | Artikel als zugehörig markieren; `unrelate` hebt es auf |
| `lanti lib merge KEY KEY…` | Mehrere Exemplare eines Artikels zusammenführen |
| `lanti lib collection rename PFAD NAME` | Eine Sammlung umbenennen; Verknüpfungen dorthin werden angepasst |
| `lanti lib relocate KEY` | Anmerkungen wiederfinden, nachdem sich das PDF geändert hat |
| `lanti lib export KEY --pdf -o DATEI` | Das PDF mit seinen Anmerkungen exportieren |
| `lanti lib import zotero` | Aus Zotero importieren |
| `lanti lib import folder ORDNER` | Alle PDFs und EPUBs eines Ordners hineinkopieren, seine Ordner werden zu Sammlungen |
| `lanti lib connector` | Artikel von der Browsererweiterung ohne die App empfangen |
| `lanti lib check` | Das Projekt auf Probleme prüfen |

Bei `lib search` gibst du mehrere Wörter ohne Anführungszeichen an: `lanti lib search attention vaswani`.

Einen Zitierschlüssel kannst du als `KEY` oder `@KEY` schreiben.

Einige Beispiele:

```sh
lanti lib add arXiv:1706.03762v7 --collection transformers --tag nlp
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib
lanti lib list --collection transformers --year 2017- --unread
lanti lib bib -o references.bib
```

## Literaturdateien {#ref-files}

Eine `.bib`-, RIS- oder andere Literaturdatei für sich, ohne Projekt.

| Befehl | Was er tut |
|---|---|
| `lanti lib file show DATEI` | Zeigen, was darin steht |
| `lanti lib file convert DATEI -o AUSGABE.ris` | Als BibTeX, RIS, CSL JSON oder EndNote XML schreiben und sagen, was verloren geht |
| `lanti lib file rekey DATEI.bib` | Den Einträgen Zitierschlüssel wie in Lanti geben; `--dry-run` listet sie nur auf |
| `lanti lib file edit DATEI.bib KEY --set year=2017` | Ein Feld ändern und sonst nichts in der Datei |
| `lanti lib file duplicates DATEI` | Artikel, die mehr als einmal darin stehen |
| `lanti default-app` | Welche App PDFs und Literaturdateien öffnet; `--set bib,ris` legt Lanti dafür fest (unter Windows öffnen sich die Einstellungen, dort wählst du) |

## Zitationen und Literaturverzeichnisse {#cite}

Artikel aus deiner Bibliothek, ausgegeben in einem [Zitierstil](/de/docs/styles/).

| Befehl | Was er tut |
|---|---|
| `lanti lib cite KEY…` | Die Zitation, zum Beispiel `(Vaswani et al., 2017)` |
| `lanti lib cite KEY… --bibliography` | Das Literaturverzeichnis dieser Artikel; ohne Schlüssel das des ganzen Projekts |
| `lanti lib cite --collection PFAD` | Das Literaturverzeichnis einer Sammlung |
| `lanti lib style search WÖRTER…` | Einen Stil nach Namen suchen; `--kind numeric` und `--field biology` grenzen die Suche ein |
| `lanti lib style set STIL` | Einen Stil für das ganze Projekt festlegen; `--locale` bestimmt die Sprache, `--copy` legt auch seine Datei ins Projekt |
| `lanti lib style unset` | Den Stil des Projekts wieder entfernen |
| `lanti lib style list` | Die Stile, die du hinzugefügt hast |
| `lanti lib style add DATEI` | Einen Stil aus einer `.csl`-Datei oder von einer Webadresse hinzufügen |
| `lanti lib style remove ID` | Einen selbst hinzugefügten Stil in den Papierkorb legen |
| `lanti lib style check DATEI` | Sagen, was in einer `.csl`-Datei nicht stimmt und in welcher Zeile |

Ohne `--style` gilt der Stil des Projekts, sonst APA. `--locale de-DE` legt die Sprache fest.

Bei einem einzelnen Artikel nennt `--locator "p. 5"` die Stelle, `--prefix` und `--suffix` setzen Wörter davor und dahinter, und `--suppress-author` lässt die Autoren weg.

`-o` schreibt eine Datei: `.rtf`, `.html`, `.md` oder `.txt`. Ohne Datei wählst du das Format mit `--format`. Artikel mit Seitenzahlen bekommen keine Webadresse, außer du gibst `--urls` an.

## In einem Artikel {#pdf}

Überall, wo ein Befehl ein PDF erwartet, steht `@KEY` für einen Artikel in deiner Bibliothek. Der Pfad einer Datei geht auch.

| Befehl | Was er tut |
|---|---|
| `lanti text @KEY --pages 3-5` | Den Text ausgeben |
| `lanti search @KEY "Wörter"` | In einem Artikel suchen |
| `lanti grep "Wörter" "refs/**/*.pdf"` | Den Text vieler PDFs durchsuchen |
| `lanti outline @KEY` | Das Inhaltsverzeichnis |
| `lanti render @KEY --pages 1 -o seite.png` | Eine Seite in ein Bild umwandeln |
| `lanti annotate @KEY --quote "Text"` | [Einen Satz hervorheben](/de/docs/agents/#annotate) |
| `lanti annotations @KEY` | Anmerkungen auflisten |
| `lanti annotate edit @KEY --id ID --text "…"` | Den Kommentar einer Anmerkung ändern, mit `--color` ihre Farbe |
| `lanti annotate delete @KEY --id ID` | Eine Anmerkung löschen |
| `lanti annotate export @KEY -o DATEI.xfdf` | Anmerkungen exportieren |
| `lanti annotate import DATEI --to @KEY` | Anmerkungen importieren |
| `lanti takeoff @KEY --csv DATEI.csv` | Die Messungen als Tabelle schreiben |
| `lanti ocr @KEY` | Den Text in einem Scan erkennen. Unter Linux öffnest du vorher einmal einen Scan in der App, damit die Modelle heruntergeladen werden. Unter Windows wird die Erkennung dadurch genauer |

Dazu kommen Dutzende weitere für PDFs im Allgemeinen: zusammenfügen, teilen, drehen, komprimieren, verschlüsseln, signieren, Formulare ausfüllen, zwei Versionen vergleichen und so weiter. `lanti --help` zeigt sie. Sie ändern nie ein PDF in deiner Bibliothek und überschreiben auch nicht die Dateien, die Lanti dazu ablegt: Mit `-o` schreibst du in eine andere Datei.

## Einstellungen und Protokolle {#paths}

`lanti paths` gibt aus, wo die Einstellungsdatei, die Protokolle und die Liste deiner Projekte liegen und zu welchem Projekt der aktuelle Ordner gehört. Mit einem Namen dahinter bekommst du einen einzelnen Pfad, etwa für ein Skript:

```sh
cat "$(lanti paths settings)"
tail "$(lanti paths app-log)"
```

## Aktualisieren {#update}

Der Befehl, der mit der App kam, wird mit der App aktualisiert. Hast du ihn allein installiert, ersetzt `lanti update` ihn durch die neueste Version, und `lanti update --check` sagt dir nur, ob es eine gibt.

## In Skripten {#scripts}

- Mit `--json` bekommst du JSON. Fehler, auch wegen falscher Optionen, kommen dann ebenfalls als JSON über die Standardfehlerausgabe, mit einem Code und oft einem Hinweis.
- Befehle, die deine Bibliothek ändern, kennen `--dry-run`: Das sagt, was geschehen würde, und ändert nichts.
- `lanti schema lib-list` beschreibt die Ausgabe von `lanti lib list`, bei den anderen Befehlen genauso, und `lanti commands --json` listet alle Befehle, Optionen und Fehlercodes auf.
- `lanti batch` liest viele Aufgaben von der Standardeingabe und führt sie gleichzeitig aus.
- Befehle halten nie an, um etwas zu fragen.

| Exit-Code | Bedeutung |
|---|---|
| 0 | Es hat geklappt |
| 1 | Der Befehl lief, und die Antwort ist nein: Der Artikel ist schon da oder lässt sich nicht zuordnen, `grep` oder `lib style search` hat nichts gefunden, für `lib cite` gab es nichts zu zitieren, `lib check` oder `lib style check` hat Fehler gefunden, eine Umwandlung mit `--strict` würde Angaben verlieren, oder etwas wurde umbenannt, verschoben oder gelöscht, aber eine Verknüpfung dorthin ließ sich nicht anpassen |
| 2 | Falsche Optionen, oder das Projekt, den Eintrag oder die Sammlung gibt es nicht |
| 3 | Eine Datei ließ sich nicht lesen oder schreiben, oder ein anderes Programm hat das Projekt ständig geändert |
| 4 | Eine Datei ist beschädigt oder ergibt keinen Sinn |
| 5 | Ein Passwort ist nötig |
| 6 | Ein anderer Fehler |
| 7 | Ein Problem mit dem Scanner |
| 8 | Das Netzwerk oder ein Onlinedienst hat versagt |
