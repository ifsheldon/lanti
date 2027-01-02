# Artikel hinzufügen

Zieh sie hinein, füge sie ein oder klicke einmal im Browser. Die Angaben schlägt Lanti für dich nach.

## PDFs hineinziehen {#pdf}

Zieh ein oder mehrere PDFs über das Fenster. Noch bevor du loslässt, siehst du, wo sie landen:

- Über der Artikelliste: in der aktuellen Sammlung.
- Über einer Sammlung links: in dieser Sammlung.
- Über einem anderen Projekt links: in diesem Projekt.
- Über einem Eintrag ohne PDF: als dessen Anhang.
- Über „Nur öffnen“ rechts: nur geöffnet, nicht zur Bibliothek hinzugefügt.

![Ein PDF wird hineingezogen: Das Fenster zeigt, wo es hinzugefügt wird](/pics/en-drag-light.webp)

Lanti kopiert das PDF und lässt dein Original, wo es ist.

Dann stellt es fest, um welchen Artikel es sich handelt, und schlägt die Angaben nach. Bei PDFs von arXiv steht die Nummer auf der ersten Seite, die nimmt Lanti direkt. Die anderen gehen an den Erkennungsdienst von Zotero, der den Inhalt der ersten 5 Seiten bekommt. Das kannst du [abschalten](/de/docs/privacy/). Legst du viele PDFs auf einmal ab, kommt eines nach dem anderen dran. Beendest du Lanti vorher, fragt es nach und kann sich von selbst beenden, sobald alle fertig sind.

## Ein Buch hinzufügen {#books}

Zieh ein EPUB genauso hinein. Lanti liest, was das Buch über sich selbst sagt, und schlägt den Rest nach, wenn eine ISBN oder DOI dabei ist. Vom Text des Buchs wird nichts gesendet.

Ein Eintrag kann ein PDF und ein EPUB haben. Ein Doppelklick öffnet das PDF.

Bücher mit Kopierschutz (DRM) kannst du hinzufügen, aber Lanti kann sie nicht öffnen.

## Einen ganzen Ordner hinzufügen {#folder}

Wähle „Datei › Ordner mit PDFs oder EPUBs importieren …“ oder zieh den Ordner über das Fenster. Lanti sagt dir zuerst, wie viele Dateien es gefunden hat. Bestätigst du, kopiert es sie ins aktuelle Projekt, und die Ordner darin werden zu Sammlungen.

Der Ordner selbst bleibt, wie er ist, und wird nicht zum Projekt. Willst du einen Ordner dort verwenden, wo er liegt, [füge ihn als Projekt hinzu](/de/docs/library/#projects). Importierst du denselben Ordner später noch einmal, kommt nur das Neue dazu.

## Eine Kennung oder Adresse einfügen {#identifiers}

Füge sie in der Bibliothek ein, oder klicke auf „Hinzufügen …“ und gib sie ein. Lanti versteht:

- DOIs wie `10.1109/CVPR.2016.90`
- arXiv-IDs wie `1706.03762` oder eine bestimmte Version: `1706.03762v7`
- ISBNs
- Adressen von DOIs und arXiv-Artikeln
- Die Adresse eines PDFs oder EPUBs

Mit einer arXiv-ID kommt auch das PDF. Mit einer DOI kommen nur die Angaben: Das PDF ziehst du selbst auf den Eintrag.

## Literaturdateien importieren {#files}

Zieh eine Datei hinein, die du aus einem anderen Programm oder einer Datenbank exportiert hast, oder füge ihren Inhalt ein. Lanti schaut auf den Inhalt, eine falsche Dateiendung stört also nicht.

- **Gängige Formate:** BibTeX, RIS, CSL JSON, EndNote, PubMed (nbib), RefWorks, Web of Science
- **Bibliothekskataloge:** MARC, MARCXML, MAB2, MODS, METS
- **Weitere:** Zotero RDF, OVID, Citavi, Primo, DSpace, Crossref, JSON von DataCite und OpenAlex, aus einem Browser exportierte Lesezeichen

Zitierschlüssel in BibTeX bleiben erhalten, wo es geht. Die Dateien müssen in UTF-8 oder UTF-16 vorliegen. Beim Hinzufügen aus einer Literaturdatei geht Lanti nicht ins Internet und lädt keine PDFs. Hat eine Datei Felder, für die in der Bibliothek kein Platz ist, nennt Lanti die, die es ausgelassen hat.

## Öffnen, ohne hinzuzufügen {#open-file}

Eine `.bib`-, RIS- oder ähnliche Datei kannst du auch für sich öffnen, ohne sie zur Bibliothek hinzuzufügen: Leg sie rechts auf „Nur öffnen“ ab oder nimm „Datei › Öffnen …“. Dann kannst du:

- Felder und Zitierschlüssel ändern und mit ⌘S (Ctrl+S) speichern. In einer `.bib` wird nur neu geschrieben, was du geändert hast, Kommentare und Layout bleiben also erhalten. Andere Formate werden als neue `.bib` gespeichert.
- Die Datei in BibTeX, RIS, CSL JSON oder EndNote XML umwandeln. Passt etwas nicht hinein, siehst du vor dem Speichern eine Liste davon.
- Duplikate finden und den Einträgen einheitlich gebildete Zitierschlüssel geben.
- Einige oder alle Einträge zu deiner Bibliothek hinzufügen.

Damit sich diese Dateien per Doppelklick in Lanti öffnen, kreuze unter „Einstellungen › Allgemein“ die gewünschten Dateitypen an. In einer selbst gebauten App gibt es das nicht.

## Mit einem leeren Eintrag anfangen {#blank}

Wähle unter „Datei › Neuer Eintrag“ eine Art, zum Beispiel Zeitschriftenartikel, Buch oder Dissertation, und fülle rechts die Angaben aus. Mit der Tabulatortaste kommst du ins nächste Feld. Sobald ein Titel oder ein Autor dasteht, schlägt Lanti einen richtigen Zitierschlüssel vor.

## Einträge, die noch zu vervollständigen sind {#incomplete}

Wird ein PDF nicht erkannt oder bist du beim Hinzufügen offline, kommt es trotzdem in die Bibliothek und wird mit „Noch zu vervollständigen“ gekennzeichnet. Wähle den Eintrag aus, und dann:

- klicke auf „Erneut versuchen“, um noch einmal nachzuschlagen,
- such die DOI, trag sie im Feld „DOI“ ein und klicke auf „Erneut versuchen“, oder
- fülle die Angaben selbst aus.

Eine DOI, arXiv-ID oder ISBN braucht das Internet. Bist du offline, wird nichts hinzugefügt, und du kannst später auf „Erneut versuchen“ klicken.

Du kannst auch etwas hineinziehen oder einfügen, das keine Literaturangabe ist, etwa ein Bild oder ein Word-Dokument. Lanti fragt erst nach und legt dann einen Eintrag an, den du vervollständigst.

Der Zitierschlüssel ändert sich danach nicht von selbst. Lanti fragt dich, ob du den neuen möchtest.

## Artikel, die du schon hast {#duplicates}

- **Derselbe Artikel.** Bei gleicher Datei, DOI oder arXiv-ID, bei einem Buch auch bei gleicher ISBN, wird er nicht noch einmal hinzugefügt, und du landest bei dem, den du hast. Willst du wirklich zwei, klicke auf „Trotzdem hinzufügen“.
- **Vielleicht derselbe Artikel.** Bei gleichem Titel, Erstautor und Jahr wird er hinzugefügt, und Lanti sagt dir, welchem er ähnelt.
- **Eine andere Version eines arXiv-Artikels.** Lanti fragt, ob du das PDF ersetzen oder beide behalten willst. Ersetzt du es, wandern deine Anmerkungen dorthin, wo ihr Text jetzt steht. Ist der Text zu einer Anmerkung nicht mehr zu finden, wird sie mit „Nicht gefunden“ gekennzeichnet.
