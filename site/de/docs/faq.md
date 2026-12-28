# Fragen und Antworten

## Gibt es ein Installationsprogramm? {#download}

Ja, für macOS, Windows und Linux, auf der [Download-Seite](/de/download/). Wie du es installierst, steht unter [Erste Schritte](/de/docs/#install).

## Kostet Lanti etwas? {#free}

Nein. Lanti ist Open Source unter AGPL-3.0, und alle Funktionen sind kostenlos.

## Ein Artikel wurde nicht erkannt. Was nun? {#not-recognised}

Er ist mit „Noch zu vervollständigen“ gekennzeichnet. Am schnellsten geht es so: Such die DOI des Artikels, trag sie beim Eintrag im Feld „DOI“ ein und klicke auf „Erneut versuchen“. Steht der Artikel auf arXiv, trag seine Adresse im Feld „URL“ ein. Du kannst die Angaben auch selbst ausfüllen.

## Was bedeutet „Nicht gefunden“ bei einer Anmerkung? {#unlocated}

Wird ein PDF ersetzt, sucht Lanti den markierten Text neu. Ist der Text weg oder kommt er mehr als einmal vor, rät Lanti nicht, sondern kennzeichnet die Anmerkung mit „Nicht gefunden“. Auf der Seite wird sie nicht mehr gezeichnet, in der Liste der Anmerkungen steht sie aber noch.

## Warum heißt es, der Anhang sei nicht auf diesem Computer? {#missing}

Die Angaben und Anmerkungen sind angekommen, das PDF nicht, meist weil PDFs nicht in Git liegen. Die aus dem Internet holst du mit `lanti lib fetch` zurück. Die, die du selbst hineingezogen hast, kopierst du vom anderen Computer.

## Kann ich im Dateimanager etwas verschieben oder umbenennen? {#move}

Den Ordner eines Artikels kannst du in eine andere Sammlung verschieben, aber Verknüpfungen zu ihm funktionieren dann nicht mehr. Ändere einen Zitierschlüssel nicht, indem du den Ordner umbenennst. Am sichersten machst du beides in der App oder mit `lanti lib move` und `lanti lib rename`.

## Kann ich den Text meiner Artikel durchsuchen? {#full-text}

Das Suchfeld der Bibliothek umfasst nur die Angaben zu den Artikeln. In einem geöffneten Artikel kannst du im Text suchen. Um viele Artikel zu durchsuchen, führe im Projektordner `lanti grep "Wörter" "refs/**/*.pdf"` aus.

## Kann ich in Word zitieren? {#word}

Ja, durch Einfügen. Wähle die Artikel aus, kopiere ihre Zitation oder das Literaturverzeichnis im gewünschten Stil und füge es ein. Für Word, LibreOffice und Google Docs gibt es kein Plugin, deshalb ändert sich das Eingefügte nicht von selbst. Wie es geht, steht unter [Zitierstile](/de/docs/styles/#bibliography). Für LaTeX, Typst und Markdown siehe [Zitieren](/de/docs/cite/#write).

## Gibt es eine App fürs Handy? {#mobile}

Nein. Weil die Bibliothek ein gewöhnlicher Ordner ist, kannst du die PDFs aus deinem Cloudspeicher auf dem Handy mit einer anderen App öffnen. Deine Anmerkungen siehst du dort nur, wenn du [ein PDF damit exportierst](/de/docs/read/#exchange).

## Kann ich Lanti neben Zotero verwenden? {#with-zotero}

Ja. Beim Importieren aus Zotero ändert sich dort nichts, und die beiden Apps und ihre Browsererweiterungen kommen sich nicht in die Quere. Miteinander synchronisieren sie sich allerdings nicht.

## Und wenn ich wieder wechseln will? {#leave}

Du musst nichts herausholen: Deine Artikel und ihre Angaben liegen schon als PDFs und BibTeX in deinem eigenen Ordner. Für eine andere Literaturverwaltung exportierst du eine einzige `.bib`.

## Wo melde ich ein Problem? {#report}

[Auf GitHub](https://github.com/ifsheldon/lanti/issues). Oft zeigt das Protokoll, was schiefgegangen ist: Unter „Einstellungen › Fehlerbehebung“ steht, wo die Datei liegt. Sieh sie durch, bevor du sie weitergibst, denn sie kann Dateinamen enthalten. Sie reicht 3 Tage zurück; das kannst du dort ändern.
