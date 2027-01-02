# Lesen und anmerken

Doppelklicke auf einen Artikel, um ihn zu öffnen. Was du hinzufügst, wird sofort gespeichert, und das PDF selbst ändert sich nie.

## Das Leseregal {#shelf}

Das Leseregal ist der zweite Tab. Dort stehen die Artikel, die du gerade liest, jeweils mit deiner aktuellen Seite, und dahinter neue, die du noch nicht geöffnet hast. Jedes Projekt hat eine Reihe, und PDFs, die in keinem Projekt sind, stehen in einer eigenen ganz oben. Klicke auf einen Artikel, um dort weiterzulesen, wo du aufgehört hast.

![Das Leseregal: eine Reihe pro Projekt, an jedem Artikel die Seite, auf der du zuletzt warst](/pics/en-shelf-light.webp)

Sobald du einen Artikel öffnest, gilt er als angefangen. Bist du fertig, klicke mit der rechten Maustaste darauf und wähle „Als gelesen markieren“, dann verlässt er das Regal.

## Anmerken {#annotate}

Wähle Text aus und klicke in der Werkzeugleiste auf „Hervorheben“. Oder nimm zuerst das Werkzeug und markiere dann den Text.

- **Im Text:** hervorheben, unterstreichen, mit einer Wellenlinie unterstreichen, durchstreichen
- **Auf der Seite:** Notiz, Zeichnung, Rechteck, Ellipse, Linie, Pfeil, Textfeld
- **Messen:** Länge, Umfang, Fläche, Anzahl. Ist die Seite maßstäblich gezeichnet, wähle zuerst „Maßstab festlegen …“

Klicke auf eine Anmerkung, um ihre Farbe zu ändern, einen Kommentar zu schreiben oder sie zu löschen. Mit „Andere Farbe …“ mischst du dir eine eigene. Zieh an einem Ende einer Hervorhebung, um mehr oder weniger Text einzuschließen, oder an der Ecke einer Form, um ihre Größe zu ändern. ⌘Z (Ctrl+Z) widerruft.

![Ein zum Lesen geöffneter Artikel, in dem ein Satz hervorgehoben ist](/pics/en-read1-light.webp)

„Darstellung › Seitenleiste › Notizen“ öffnet rechts eine Liste aller Anmerkungen nach Seiten, auch der von Agenten. Stehen mehrere Namen darauf, kannst du dir nur einen davon anzeigen lassen.

„Darstellung › Seitenleiste › Markierungen“ zeigt sie als Tabelle unter der Seite, bei Messungen mit den Werten. Du kannst sie sortieren und filtern, jede als akzeptiert oder abgelehnt kennzeichnen und alles als CSV oder PDF exportieren.

Die Anmerkungen liegen neben dem Artikel in `annotation.jsonc`. Wie die Datei aufgebaut ist, steht unter [Der Projektordner](/de/docs/files/#annotations).

## Bücher {#books}

EPUB-Bücher öffnen sich im selben Fenster, mit demselben Leseregal, derselben Seitenleiste und derselben Suche. Klicke in der Werkzeugleiste auf „Aa“, um Schriftgröße, Schriftart und Ränder einzustellen.

Du kannst hervorheben, unterstreichen, durchstreichen und Notizen hinzufügen. Deine Anmerkungen bleiben bei ihren Wörtern, auch wenn sich die Seiten ändern. „Datei › Exportieren › PDF mit Anmerkungen …“ speichert das Buch als PDF, mit deinen Anmerkungen auf den Seiten.

Zeichnen und Messen geht nur in PDFs. Vertikaler Text wird noch nicht unterstützt, und Formeln stehen in einer Zeile.

## Anmerkungen, die schon im PDF sind {#own}

Was andere in einem PDF markiert haben, siehst du wie gewohnt, kannst es aber nicht ändern. Willst du damit arbeiten, drücke ⇧⌘P (Ctrl+Shift+P) für „Alle Befehle“ und führe „Eigene Anmerkungen des PDFs in die Bibliothek kopieren“ aus.

## Anmerkungen mit anderen PDF-Programmen austauschen {#exchange}

- **Für andere Menschen:** „Datei › Exportieren › PDF mit Anmerkungen …“ erstellt ein neues PDF, in dessen Seiten deine Anmerkungen eingezeichnet sind. Jeder Reader zeigt sie an.
- **Für andere Programme:** „Datei › Exportieren › Anmerkungen (XFDF) …“. XFDF ist ein Standardformat für Anmerkungen, das viele PDF-Programme importieren können.
- **Zurück nach Lanti:** „Datei › Anmerkungen importieren …“ und dann eine XFDF-Datei oder ein PDF. Du kannst eine `.xfdf`-Datei auch auf einem Artikel ablegen.

Anmerkungen, die du schon hast, werden übergangen und nie verdoppelt, und deine eigenen Änderungen bleiben erhalten.

## Verweise ansehen, ohne die Seite zu verlassen {#preview}

Lass den Zeiger auf einem Zitat oder auf einem Link zu einer Abbildung, Tabelle, Gleichung oder einem Abschnitt ruhen, und Lanti zeigt das Ziel gleich an Ort und Stelle. Bei einem Zitat ist das der Eintrag im Literaturverzeichnis. Klicke auf den Link, um dorthin zu springen.

Das klappt in PDFs und EPUBs, die solche Links haben. Hat ein Artikel keine, erscheint nichts.

## Split View und Fenster {#windows}

- Zieh einen Tab an den linken oder rechten Rand der Seite, um zwei Artikel nebeneinander zu sehen.
- Um einen Artikel auf beiden Seiten zu sehen, drücke ⌥⌘N (Alt+Shift+N) und wähle „Dieses Dokument“. Klicke mit der rechten Maustaste auf ein Zitat oder einen Link zu einer Abbildung und wähle „In Split View öffnen“, um das Ziel auf der anderen Seite zu sehen.
- Zieh einen Tab aus dem Fenster, dann bekommt er ein eigenes. Ein Artikel, der in zwei Fenstern geöffnet ist, zeigt in beiden dieselben Anmerkungen. Du kannst auch mit der rechten Maustaste auf den Tab klicken und „In neues Fenster bewegen“ wählen.
- Tabs können oben, unten, links oder rechts sein, die Werkzeugleiste über oder unter der Seite. Klicke mit der rechten Maustaste auf eine freie Stelle davon, um das festzulegen.
- Sind viele Tabs offen, drücke ⇧⌘A (Ctrl+Shift+O), um sie zu durchsuchen.

## Seitenfarben {#colours}

Unter „Darstellung“ in der Werkzeugleiste änderst du die Farben von Papier und Text: Original, Dunkel, Schwarz, Schnee, Sepia oder deine eigenen. Mit „App folgen“ sind die Seiten dunkel, solange die App es ist. Das gilt nur fürs Lesen. Die Datei bleibt, wie sie ist, und beim Drucken und Exportieren gelten die Originalfarben.

Fotos behalten auf dunklen Seiten ihre Farben. Sollen auch sie dunkel werden, schalte unter „Einstellungen › Reader“ die Option „Bildfarben auf dunklen Seiten behalten“ aus.

„Darstellung › Lesemodus“ setzt den Text neu, in einer einzigen Spalte. Das ist gut für schmale Fenster.

## Gescannte Artikel {#ocr}

Öffnest du einen Scan, erkennt Lanti den Text darin von selbst, sodass du ihn auswählen, durchsuchen und hervorheben kannst. Das geschieht ausschließlich auf deinem Computer. Unter Windows und Linux wird dafür beim ersten Mal ein 31 MB großes Modell heruntergeladen.

Bei einem Artikel aus deiner Bibliothek wird der Text im Ordner des Artikels abgelegt und deshalb nicht noch einmal erkannt, weder auf diesem Computer noch auf einem anderen, mit dem du synchronisierst.

Willst du selbst bestimmen, wann Text erkannt wird, schalte in den Einstellungen „Automatische Texterkennung“ aus und nimm „Werkzeuge › Text auf allen Seiten erkennen“. „Datei › Durchsuchbares PDF speichern …“ legt eine Kopie an, die den Text enthält und sich auch in anderen Programmen durchsuchen lässt.

## PDFs bearbeiten {#edit}

Lanti ist auch ein vollwertiger PDF-Editor: Text und Tabellen ändern, Bilder hinzufügen, signieren, Formulare ausfüllen, schwärzen, zuschneiden, Seiten hinzufügen und entfernen.

- **Artikel in deiner Bibliothek:** Klicke in der Werkzeugleiste auf „Bearbeiten“. Deine Änderungen werden als Kopie gespeichert, im Ordner `assets/` des Artikels, wenn du keinen anderen Ort wählst. Das Original-PDF ändert sich nicht.
- **Andere PDFs:** Bearbeite und speichere sie direkt.
- **Eine neuere Fassung eines PDFs:** „Seiten › Seiten ersetzen …“ setzt ihre Seiten an die Stelle der alten. Was du darauf angemerkt hast, bleibt erhalten.
- **Zwei Fassungen vergleichen:** „Darstellung › Vergleichen › Überlagern mit …“ legt sie übereinander. Rot ist, was nur in der alten steht, blau, was nur in der neuen steht.
- **Text, den man nicht sieht:** „Werkzeuge › Prüfen › Ausgeblendeten Text anzeigen“ listet auf, was in der Datei steht, aber auf ihren Seiten nicht zu sehen ist.
