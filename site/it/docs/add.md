# Aggiungere articoli

Trascinali, incollali o fai un clic nel browser. Ai dati pensa Lanti.

## Trascinare i PDF {#pdf}

Trascina uno o più PDF sulla finestra. Prima che li rilasci, vedi dove andranno a finire:

- Sull’elenco degli articoli: nella raccolta corrente.
- Su una raccolta a sinistra: in quella raccolta.
- Su un altro progetto a sinistra: in quel progetto.
- Su un elemento senza PDF: come suo allegato.
- Su “Apri soltanto” a destra: vengono solo aperti, non aggiunti alla libreria.

![Un PDF viene trascinato: la finestra mostra dove sarà aggiunto](/pics/en-drag-light.webp)

Lanti copia il PDF e lascia l’originale dov’è.

Poi capisce di quale articolo si tratta e ne cerca i dati. I PDF di arXiv hanno il loro numero stampato sulla prima pagina, quindi basta quello. Gli altri passano dal servizio di riconoscimento di Zotero, che riceve il contenuto delle prime 5 pagine. Puoi [disattivarlo](/it/docs/privacy/). Se trascini molti PDF insieme, vengono elaborati uno dopo l’altro. Se esci prima che siano finiti, Lanti ti chiede che cosa fare e può chiudersi da solo una volta terminato.

## Aggiungere un libro {#books}

Trascina un EPUB allo stesso modo. Lanti legge quello che il libro dice di sé e, se c’è un ISBN o un DOI, cerca il resto. Del testo del libro non viene inviato nulla.

Un elemento può avere sia un PDF sia un EPUB. Con un doppio clic si apre il PDF.

I libri con protezione anticopia (DRM) si possono aggiungere, ma Lanti non può aprirli.

## Aggiungere una cartella intera {#folder}

Scegli “File › Importa una cartella di PDF o EPUB…” oppure trascina la cartella sulla finestra. Lanti ti dice prima quanti file ha trovato. Quando confermi, li copia nel progetto corrente, e le cartelle al suo interno diventano raccolte.

La cartella originale resta com’è e non diventa un progetto. Per usare una cartella lì dove si trova, [aggiungila come progetto](/it/docs/library/#projects). Se più avanti importi di nuovo la stessa cartella, viene aggiunto solo ciò che è nuovo.

## Incollare un identificativo o un indirizzo {#identifiers}

Incollalo nella libreria, oppure fai clic su “Aggiungi…” e scrivilo lì. Lanti riconosce:

- i DOI, come `10.1109/CVPR.2016.90`
- gli ID arXiv, come `1706.03762`, o una versione precisa: `1706.03762v7`
- gli ISBN
- gli indirizzi di DOI e di articoli su arXiv
- l’indirizzo di un PDF o di un EPUB

Con un ID arXiv arriva anche il PDF. Con un DOI arrivano solo i dati: il PDF lo trascini tu sull’elemento.

## Importare file di riferimenti {#files}

Trascina un file esportato da un altro programma o da una banca dati, oppure incollane il contenuto. Lanti guarda che cosa c’è dentro, quindi un’estensione sbagliata non è un problema.

- **Formati comuni:** BibTeX, RIS, CSL JSON, EndNote, PubMed (nbib), RefWorks, Web of Science
- **Cataloghi di biblioteche:** MARC, MARCXML, MAB2, MODS, METS
- **Altri:** Zotero RDF, OVID, Citavi, Primo, DSpace, Crossref, JSON di DataCite e OpenAlex, segnalibri esportati da un browser

Le chiavi di citazione presenti nel BibTeX vengono mantenute quando è possibile. I file devono essere in UTF-8 o UTF-16. Aggiungere da un file di riferimenti non richiede la rete e non scarica PDF. Se un file ha campi che la libreria non sa dove mettere, Lanti ti dice quali ha tralasciato.

## Aprire senza aggiungere {#open-file}

Un file `.bib`, RIS o simile si può anche aprire da solo, senza aggiungerlo alla libreria: rilascialo su “Apri soltanto” a destra, oppure usa “File › Apri…”. A quel punto puoi:

- Modificare campi e chiavi di citazione, e salvare con ⌘S (Ctrl+S). In un `.bib` viene riscritto solo ciò che hai cambiato, quindi commenti e formattazione restano. Gli altri formati vengono salvati in un nuovo `.bib`.
- Convertirlo in BibTeX, RIS, CSL JSON o EndNote XML. Se qualcosa non ci sta, vedi un elenco prima del salvataggio.
- Trovare i duplicati e dare alle voci chiavi di citazione che seguono un’unica regola.
- Aggiungere alla libreria alcune voci o tutte.

Per aprire questi file con un doppio clic, seleziona i tipi che vuoi in “Impostazioni › Generali”. Un’app compilata da te non ha questa opzione.

## Partire da un elemento vuoto {#blank}

Scegli un tipo in “File › Nuovo elemento”, per esempio articolo di rivista, libro o tesi di dottorato, e compila i dati a destra. Con Tab passi al campo successivo. Appena c’è un titolo o un autore, Lanti propone una vera chiave di citazione.

## Elementi da completare {#incomplete}

Se un PDF non viene riconosciuto, o se sei offline quando lo aggiungi, viene aggiunto lo stesso e segnato come “Da completare”. Selezionalo, poi:

- fai clic su “Riprova” per cercarlo di nuovo,
- trova il suo DOI, scrivilo nel campo DOI e fai clic su “Riprova”, oppure
- compila tu i dati.

Per un DOI, un ID arXiv o un ISBN serve la rete. Se sei offline non viene aggiunto nulla, e puoi fare clic su “Riprova” più tardi.

Puoi anche trascinare o incollare qualcosa che non è un riferimento, come un’immagine o un documento Word. Lanti prima chiede, poi ne fa un elemento da completare.

In seguito la chiave di citazione non cambia da sola: Lanti ti chiede se vuoi quella nuova.

## Articoli che hai già {#duplicates}

- **Lo stesso articolo.** Se il file, il DOI o l’ID arXiv è lo stesso, o l’ISBN nel caso di un libro, non viene aggiunto di nuovo e Lanti ti porta a quello che hai. Se ne vuoi davvero due, fai clic su “Aggiungi comunque”.
- **Forse lo stesso articolo.** Se titolo, primo autore e anno coincidono, viene aggiunto, e Lanti ti dice a quale somiglia.
- **Un’altra versione di un articolo di arXiv.** Lanti ti chiede se sostituire il PDF o tenerli entrambi. Se lo sostituisci, le tue annotazioni si spostano dove si trova ora il loro testo. Quelle il cui testo non si trova più vengono segnate come “Non localizzata”.
