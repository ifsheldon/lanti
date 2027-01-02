# Organizzare la libreria

La libreria ha tre parti: raccolte e tag a sinistra, l’elenco degli articoli al centro e i dettagli dell’articolo selezionato a destra.

## Raccolte {#collections}

Le raccolte sono cartelle e possono stare una dentro l’altra.

- **Crearne una:** fai clic su + accanto a “Raccolte”, a sinistra. Per crearne una dentro un’altra, fai clic destro su quest’ultima e scegli “Nuova raccolta”.
- **Metterci articoli:** trascinali dall’elenco sulla raccolta, oppure tagliali e incollali.
- **Togliere articoli:** fai clic destro su un articolo e scegli “Rimuovi da ‘…’”. L’articolo resta nella libreria, ma non più in questa raccolta.

Un nome non può contenere `/ \ : * ? " < > |`, così la cartella funziona su tutti i sistemi.

## Un articolo in più raccolte {#links}

Usa un collegamento. Fai clic destro sull’articolo, scegli “Aggiungi collegamento a”, poi una raccolta. Oppure tieni premuto Alt (Opzione sul Mac) mentre rilasci l’articolo su una raccolta.

Un collegamento è lo stesso articolo. Da qualunque raccolta tu lo apra, evidenziazioni e modifiche si ritrovano in tutte.

**Una copia è un’altra cosa.** È un elemento distinto, con una sua chiave di citazione, e da quel momento i due vanno ognuno per conto proprio.

Se premi Canc (Delete) su un collegamento in una raccolta, elimini solo il collegamento. L’articolo resta.

## Tag {#tags}

Aggiungi e rimuovi i tag nei dettagli a destra. Fai clic su un tag a sinistra per vedere solo gli articoli che lo hanno.

Per dare un tag a più articoli insieme, selezionali e scegli “Tag…”. Fai clic destro su un tag a sinistra per rinominarlo o eliminarlo in tutto il progetto. Se gli dai il nome di un altro tag, i due diventano uno.

## Cercare {#search}

Premi ⌘F (Ctrl+F su Windows e Linux) e scrivi: l’elenco si restringe man mano. La ricerca guarda titoli, autori, curatori, anni, riviste e convegni, editori, tag e chiavi di citazione. Se scrivi più parole, devono esserci tutte. Maiuscole e accenti non contano.

Gli articoli in cinese si trovano anche con il pinyin. Per 《深度学习综述》 funzionano tutte queste ricerche:

- sillabe intere: `shendu xuexi`, `shenduxuexi`
- iniziali: `sdxx`

La ricerca riguarda i dati degli articoli, non il loro testo. Per cercare nel testo di molti PDF, usa [`lanti grep`](/it/docs/cli/#pdf) dalla riga di comando.

## Filtri {#filters}

Premi il pulsante accanto al campo di ricerca e scegli per che cosa filtrare: tag, autori, rivista o convegno, tipo di elemento, stato di lettura, presenza di un PDF o di annotazioni, lingua, editore o un intervallo di date. Puoi anche fare clic destro sull’intestazione di una colonna.

- Spunta tutti i valori che vuoi. Il numero accanto dice quanti articoli vedresti. Se l’elenco è lungo, scrivi per trovare un valore.
- Gli articoli a cui manca qualcosa sono sotto “(vuoto)”: così trovi quelli senza autori o senza rivista.
- Per i tag, scegli se ne basta uno o se servono tutti.
- Per le date, scrivi un anno, un mese o un giorno a ciascun estremo, per esempio dal 2020 al 2023.

I filtri restano visibili sopra l’elenco. Fai clic su uno per cambiarlo, o sulla sua × per rimuoverlo.

## Che cosa c’è in un articolo {#contents}

L’icona prima del titolo indica di che cosa si tratta: un articolo di rivista, un preprint, un libro, una pagina web e così via. Ferma il puntatore sull’icona per leggere il tipo. Una graffetta alla fine della riga significa che c’è un PDF o un EPUB. Se è sbiadita, il file non è su questo computer.

Fai clic sulla freccia prima di un articolo per vedere sotto i suoi PDF, le note e gli altri file, e sulla freccia prima di un PDF per vedere le tue annotazioni. Selezionane uno per vederne i dettagli a destra, o fai doppio clic per aprirlo.

## Colonne {#columns}

Fai clic destro sull’intestazione di una colonna per:

- scegliere quali colonne mostrare; le meno comuni sono in “Altre colonne”
- adattare la larghezza al contenuto
- filtrare per il suo contenuto

Fai clic su un’intestazione per ordinare, trascinala per spostare la colonna.

## Dettagli {#details}

Fai clic su un campo qualsiasi per modificarlo, anche sull’abstract. Scrivi testo normale: al BibTeX pensa Lanti. Viene salvato appena hai finito. Fai clic destro sul nome di un campo per scegliere quali mostrare. Anche il riferimento in alto si può nascondere.

Sotto i campi ci sono i file, le note e le annotazioni. Fai clic su un’annotazione per andare alla sua pagina.

Se selezioni più articoli (con Shift e clic, o ⌘/Ctrl e clic), puoi copiarne insieme il BibTeX, le chiavi di citazione o la bibliografia, esportarli, assegnare loro dei tag oppure segnarli come letti.

## Articoli correlati {#related}

Seleziona due o più articoli e scegli “Correla elementi”, nel menu del clic destro o nei dettagli. Ognuno elenca poi gli altri sotto “Correlati”. Fai clic su uno per aprirne la voce, o sulla sua × per togliere il legame.

## Lo stesso articolo due volte {#merge}

Seleziona le copie, al massimo cinque, fai clic destro e scegli “Unisci 2 elementi…”. Compaiono una accanto all’altra, con l’articolo unito a destra. Fai clic su un valore per usarlo, o scrivi il tuo.

Tutti i PDF, le note, le annotazioni e i tag vengono conservati, e gli originali vanno nel cestino. Hai qualche secondo per annullare. Le chiavi di citazione che non hai scelto restano nel campo `ids`, dove biblatex continua a trovarle.

## Più progetti {#projects}

Un progetto è una cartella con i suoi articoli e le sue raccolte. Puoi tenerne uno per le letture generali e mettere ciò che ti serve per un articolo nella cartella di quell’articolo.

- **Aggiungerne uno:** scegli “Aggiungi un progetto…” nel menu dei progetti in alto a sinistra, poi una cartella qualsiasi. Se è già un progetto, Lanti lo usa. Altrimenti vi crea una cartella `refs` e un file di progetto, senza toccare gli altri tuoi file. I PDF già presenti nella cartella non vengono aggiunti così: [importali](/it/docs/add/#folder).
- **Passare da uno all’altro:** nello stesso menu.
- **Spostare o copiare articoli:** tagliali o copiali, passa all’altro progetto e incolla. Dati, PDF e annotazioni li seguono. Un articolo che l’altro progetto ha già non viene aggiunto di nuovo.

Un collegamento può portare anche a un articolo di un altro progetto. Se poi condividi solo questo progetto, quell’articolo non c’è, e Lanti te lo ricorda.

## Eliminare {#delete}

Premi Canc (Delete) e l’articolo sparisce dall’elenco. Hai 6 secondi per annullare. Poi tutta la sua cartella va nel cestino del sistema, da dove puoi ancora recuperarla. Se esci o cambi progetto, ci va subito.

Se elimini una raccolta, elimini anche gli articoli che contiene, tranne quelli che hanno un collegamento in un’altra raccolta.
