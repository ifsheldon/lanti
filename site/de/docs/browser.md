# Aus dem Browser speichern

Öffne die Seite eines Artikels in Chrome, Edge, Safari oder Firefox, klicke auf die Erweiterung und bestätige, wohin er soll. Schon ist der Artikel in deiner Bibliothek, und sein PDF folgt.

## Die Erweiterung installieren {#install}

- **Chrome:** Installiere sie aus dem [Chrome Web Store](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip).
- **Edge:** Installiere sie aus den [Microsoft Edge-Add-Ons](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok).
- **Safari:** Sie ist in Lanti für macOS enthalten. Öffne Lanti einmal und kreuze sie dann in den Einstellungen von Safari unter „Erweiterungen“ an. Du brauchst mindestens Safari 18.4.

Chrome und Edge legen neue Erweiterungen hinter das Puzzleteil in der Symbolleiste. Pinne sie dort an, dann bleibt ihr Symbol sichtbar.

**Firefox:** Im Store gibt es die Erweiterung noch nicht. Bis dahin baust du sie aus dem [Quellcode](https://github.com/ifsheldon/lanti/tree/lanti/extension). Du brauchst Node.js, `jq`, `rsync` und `rsvg-convert`:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators
git -C zotero-pins/zotero-connectors submodule update --init src/translate src/utilities src/zotero-schema
extension/build.sh
```

Das Ergebnis liegt in `target/extension/firefox`. Öffne `about:debugging`, wähle „Dieser Firefox“, klicke auf „Temporäres Add-on laden“ und wähle `manifest.json` in diesem Ordner. Nach einem Neustart von Firefox musst du sie wieder laden.

## Einen Artikel speichern {#save}

1. Klicke auf der Seite des Artikels auf die Schaltfläche der Erweiterung.
2. Prüfe den Artikel und die Sammlung, in die er kommt. Wähle eine andere Sammlung oder füge Schlagwörter hinzu, wenn du magst.
3. Klicke auf „Speichern“ oder drücke die Eingabetaste.

Bis du speicherst, wird nichts geschrieben. Mit Esc brichst du ab.

In Chrome und Edge fragt die Erweiterung beim ersten Klick auf die Schaltfläche, ob sie die Seiten lesen darf, die du besuchst. Solange du nicht zustimmst, liest sie nichts.

Der Artikel kommt in das Projekt und die Sammlung, die du in Lanti zuletzt verwendet hast. Ist Lanti nicht geöffnet, fragt die Erweiterung, ob sie es öffnen soll.

Ist in Firefox ein PDF für sich geöffnet, erscheinen alle diese Fragen in einem kleinen eigenen Fenster.

## Mehrere auf einmal speichern {#several}

Auf einer Seite mit Suchergebnissen oder dem Inhaltsverzeichnis einer Zeitschrift zeigt die Schaltfläche eine Liste der Artikel darauf. Kreuze die an, die du möchtest. Die, die schon in deiner Bibliothek sind, sind gekennzeichnet.

## Artikel, die du schon hast {#duplicates}

Die Erweiterung sagt es dir und lässt dir die Wahl: das PDF hinzufügen oder ersetzen, die neuere Version nehmen, beide behalten, eine weitere Kopie speichern oder alles so lassen.

## Gewöhnliche Webseiten {#pages}

Steht auf einer Seite kein Artikel, den die Erweiterung lesen kann, wähle „Als Webseite speichern“, um Titel, Adresse und Datum festzuhalten. Schnappschüsse von Webseiten speichert Lanti nicht.

## Speichern, ohne das Fenster zu öffnen {#background}

Schalte unter „Einstellungen › Allgemein“ die Option „Im Hintergrund bleiben“ ein. Dann kannst du aus dem Browser speichern, auch wenn du das Fenster von Lanti geschlossen hast. Lanti startet bei der Anmeldung und zeigt ein Symbol in der Menüleiste oder im Infobereich, über das du es beenden kannst. Zeigt deine Desktop-Umgebung unter Linux keine Tray-Symbole, wie GNOME ohne eine Erweiterung dafür, wird Lanti weiterhin mit dem letzten Fenster beendet.

## Neben der Erweiterung von Zotero {#with-zotero}

Die Erweiterung von Lanti baut auf der von Zotero auf und kennt dieselben Websites. Die beiden verwenden verschiedene Ports, du kannst also beide installiert haben.
