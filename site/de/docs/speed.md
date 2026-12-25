# Leistungsvergleich

Lanti startet 7-mal so schnell wie Zotero, sucht mehr als doppelt so schnell und braucht mit zehn offenen Artikeln nur ein Viertel des Arbeitsspeichers.

## Ergebnisse {#results}

| | Lanti | Zotero 11.0 |
|---|---:|---:|
| Start, 500 Einträge | 115 ms | 864 ms |
| Start, 5000 Einträge | 199 ms | 1039 ms |
| Suche, 500 Einträge | 33 ms | 78 ms |
| Suche, 5000 Einträge | 36 ms | 110 ms |
| Arbeitsspeicher, nur Bibliothek, 500 Einträge | 171 MB | 385 MB |
| Arbeitsspeicher, nur Bibliothek, 5000 Einträge | 188 MB | 432 MB |
| Arbeitsspeicher, zehn PDFs geöffnet | 365 MB | 1548 MB |
| Davon der Grafiktreiber | 81 MB | 112 MB |

Gemessen am 25. Dezember 2026. Jede Zahl ist ein Median: bei Start und Suche aus zehn Durchläufen, beim Arbeitsspeicher aus fünf.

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
