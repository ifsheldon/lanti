# Datenschutz und Netzwerk

Deine Artikel, Anmerkungen und Notizen bleiben auf deinem eigenen Computer. Es gibt kein Konto, und Lanti sammelt keine Nutzungsdaten.

## Wann Lanti ins Internet geht {#network}

| Wann | Was gesendet wird | An |
|---|---|---|
| Du fügst ein PDF hinzu, das Lanti nicht selbst zuordnen kann: hineingezogen, über seine Adresse oder im Browser gespeichert | Sein Dateiname, seine eingebetteten Angaben sowie Text und Layout der ersten 5 Seiten | Den Erkennungsdienst von Zotero |
| Du fügst einen Artikel per DOI, arXiv-ID oder ISBN hinzu, oder ein PDF oder EPUB wurde zugeordnet | Diese Kennung | doi.org, arXiv oder Bibliothekskataloge |
| Du fügst einen Artikel von arXiv oder über eine Adresse hinzu | Eine Anfrage nach dem PDF | Die Website, auf der es liegt |
| Du fügst einen Zitierstil über eine Adresse hinzu | Eine Anfrage nach dem Stil | Die Website, auf der er liegt |
| Einmal am Tag, um nach einer neuen Version zu suchen | Die Version, die du hast | GitHub |
| Du lässt zum ersten Mal Text in einem Scan erkennen (Windows und Linux) | Eine Anfrage nach dem Erkennungsmodell, nichts aus deiner Datei | Den Server von Darkline |
| Du signierst ein PDF über einen Anbieter in der Cloud oder mit einem Zeitstempel | Ein Hash zum Signieren und bei der Cloud deine Anmeldung, nichts vom Inhalt des PDFs | Den Anbieter, den du gewählt hast |
| Du schaltest in den Einstellungen „EU-Vertrauensliste prüfen“ ein oder aktualisierst die Liste | Eine Anfrage nach den Listen | Die Europäische Kommission und die EU-Mitgliedstaaten |

Bei PDFs von arXiv steht die Nummer auf der ersten Seite. Diese Nummer genügt, deshalb wird nichts von ihrem Inhalt gesendet. Text in Scans wird ausschließlich auf deinem Computer erkannt.

## Abschalten {#switches}

Unter „Einstellungen › Allgemein“ gibt es bei „Netzwerk“ vier Schalter:

- **Abgelegte PDFs automatisch erkennen.** Das gilt auch für PDFs, die über eine Adresse oder aus dem Browser kommen. Ist der Schalter aus, werden Artikel, die sich auf deinem Computer nicht zuordnen lassen, mit „Noch zu vervollständigen“ gekennzeichnet, und du füllst sie aus.
- **Bibliografische Daten nachschlagen.** Ist der Schalter aus, hat ein über seine Kennung hinzugefügter Artikel nur diese.
- **PDFs von Artikeln laden.** Ist der Schalter aus, ziehst du die PDFs selbst hinein. Fügst du die Adresse eines PDFs ein, wird es trotzdem heruntergeladen.
- **Automatisch nach Updates suchen.** Ist der Schalter aus, geschieht das nur, wenn du „Nach Updates suchen“ wählst.

Eine neue Version wird von selbst heruntergeladen und beim Beenden installiert. Möchtest du vorher gefragt werden, schalte bei „Updates“ die Option „Updates automatisch laden“ aus.

Eine selbst gebaute Version sucht nicht nach Updates und hat den letzten Schalter nicht.

## Die Befehlszeile {#cli}

Für `lanti`-Befehle, die du oder ein Agent ausführt, gelten diese Schalter nicht. Ins Internet gehen vor allem `lib add`, `lib complete`, `lib fetch` und `update`.

## Die Browsererweiterung {#extension}

Die Erweiterung sendet nichts an uns. Sie hat kein Konto, keine Statistik und keine Werbung, und sie speichert nichts auf den Servern von Zotero. In Chrome und Edge fragt sie, bevor sie etwas liest.

- **Auf den Seiten, die du öffnest,** prüft sie im Browser, ob es dort einen Artikel zum Speichern gibt, damit ihre Schaltfläche das anzeigen kann. Was sie findet, bleibt im Browser.
- **Wenn du auf ihre Schaltfläche klickst,** liest sie diese Seite: die Angaben zum Artikel, Adresse und Titel der Seite und das PDF oder EPUB. Sie übergibt das an Lanti auf demselben Computer und an niemanden sonst.
- **Um einen Artikel nachzuschlagen,** ruft sie die Website selbst, doi.org, arXiv oder Bibliothekskataloge auf.
- **Cookies** werden nur verwendet, um auf der Website, bei der du angemeldet bist, die Angaben zum Artikel zu lesen und sein PDF oder EPUB zu laden, so wie es der Browser täte. Sie werden weder gespeichert noch an Lanti übergeben.
- **Wenn du über den Proxy deiner Hochschulbibliothek liest,** merkt sie sich die Adresse des Proxys und die Websites, die du darüber öffnest. Das bleibt im Browser; in den Einstellungen der Erweiterung kannst du es ändern oder abschalten.

Wir verkaufen diese Daten nicht, geben sie nicht weiter und verwenden sie für nichts anderes, als die Artikel zu speichern, die du auswählst. Der Umgang der Erweiterung mit Daten folgt der Nutzerdatenrichtlinie des Chrome Web Store (User Data Policy), einschließlich der Anforderungen zur eingeschränkten Nutzung (Limited Use).

Den Port, auf dem Lanti lauscht, erreichen nur Programme auf deinem Computer. Webseiten können ihn nicht nutzen.

## Agenten {#agents}

Lanti ruft keine KI-Modelle auf. Lässt du einen Agenten einen Artikel lesen, hängt es von diesem Agenten ab, ob der Inhalt an seinen Anbieter geht.

## Diese Website {#site}

Sie wertet keine Besuche aus und lädt keine Schriften oder Skripte von anderswo. Die Testversion im Browser lädt einen Beispielartikel von arXiv.
