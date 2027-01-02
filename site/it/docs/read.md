# Leggere e annotare

Fai doppio clic su un articolo per aprirlo. Quello che aggiungi viene salvato subito, e il PDF non cambia mai.

## Lo scaffale di lettura {#shelf}

Lo scaffale è la seconda scheda. Ci trovi gli articoli che stai leggendo, con la pagina a cui sei, e poi quelli nuovi che non hai ancora aperto. Ogni progetto ha la sua fila, e i PDF che non sono in nessun progetto hanno la loro, in cima. Fai clic su un articolo per riprendere da dove eri rimasto.

![Lo scaffale di lettura: una fila per ogni progetto, con la pagina a cui è rimasto ogni articolo](/pics/en-shelf-light.webp)

Un articolo conta come in lettura da quando lo apri. Quando hai finito, fai clic destro e scegli “Segna come letto”: l’articolo lascia lo scaffale.

## Annotare {#annotate}

Seleziona del testo e fai clic su “Evidenzia” nella barra degli strumenti. Oppure scegli prima lo strumento e poi segna il testo.

- **Sul testo:** evidenziazione, sottolineatura, sottolineatura ondulata, barrato
- **Sulla pagina:** nota, disegno, rettangolo, ellisse, linea, freccia, casella di testo
- **Misure:** lunghezza, perimetro, area, conteggio. Se la pagina è disegnata in scala, scegli prima “Imposta scala…”

Fai clic su un’annotazione per cambiarne il colore, scrivere un commento o eliminarla. Con “Altro colore…” ne componi uno tuo. Trascina un’estremità di un’evidenziazione per includere più o meno testo, o l’angolo di una forma per ridimensionarla. ⌘Z (Ctrl+Z) annulla.

![Un articolo aperto per la lettura, con una frase evidenziata](/pics/en-read1-light.webp)

“Vista › Barra laterale › Note” apre a destra un elenco di tutte le annotazioni, pagina per pagina, comprese quelle aggiunte dagli agenti. Se portano più di un nome, puoi mostrare solo quelle di uno.

“Vista › Barra laterale › Annotazioni” le mostra in una tabella sotto la pagina, con i valori delle misure. Puoi ordinarla, filtrarla, segnare ciascuna come accettata o rifiutata ed esportare tutto in CSV o PDF.

Le annotazioni stanno accanto all’articolo, in `annotation.jsonc`. Il formato è descritto in [La cartella del progetto](/it/docs/files/#annotations).

## Libri {#books}

I libri EPUB si aprono nella stessa finestra, con lo stesso scaffale di lettura, la stessa barra laterale e la stessa ricerca. Fai clic su “Aa” nella barra degli strumenti per regolare la dimensione del testo, il carattere e i margini.

Puoi evidenziare, sottolineare, barrare e aggiungere note. Le annotazioni restano sulle loro parole anche quando le pagine cambiano. “File › Esporta › PDF con annotazioni…” salva il libro come PDF, con le tue annotazioni sulle pagine.

Disegni e misure funzionano solo sui PDF. Il testo verticale non è ancora supportato, e le formule sono scritte su una riga.

## Annotazioni già presenti in un PDF {#own}

Quello che altri hanno segnato in un PDF si vede normalmente, ma non si può modificare. Per lavorarci, premi ⇧⌘P (Ctrl+Shift+P) per aprire “Tutti i comandi” ed esegui “Copia le annotazioni del PDF nella libreria”.

## Scambiare annotazioni con altri programmi per PDF {#exchange}

- **Per le persone:** “File › Esporta › PDF con annotazioni…” crea un nuovo PDF con le tue annotazioni disegnate sulle pagine. Qualsiasi lettore le mostra.
- **Per altri programmi:** “File › Esporta › Annotazioni (XFDF)…”. XFDF è un formato standard per le annotazioni, e molti programmi per PDF sanno importarlo.
- **Per portarle in Lanti:** “File › Importa annotazioni…”, poi un file XFDF o un PDF. Puoi anche rilasciare un file `.xfdf` su un articolo.

Le annotazioni che hai già vengono saltate, mai raddoppiate, e le tue modifiche restano.

## Vedere un riferimento senza lasciare la pagina {#preview}

Ferma il puntatore su una citazione, o su un link a una figura, una tabella, un’equazione o una sezione, e Lanti ti mostra a che cosa rimanda, lì dove sei. Per una citazione vedi la voce corrispondente nella bibliografia. Fai clic sul link per andarci.

Funziona nei PDF e negli EPUB che contengono questi link. Se un articolo non ne ha, non compare nulla.

## Split view e finestre {#windows}

- Trascina una scheda sul lato sinistro o destro della pagina per vedere due articoli affiancati.
- Per vedere lo stesso articolo su entrambi i lati, premi ⌥⌘N (Alt+Shift+N) e scegli “Questo documento”. Fai clic destro su una citazione o sul link a una figura e scegli “Apri in Split view” per vederla dall’altra parte.
- Trascina una scheda fuori dalla finestra per darle una finestra tutta sua. Un articolo aperto in due finestre mostra le stesse annotazioni in entrambe. Puoi anche fare clic destro sulla scheda e scegliere “Sposta in una nuova finestra”.
- Le schede possono stare in alto, in basso, a sinistra o a destra, e la barra degli strumenti sopra o sotto la pagina. Fai clic destro su una parte vuota delle une o dell’altra per scegliere.
- Se hai molte schede aperte, premi ⇧⌘A (Ctrl+Shift+O) per cercare tra le schede.

## Colori delle pagine {#colours}

“Vista” nella barra degli strumenti cambia i colori della carta e del testo: originale, scuro, nero, neve, seppia, o i tuoi. Con “Segui l’app” le pagine sono scure finché lo è l’app. Vale solo per la lettura. Il file resta com’è, e per la stampa e l’esportazione si usano i colori originali.

Le foto mantengono i loro colori sulle pagine scure. Per scurire anche quelle, disattiva “Mantieni i colori delle immagini sulle pagine scure” in “Impostazioni › Lettore”.

“Vista › Modalità lettura” reimpagina il testo in una sola colonna, comoda nelle finestre strette.

## Articoli scansionati {#ocr}

Quando apri una scansione, Lanti ne riconosce il testo da solo, così puoi selezionarlo, cercarlo ed evidenziarlo. Avviene tutto sul tuo computer. Su Windows e Linux, la prima volta viene scaricato un modello di 31 MB.

Per un articolo della tua libreria, il testo viene conservato nella cartella dell’articolo, quindi non serve riconoscerlo di nuovo, né su questo computer né su un altro con cui sincronizzi.

Per decidere tu quando riconoscere il testo, disattiva “Riconoscimento automatico del testo” nelle impostazioni e usa “Strumenti › Riconosci tutte le pagine”. “File › Salva PDF ricercabile…” salva una copia che contiene il testo, così anche altre app possono cercarvi.

## Modificare i PDF {#edit}

Lanti è anche un editor PDF completo: puoi modificare testo e tabelle, aggiungere immagini, firmare, compilare moduli, oscurare, ritagliare, aggiungere e togliere pagine.

- **Articoli della libreria:** fai clic su “Modifica” nella barra degli strumenti. Le modifiche vengono salvate in una copia, nella cartella `assets/` dell’articolo se non scegli un altro posto. Il PDF originale non cambia.
- **Altri PDF:** li modifichi e li salvi direttamente.
- **Una versione più recente di un PDF:** “Pagine › Sostituisci pagine…” mette le sue pagine al posto delle vecchie e conserva ciò che vi avevi annotato.
- **Confrontare due versioni:** “Vista › Confronta › Sovrapponi con…” mette una sull’altra. In rosso ciò che è solo nella vecchia, in blu ciò che è solo nella nuova.
- **Testo che non si vede:** “Strumenti › Ispeziona › Mostra testo nascosto” elenca le parole che sono nel file ma non si vedono sulle sue pagine.
