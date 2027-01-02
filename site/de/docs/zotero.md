# Umstieg von Zotero

Lanti kann deine ganze Zotero-Bibliothek kopieren: Einträge, Sammlungen, Schlagwörter, Notizen, Dateien und die Anmerkungen in deinen PDFs. In Zotero ändert sich nichts, und du kannst beide weiter verwenden.

## Importieren {#import}

1. Wenn du Zotero hast, bietet Lanti dir das beim ersten Öffnen an. Später wählst du im Menü „Datei“ den Befehl „Aus Zotero importieren …“ oder klickst in einer leeren Bibliothek darauf.
2. Lanti findet deine Zotero-Bibliothek von selbst. Falls nicht, wähle den Ordner, in dem `zotero.sqlite` liegt.
3. Wähle aus, was importiert wird. Neben „Meine Bibliothek“ kannst du auch Gruppenbibliotheken nehmen; jede kommt in eine Sammlung mit ihrem Namen.
4. Klicke auf „Importieren“.

Zotero kann dabei geöffnet bleiben. Es funktioniert mit Bibliotheken ab Zotero 5. Brichst du mittendrin ab, importiere einfach noch einmal, dann holt Lanti den Rest.

Auch über die Befehlszeile geht das. Mach zuerst einen Probelauf, um zu sehen, was übernommen würde:

```sh
lanti lib import zotero --dry-run
lanti lib import zotero
```

## Was woraus wird {#mapping}

| In Zotero | In Lanti |
|---|---|
| Sammlungen | Sammlungen, also Ordner. Auch leere werden übernommen |
| Ein Eintrag in mehreren Sammlungen | Er kommt in eine davon, in den anderen steht eine [Verknüpfung](/de/docs/library/#links) |
| Einträge | BibTeX in `ref.bib` |
| Zitierschlüssel | Schlüssel aus Zotero oder Better BibTeX bleiben erhalten, wo es geht. Andere werden neu gebildet und im Ergebnis aufgeführt |
| Schlagwörter, die du vergeben hast | Schlagwörter |
| Automatische Schlagwörter | Das Feld `keywords` in BibTeX |
| Zugehörige Einträge | [Zugehörige Artikel](/de/docs/library/#related) |
| Das PDF oder EPUB des Artikels | `KEY.pdf`, `KEY.epub` |
| Weitere PDFs, EPUBs, Dokumente | Anhänge des Eintrags |
| Videos, Aufnahmen, Bilder, Schnappschüsse von Webseiten | Der Ordner `assets/` des Eintrags |
| Verknüpfte Dateien | Werden mit hineinkopiert |
| Notizen | Markdown-Dateien in `assets/` |
| Hervorhebungen, Unterstreichungen, Notizen, Zeichnungen und Bereiche in PDFs und EPUBs | Anmerkungen in Lanti, an derselben Stelle und in derselben Farbe |
| Die Seite, auf der du warst | Du liest dort weiter |

## Was nicht mitkommt {#left-out}

- Einträge im Papierkorb von Zotero und Feeds.
- Zitierstile, die du selbst zu Zotero hinzugefügt hast. Lanti bringt [mehr als 11.000](/de/docs/styles/) mit. Fehlt einer, zieh seine `.csl`-Datei auf das Fenster, in dem du den Stil auswählst.
- Dateien, die nicht zu finden sind. Der Eintrag wird trotzdem übernommen, und das Ergebnis sagt dir, was fehlt. Du kannst sie [später ergänzen](#again).
- Artikel, die deine Bibliothek schon hat. Verglichen werden DOI und arXiv-ID, bei Büchern die ISBN. In der Befehlszeile holt `--force` sie trotzdem.

## Wenn in Zotero Artikel dazukommen {#again}

Importiere noch einmal. Was schon übernommen wurde, bleibt so, wie du es in Lanti hast. Änderungen, die du in Zotero an bereits importierten Einträgen machst, kommen nicht mit. Ein Eintrag, den du in Lanti gelöscht hast, kommt allerdings wieder, solange er noch in Zotero steht; lösche ihn also auch dort.

Dateien, die beim letzten Mal nicht zu finden waren, werden ergänzt, wenn sie jetzt da sind. Ihre Anmerkungen und Notizen sind schon in Lanti. Steht im Ergebnis eine fehlende Datei, lege sie in Zotero wieder an ihren Platz und importiere noch einmal.
