# Der Projektordner

Ein Projekt ist ein gewöhnlicher Ordner, und seine Dateien sind die Bibliothek selbst. Es gibt keine Datenbank, die anderswo versteckt liegt. Bearbeite die Dateien in einem Editor, verarbeite sie mit Skripten oder lass sie von einem Agenten ändern: Lanti zeigt das Ergebnis sofort.

## So sieht er aus {#layout}

```
my-research/
  lanti.toml                      kennzeichnet das Projekt, enthält seine Einstellungen
  refs/                           hier liegen die Artikel
    transformers/                 eine Sammlung
      vaswani2017attention/       ein Artikel, benannt nach seinem Zitierschlüssel
        vaswani2017attention.pdf
        ref.bib                   seine bibliografischen Angaben
        metadata.toml             Schlagwörter und wann er hinzugefügt wurde
        lock.toml                 woher das PDF stammt, und seine Prüfsumme
        annotation.jsonc          Anmerkungen
        assets/                   Notizen, Folien, Videos
    course/week1/                 eine weitere Sammlung
      vaswani2017attention/
        link.toml                 eine Verknüpfung mit dem Artikel oben
```

Auch dein Manuskript und dein Code können im Projektordner liegen. Lanti kümmert sich nur um `refs/`.

## Die einzelnen Dateien {#each}

| Datei | Was darin steht | Kann ich sie bearbeiten? |
|---|---|---|
| `lanti.toml` | Name, Zitierstil und andere Einstellungen des Projekts | Ja |
| `KEY.pdf`, `KEY.epub` | Der Artikel | Besser nicht: Die Anmerkungen säßen nicht mehr an der richtigen Stelle |
| `ref.bib` | Ein BibTeX-Eintrag | Ja |
| `metadata.toml` | Schlagwörter und wann der Artikel hinzugefügt wurde | Ja |
| `annotation.jsonc` | Anmerkungen | Ja |
| `KEY.pdf.ocr.json` | In einem Scan erkannter Text | Schreibt Lanti |
| `assets/` | Alles andere zum Artikel | Ja, leg hinein, was du willst |
| `lock.toml` | Download-Adresse und Prüfsumme jedes PDFs | Schreibt Lanti |
| `link.toml` | Verweist auf einen Eintrag in einer anderen Sammlung | Schreibt Lanti |

Prüfe nach dem Bearbeiten, ob sich noch alles lesen lässt:

```sh
lanti lib check
```

Ändere einen Zitierschlüssel in der App oder mit `lanti lib rename`, nicht durch Umbenennen des Ordners: Der Schlüssel steht in mehreren der Dateien.

## Die Einstellungen des Projekts {#project}

```toml
name = "Thesis"
refs = ["refs"]
style = "apa"
locale = "en-GB"
related = [
  ["he2016deep", "vaswani2017attention"],
]
```

Das ist `lanti.toml`. Jede Zeile ist optional, auch eine leere Datei genügt.

- `name` ist der Name des Projekts in der App. Fehlt er, gilt der Name des Ordners.
- `refs` sind die Ordner, in denen die Artikel liegen.
- `style` ist der [Zitierstil](/de/docs/styles/#project). So bekommen alle, die das Projekt haben, dieselben Zitationen. Für einen Stil, den Lanti nicht mitbringt, legst du seine `.csl`-Datei neben `lanti.toml` und schreibst hier ihren Namen hin.
- `locale` ist die Sprache der Zitationen, falls der Stil keine eigene festlegt.
- `related` enthält die [zugehörigen Artikel](/de/docs/library/#related), eine Gruppe pro Zeile.

Kommentare, die du hineinschreibst, bleiben erhalten.

## Bibliografische Angaben {#bib}

```bibtex
@misc{vaswani2017attention,
  author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki},
  title = {Attention {Is} {All} {You} {Need}},
  year = {2017},
  doi = {10.48550/arXiv.1706.03762},
}
```

Jede Datei enthält einen Eintrag, und sein Schlüssel ist der Name des Ordners. Umlaute, Buchstaben mit Akzent und chinesische Zeichen schreibst du so, wie sie sind. Hat BibTeX für etwas keinen Typ, zum Beispiel für einen Film oder einen Vortrag, ist der Eintrag ein `@misc`, und in `entrysubtype` steht, was es ist.

## Schlagwörter {#metadata}

```toml
tags = ["nlp", "gründlich lesen"]
track = ["notes.md"]
added = 2026-12-22T13:32:53Z
```

`track` ist optional. Für Dateien aus `assets/`, die dort aufgeführt sind, steht ebenfalls eine Prüfsumme in `lock.toml`.

## Anmerkungen {#annotations}

Jede Anmerkung steht in einer eigenen Zeile, so zeigt Git, welche hinzugekommen ist oder sich geändert hat.

```json
{
  "version": 1,
  "annotations": [
    {"id": "2tpc", "file": "vaswani2017attention.pdf", "page": 2, "kind": "highlight", "color": "#ffb702", "quads": [[209.84, 481.27, 363.91, 481.27, 209.84, 492.23, 363.91, 492.23]], "quote": "the Transformer, a model architecture", "comment": "Kernaussage", "by": "Claude", "created": "2026-12-22T13:32:54Z"}
  ]
}
```

- `quote` ist der markierte Text, `comment` der Kommentar dazu, und `by` sagt, wer die Anmerkung hinzugefügt hat.
- Positionen wie `quads` sind in den Koordinaten des PDFs angegeben. Eine Anmerkung hinzuzufügen ist mit [`lanti annotate`](/de/docs/agents/#annotate) einfacher, denn der Befehl ermittelt die Position für dich.
- In einem Buch stehen `chapter` und `at` anstelle von `page` und `quads`: in welchem Kapitel die Anmerkung ist und bei welchen Zeichen darin.
- Du kannst `//`-Kommentare schreiben. Die, die in einer eigenen Zeile stehen, bleiben erhalten.

Das vollständige Format jeder dieser Dateien zeigt dir zum Beispiel dieser Befehl:

```sh
lanti schema annotation.jsonc
```

## Was nicht im Projekt liegt {#outside}

Auf welcher Seite du bist, was du gelesen hast, wie Fenster und Listen angeordnet sind und deine Einstellungen: Das alles bleibt nur auf diesem Computer, außerhalb des Projekts. Geht es verloren, sind deine Artikel und Anmerkungen trotzdem noch da.

| System | Einstellungen | Der Rest | Protokoll |
|---|---|---|---|
| macOS | `~/Library/Application Support/reifying.lanti` | derselbe Ordner | `~/Library/Logs/reifying.lanti` |
| Windows | `%APPDATA%\reifying.lanti` | `%LOCALAPPDATA%\reifying.lanti` | `Logs` im Ordner links davon |
| Linux | `~/.config/reifying.lanti` | `~/.local/state/reifying.lanti` | `logs` im Ordner links davon |

Wo sie auf deinem Computer liegen, gibt dieser Befehl aus:

```sh
lanti paths
```

- **Die Einstellungen** stehen in `settings.toml`. Die Datei führt jede mit ihrem Standardwert und einem Kommentar auf, auch einige, die im Einstellungsfenster fehlen. Bearbeite sie, und die Änderung gilt, sobald du zum Fenster von Lanti zurückkehrst.
- **Das Protokoll** reicht 3 Tage zurück. Das kannst du unter „Einstellungen › Fehlerbehebung“ ändern.
