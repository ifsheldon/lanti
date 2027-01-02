# Synchronisieren und sichern

Deine Bibliothek ist ein Ordner, also synchronisiere sie so wie deine anderen Dateien. Lanti hat keine eigene Synchronisierung und kein Konto.

## Mit einem Cloudspeicher {#cloud}

Leg den Projektordner in iCloud Drive, OneDrive, Dropbox oder einen anderen Cloudspeicher. Auf dem anderen Computer wartest du, bis die Dateien da sind, wählst dann im Projektmenü „Projekt hinzufügen …“ und nimmst den Ordner.

Bearbeitest du die Anmerkungen eines Artikels auf zwei Computern gleichzeitig, behalten die meisten Cloudspeicher zwei Versionen der Datei. Lass die Synchronisierung zu Ende laufen, bevor du den Computer wechselst.

## Mit Git {#git}

Abgesehen von den PDFs und den Dateien, die du selbst hinzufügst, ist alles, was Lanti schreibt, Text. Jede Anmerkung und jedes BibTeX-Feld hat eine eigene Zeile, so siehst du auf einen Blick, was sich geändert hat, und beim Zusammenführen gibt es selten Konflikte.

Die PDFs von Artikeln gehören meist nicht in ein öffentliches Repository. Lass sie von Git ignorieren, wenn du ein Projekt anlegst:

```sh
lanti lib init --gitignore
```

Hast du schon ein Projekt, füge diese Zeilen in `.gitignore` ein:

```
/refs/**/*.pdf
/refs/**/*.epub
```

Wer das Repository bekommt, kann dann den Befehl unten ausführen. PDFs aus dem Internet werden von derselben Adresse wieder heruntergeladen, und Lanti prüft, ob es dieselben Dateien sind:

```sh
lanti lib fetch
```

PDFs, die du selbst hineingezogen hast, haben keine Adresse; die gibst du auf anderem Weg weiter.

## Mit anderen teilen {#share}

Teile den Ordner oder das Git-Repository. An jeder Anmerkung steht, wer sie hinzugefügt hat, mit dem Namen aus „Einstellungen › Allgemein“. Hat das Projekt einen [Zitierstil](/de/docs/styles/#project), sehen die Zitationen bei allen gleich aus. Weitere Funktionen für die Zusammenarbeit hat Lanti nicht.

## Was nicht mitwandert {#local}

Auf welcher Seite du bist und was du gelesen hast, merkt sich jeder Computer für sich.

## Sichern {#backup}

Eine Sicherungskopie des Projektordners genügt. Lanti ist noch jung, also leg wirklich eine an.
