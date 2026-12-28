# Erste Schritte

Mit Lanti sammelst, liest und zitierst du wissenschaftliche Artikel. Diese Seite begleitet dich vom Installieren über den ersten Artikel und den ersten hervorgehobenen Satz bis zum Zitat in deinem eigenen Text.

## Installieren {#install}

Lanti bekommst du auf der [Download-Seite](/de/download/).

- **macOS:** Öffne die `.dmg` und zieh Lanti in den Ordner „Programme“. Du brauchst einen Mac mit Apple-Chip und mindestens macOS 13.
- **Windows:** Starte das Installationsprogramm. Es ist noch nicht signiert, deshalb zeigt Windows eine Warnung: Klicke auf „Weitere Informationen“ und dann auf „Trotzdem ausführen“. Danach zeigt der Explorer die erste Seite einer PDF-Datei und eine Vorschau an.
- **Linux:** Führe den Befehl unten aus, oder lade ein Paket herunter und installiere es mit `sudo apt install ./DATEI.deb` oder `sudo dnf install ./DATEI.rpm`. Du brauchst mindestens Ubuntu 22.04, Debian 12 oder Fedora 35.

```sh
curl -fsSL https://github.com/ifsheldon/lanti/releases/latest/download/install.sh | sh
```

Unter macOS, unter Windows und nach der Installation mit diesem Befehl aktualisiert sich Lanti selbst. Hast du ein Linux-Paket installiert, sagt es dir, wenn es eine neue Version gibt, und du lädst sie herunter.

Unter Windows kannst du Lanti auch installieren, indem du das in der PowerShell ausführst:

```powershell
irm https://github.com/ifsheldon/lanti/releases/latest/download/install.ps1 | iex
```

Du willst erst einmal schauen? [Probier Lanti im Browser aus](/try/), ganz ohne Installation. Diese Testversion enthält eine Kurzgeschichte und einen Artikel, eigene kannst du dort nicht hinzufügen, und dein Browser muss WebGPU unterstützen.

## Nur die Befehlszeile {#cli-only}

Die App bringt den Befehl `lanti` mit. Wo du die App nicht brauchst, etwa auf einem Server, kannst du den Befehl auch allein installieren.

Unter macOS und Linux führst du das im Terminal aus:

```sh
curl -fsSL https://lanti.reify.ing/install-cli.sh | sh
```

Unter Windows führst du das in der PowerShell aus:

```powershell
irm https://lanti.reify.ing/install-cli.ps1 | iex
```

Administratorrechte brauchst du nicht. Ein Mac muss einen Apple-Chip haben, bei Linux geht jede Distribution. Später aktualisierst du mit `lanti update`.

Unter macOS und Linux landet der Befehl in `~/.local/bin`. Findet dein Terminal `lanti` nicht, füge diesen Ordner zu deinem `PATH` hinzu.

## Selbst bauen {#build}

Installiere Rust mit [rustup](https://rustup.rs), unter Linux außerdem `libxkbcommon-dev`. Dann führst du aus:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop
```

Die letzte Zeile öffnet die App. Der Befehl heißt `lanti` und liegt im selben Ordner.

## Beim ersten Öffnen {#first-launch}

Lanti stellt dir ein paar Fragen. Du kannst jedes Mal einfach die Eingabetaste drücken und alles später in den Einstellungen ändern:

1. **Wie du heißt.** Dein Name steht auf den Anmerkungen, die du hinzufügst, damit sie sich von denen eines Agenten unterscheiden. Du kannst das Feld leer lassen.
2. **Wie Lanti aussieht.** Sprache, hell oder dunkel, und eine Farbe.
3. **Wo deine Bibliothek liegt.** In einem Ordner `Lanti` in deinen Dokumenten, wenn du keinen anderen wählst. Ist im gewählten Ordner schon eine Bibliothek, verwendet Lanti diese. Außerdem fragt es, ob PDFs automatisch erkannt werden sollen; dafür [gehen ihre ersten Seiten an den Dienst von Zotero](/de/docs/privacy/).
4. **Deine Zotero-Bibliothek**, falls es auf diesem Computer eine gibt: Du kannst sie gleich [nach Lanti kopieren](/de/docs/zotero/) oder das überspringen und später über das Menü „Datei“ nachholen.
5. **Wie sich Lanti in deinen Computer einfügt.** Ob Lanti PDFs sowie `.bib`- und `.ris`-Dateien öffnet, ob der Befehl `lanti` und die Anleitung für Agenten installiert werden und ob Lanti unter macOS im Hintergrund bleibt.

## Den ersten Artikel hinzufügen {#first-paper}

Das geht auf jedem dieser Wege:

- Zieh ein PDF ins Fenster.
- Kopiere eine DOI, eine arXiv-ID oder die Adresse eines Artikels und füge sie in der Bibliothek ein.
- Klicke in der Werkzeugleiste auf „Hinzufügen …“ und gib sie ein.

Titel, Autoren, Jahr und alles Weitere schlägt Lanti für dich nach. Ein Artikel von arXiv kommt mit seinem PDF.

Gerade keinen Artikel zur Hand? In einer leeren Bibliothek findest du „Mit einer Beispielarbeit ausprobieren“.

![Die Bibliothek: links Sammlungen und Schlagwörter, in der Mitte die Artikel, rechts die Details des ausgewählten Artikels](/pics/en-lib-light.webp)

## Lesen und hervorheben {#read}

Doppelklicke auf einen Artikel, um ihn zu öffnen. Wähle einen Satz aus und klicke in der Werkzeugleiste auf „Hervorheben“. Das wird sofort gespeichert, und das PDF selbst ändert sich nicht.

Öffnest du den Artikel wieder, bist du an der Stelle, an der du aufgehört hast. Die Artikel, die du gerade liest, stehen im [Leseregal](/de/docs/read/#shelf).

## Zitieren {#cite}

Zurück in der Bibliothek wählst du den Artikel aus, klickst rechts in den Details auf „BibTeX kopieren“ oder „Zitierschlüssel kopieren“ und fügst das Kopierte in deinen Text ein. Schreibst du in Word, wähle nach einem Rechtsklick auf den Artikel „Kopieren als › Literaturverzeichnis“: Eingefügt wird dann die fertige Literaturangabe. Das ganze Projekt auf einmal bekommst du mit „Datei › BibTeX exportieren …“. Mehr dazu steht unter [Zitieren](/de/docs/cite/) und [Zitierstile](/de/docs/styles/).

## Wie es weitergeht {#next}

- Du kommst von Zotero: [Umstieg von Zotero](/de/docs/zotero/)
- Artikel mit einem Klick speichern: [Aus dem Browser speichern](/de/docs/browser/)
- Codex oder Claude helfen lassen: [Arbeiten mit Agenten](/de/docs/agents/)
- Mehrere Computer verwenden: [Synchronisieren und sichern](/de/docs/sync/)
