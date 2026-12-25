# Confronto delle prestazioni

Lanti si avvia 7 volte più velocemente di Zotero, trova i risultati in meno della metà del tempo e, con dieci articoli aperti, usa un quarto della memoria.

## Risultati {#results}

| | Lanti | Zotero 11.0 |
|---|---:|---:|
| Avvio, 500 riferimenti | 115 ms | 864 ms |
| Avvio, 5000 riferimenti | 199 ms | 1039 ms |
| Ricerca, 500 riferimenti | 33 ms | 78 ms |
| Ricerca, 5000 riferimenti | 36 ms | 110 ms |
| Memoria, solo la libreria, 500 riferimenti | 171 MB | 385 MB |
| Memoria, solo la libreria, 5000 riferimenti | 188 MB | 432 MB |
| Memoria, con dieci PDF aperti | 365 MB | 1548 MB |
| Di cui driver grafico | 81 MB | 112 MB |

Misurato il 25 dicembre 2026. Ogni numero è una mediana: di dieci esecuzioni per avvio e ricerca, di cinque per la memoria.

## Come abbiamo misurato {#method}

Una versione di sviluppo di Lanti e Zotero 11.0 sono stati eseguiti sullo stesso computer Linux con una scheda grafica NVIDIA, in finestre di 1920×1080, con gli stessi riferimenti e gli stessi PDF. Entrambi disegnavano con la scheda grafica.

- **Avvio:** dall’apertura dell’app al primo riferimento sullo schermo.
- **Ricerca:** la ricerca vera e propria, fino ai risultati sullo schermo. Zotero aspetta mezzo secondo dopo che hai smesso di scrivere. Noi abbiamo premuto Invio, che lo fa cercare subito, quindi quell’attesa non è contata.
- **Memoria:** tutta quella usata dall’app, esclusa la memoria della scheda grafica. La parte del driver grafico sono i file del driver stesso, che ogni app che disegna con la scheda carica.

## Da tenere presente {#caveats}

- Entrambe le app erano già state aperte in precedenza. Il primo avvio dopo l’accensione del computer richiede più tempo, e non l’abbiamo misurato.
- Si tratta di un solo computer. Non abbiamo misurato su macOS o Windows.
- I tuoi numeri saranno diversi, a seconda del computer e della libreria.

Gli script e il metodo completo sono pubblici, [in docs/perf nel codice sorgente](https://github.com/ifsheldon/lanti/tree/lanti/docs/perf) (in cinese).
