# Zitierstile

Ein Zitierstil bestimmt, wie Zitationen und Literaturverzeichnis aussehen: APA, IEEE, Nature, GB/T 7714 oder der Stil, den deine Zeitschrift verlangt. Lanti bringt mehr als 11.000 davon mit. Du musst nichts installieren, und sie funktionieren auch offline.

## Einen Stil finden {#find}

Gib dort, wo du einen Stil auswählst, einen Teil des Namens ein, zum Beispiel `JAMA`, `7714` oder `nature`. Die ausgewählten Artikel erscheinen sofort in diesem Stil, im Text und im Literaturverzeichnis. So siehst du gleich, ob es der richtige ist.

Du kannst die Liste auch danach eingrenzen, wie ein Stil zitiert (Autor und Jahr, Nummern, Fußnoten), und nach Fachgebiet. Viele Zeitschriften verwenden denselben Stil wie eine andere; die Liste nennt sie. Die Sprache wählst du ganz unten, außer der Stil hat eine eigene.

In der Befehlszeile:

```sh
lanti lib style search jama
```

Am Anfang jeder Zeile steht die ID des Stils. Die gibst du bei `--style` an.

## Ein Literaturverzeichnis erstellen {#bibliography}

Klicke mit der rechten Maustaste auf die ausgewählten Artikel oder auf eine Sammlung und erstelle ein Literaturverzeichnis. Das geht auch für das ganze Projekt. Du siehst es vollständig, bevor du es kopierst, druckst oder als RTF, HTML oder Markdown speicherst. RTF lässt sich mit Word und LibreOffice öffnen. Fehlt bei einem Artikel das Jahr, ist er markiert, und mit einem Klick kannst du es ergänzen.

Schnell kopieren geht so: Wähle die Artikel aus, drücke ⇧⌘C (Ctrl+Shift+C) für das Literaturverzeichnis oder ⌥⌘C (Alt+Shift+C) für die Zitation und füge alles in deinen Text ein. Kursives bleibt kursiv. Den Stil, den du meistens brauchst, legst du in den Einstellungen fest.

Was du eingefügt hast, ändert sich nicht von selbst. Zitierst du später noch einen Artikel, kopiere das Literaturverzeichnis noch einmal.

Die Befehlszeile kann das auch:

```sh
lanti lib cite --bibliography --style ieee -o references.rtf
lanti lib cite vaswani2017attention --style apa --locator "p. 5"
```

Der erste Befehl schreibt das Literaturverzeichnis des ganzen Projekts in eine Datei. Der zweite gibt `(Vaswani et al., 2017, p. 5)` aus. Alles Weitere steht unter [Befehlszeile](/de/docs/cli/#cite).

## Ein Stil für das ganze Projekt {#project}

Trage den Stil in `lanti.toml` im Projektordner ein, und alle, die am Projekt arbeiten, bekommen dieselben Zitationen:

```toml
style = "apa"
locale = "de-DE"
```

`locale` ist die Sprache und kann wegbleiben. `style` kann auch eine `.csl`-Datei im Projektordner sein, zum Beispiel `my-journal.csl`.

## GB/T 7714 auf Chinesisch und Englisch {#gbt7714}

Suche nach `7714` und wähle einen Stil mit „双语“ (zweisprachig) im Namen. Es gibt die Ausgaben von 2025 und 2015, jeweils mit Nummern, mit Autor und Jahr oder mit Anmerkungen. Chinesische Werke bekommen dann „等“, englische „et al.“:

```text
[1] Vaswani A，Shazeer N，Parmar N，et al. Attention Is All You Need[J]. Advances in Neural Information Processing Systems，2017，30：5998-6008.
[2] 张三，李四，王五，等. 深度学习综述[J]. 计算机学报，2020，43（1）：1-20.
```

Lanti erkennt die Sprache am Titel, du musst also nichts eintragen. Soll das ganze Projekt den Stil verwenden, schreibe seine ID in `lanti.toml`:

```toml
style = "GB-T-7714—2025（顺序编码，双语）"
```

## Einen eigenen Stil hinzufügen {#own}

Hast du von deiner Zeitschrift oder Hochschule eine `.csl`-Datei bekommen, ziehe sie auf das Fenster, in dem du den Stil auswählst, oder füge sie unten in der Liste hinzu. Stimmt in der Datei etwas nicht, sagt Lanti, was es ist und in welcher Zeile.

Die Befehlszeile nimmt eine Datei oder eine Webadresse:

```sh
lanti lib style add my-journal.csl
```

Ein Stil mit derselben ID ersetzt den, den du vorher hinzugefügt hast. `lanti lib style list` zeigt deine eigenen Stile. Stile im alten Format aus der Zeit vor 2010 lassen sich nicht verwenden.

## Einen Stil ändern {#change}

Eine `.csl`-Datei ist reiner Text. Du kannst sie also in jedem Texteditor ändern oder deinen Agenten darum bitten. Nimm einen Stil als Ausgangspunkt, der deinem schon nahekommt: Alle stehen auf GitHub, beim [CSL-Projekt](https://github.com/citation-style-language/styles) und bei der [chinesischen Zotero-Community](https://github.com/zotero-chinese/styles). Speichere ihn unter einem anderen Namen und ändere `<title>` und `<id>`, dann behältst du auch das Original. Was in der Datei stehen kann, erklärt die [CSL-Dokumentation](https://docs.citationstyles.org).

Prüfe die Datei nach jeder Änderung und sieh dir das Ergebnis an:

```sh
lanti lib style check my-journal.csl
lanti lib cite --bibliography --style ./my-journal.csl
```

`check` nennt jeden Fehler mit seiner Zeile:

```text
my-journal.csl:7: there is no variable titel; is it title?
```

Wenn alles stimmt, füge den Stil zu Lanti hinzu, oder lass ihn im Projektordner und nenne ihn in `lanti.toml`.

## Von wem die Stile sind {#authors}

Die Stile stammen vom [Projekt Citation Style Language](https://citationstyles.org) und von der chinesischen Zotero-Community. Ihre vielen Autorinnen und Autoren geben sie unter der Lizenz [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) weiter. Danke an sie alle.

Die Abkürzungen der Zeitschriftennamen stammen aus der Zeitschriftenliste von MEDLINE und aus der List of Title Word Abbreviations, die [das Internationale ISSN-Zentrum](https://www.issn.org) pflegt. Auch dafür vielen Dank.
