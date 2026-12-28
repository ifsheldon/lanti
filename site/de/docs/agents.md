# Arbeiten mit Agenten

Lanti bringt den Befehl `lanti` mit, über den Agenten wie Codex und Claude Code Artikel finden, lesen und Textstellen hervorheben. Was sie hinzufügen, erscheint sofort im geöffneten Artikel, mit ihrem Namen daran.

Lanti hat keine eigene KI und sendet deine Artikel nie an ein Modell. Ob ein Agent das, was er liest, an seinen Anbieter sendet, hängt vom Agenten ab, den du verwendest.

## Einrichten {#setup}

Unter „Einstellungen › Allgemein“ installierst du bei „Befehlszeile und KI-Agenten“ zwei Dinge:

- **Den Befehl `lanti`.** Unter macOS installierst und entfernst du ihn hier. Unter Linux und Windows wird er mit der App installiert.
- **Den Skill für Agenten.** Eine Anleitung, die einem Agenten sagt, wie er Lanti verwendet. Sie liegt in `~/.claude/skills` (Claude Code) und `~/.agents/skills` (Codex und andere) und wird mit der App aktualisiert.

Lanti fragt auch beim ersten Öffnen danach. So installierst du den Skill über die Befehlszeile:

```sh
lanti skill install
```

Unterstützt dein Agent keine Skills, lass ihn `lanti --help` ausführen.

## Ausprobieren {#try}

Öffne deinen Agenten im Projektordner und sag ihm in normalen Worten, was du möchtest:

- „Füge 1706.03762 von arXiv zur Sammlung transformers hinzu.“
- „Welche Artikel über Reinforcement Learning seit 2020 habe ich?“
- „Lies @vaswani2017attention, heb die Stelle zu den Trainingskosten hervor und schreib einen Kommentar dazu.“
- „Prüfe jedes Zitat in draft.tex. Steht das wirklich so im Artikel?“
- „Sortiere die Artikel, die ich noch nicht gelesen habe, nach Themen in Sammlungen.“
- „Erstelle ein Literaturverzeichnis in APA für die Artikel, die in draft.md zitiert werden.“

## Einen Satz hervorheben {#annotate}

```sh
lanti annotate @vaswani2017attention --page 2 \
  --quote "the Transformer, a model architecture" \
  --comment "Kernaussage" --by Claude
```

- Nach `@` kommt der Zitierschlüssel.
- `--quote` ist Text aus dem Artikel. Lanti findet selbst, wo er steht. Kommt er nicht oder mehr als einmal vor, gibt es eine Fehlermeldung, und nichts wird geschrieben.
- `--page` ist optional. Ohne diese Angabe wird der ganze Artikel durchsucht.
- `--by` ist der Name des Agenten, damit du seine Anmerkungen von deinen unterscheiden kannst.
- `--kind` kann auch `underline`, `squiggly`, `strikeout` oder `note` sein (`note` braucht `--comment`), und `--color` ändert die Farbe.

So listest du alle Anmerkungen zu einem Artikel auf:

```sh
lanti annotations @vaswani2017attention
```

Jede hat in dieser Liste eine ID. Damit änderst oder löschst du sie:

```sh
lanti annotate edit @vaswani2017attention --id ID --text "stützt Abschnitt 3"
lanti annotate delete @vaswani2017attention --id ID
```

## Ein Literaturverzeichnis erstellen {#cite}

```sh
lanti lib cite --bibliography --style apa --format markdown \
  vaswani2017attention he2016deep
lanti lib style search nature
```

Der erste Befehl schreibt ein Literaturverzeichnis der genannten Artikel oder, wenn du keine nennst, des ganzen Projekts. Ohne `--style` gilt der Stil des Projekts, sonst APA. Der zweite findet einen [Stil](/de/docs/styles/) anhand seines Namens.

## Dateien lesen und schreiben {#files}

`lanti lib tag` vergibt Schlagwörter, entfernt sie und benennt sie um, und `lanti lib file edit` ändert die Angaben in einer `ref.bib`. Um Notizen zu schreiben, gibt es keinen Befehl: Agenten bearbeiten die Dateien im [Projektordner](/de/docs/files/) direkt und führen dann `lanti lib check` aus, um sicherzugehen, dass alles stimmt.

## Was Agenten nicht kaputt machen können {#safety}

- `lanti`-Befehle ändern nie das PDF eines Artikels. Änderungen kommen in eine Kopie, und eine Ausgabe kann die Dateien nicht ersetzen, die Lanti zu einem Artikel ablegt.
- Befehle, die deine Bibliothek ändern, kennen `--dry-run`: Damit sagen sie nur, was geschehen würde.
- Liegt das Projekt in Git, siehst du alles, was ein Agent geändert hat, und kannst es zurücknehmen.
