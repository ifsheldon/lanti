# Leistungsvergleich

Lanti startet 7-mal so schnell wie Zotero, sucht mehr als doppelt so schnell und braucht mit zehn offenen Artikeln nur ein Viertel des Arbeitsspeichers.

## Ergebnisse {#results}

| | Lanti | Zotero 11.0 |
|---|---:|---:|
| Start, 500 Einträge | 115 ms | 841 ms |
| Start, 5000 Einträge | 175 ms | 1058 ms |
| Suche, 500 Einträge | 33 ms | 79 ms |
| Suche, 5000 Einträge | 39 ms | 126 ms |
| Arbeitsspeicher, nur Bibliothek, 500 Einträge | 161 MB | 379 MB |
| Arbeitsspeicher, nur Bibliothek, 5000 Einträge | 178 MB | 426 MB |
| Arbeitsspeicher, zehn PDFs geöffnet | 367 MB | 1566 MB |
| Davon der Grafiktreiber | 72 MB | 101 MB |

Gemessen am 24. Dezember 2026. Jede Zahl ist ein Median: bei Start und Suche aus zehn Durchläufen, beim Arbeitsspeicher aus fünf.

## So haben wir gemessen {#method}

Eine Entwicklungsversion von Lanti und Zotero 11.0 liefen auf demselben Linux-Computer mit einer NVIDIA-Grafikkarte, in Fenstern von 1920×1080, mit denselben Einträgen und PDFs. Beide zeichneten mit der Grafikkarte.

- **Start:** vom Öffnen der App bis zum ersten Eintrag auf dem Bildschirm.
- **Suche:** die Suche selbst, bis die Ergebnisse auf dem Bildschirm sind. Zotero wartet erst eine halbe Sekunde, nachdem du aufgehört hast zu tippen. Wir haben die Eingabetaste gedrückt, dann sucht es sofort; diese Wartezeit ist also nicht mitgezählt.
- **Arbeitsspeicher:** alles, was die App belegt, ohne den Speicher auf der Grafikkarte. Der Anteil des Grafiktreibers sind die Dateien des Treibers selbst, die jede App lädt, die mit der Grafikkarte zeichnet.

## Was du bedenken solltest {#caveats}

- Beide Apps waren vorher schon einmal geöffnet. Der erste Start nach dem Einschalten des Computers dauert länger, den haben wir nicht gemessen.
- Das ist ein einziger Computer. Unter macOS und Windows haben wir nicht gemessen.
- Deine Zahlen werden anders aussehen, je nach Computer und Bibliothek.

Die Skripte und die vollständige Methode sind öffentlich, [im Quellcode unter docs/perf](https://github.com/ifsheldon/lanti/tree/lanti/docs/perf) (auf Chinesisch).
