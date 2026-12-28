# Domande frequenti

## C’è un programma di installazione? {#download}

Sì, per macOS, Windows e Linux, nella [pagina di download](/it/download/). In [Primi passi](/it/docs/#install) trovi come installarlo.

## Si paga? {#free}

No. Lanti è open source con licenza AGPL-3.0, e tutte le funzioni sono gratuite.

## Un articolo non è stato riconosciuto. Che cosa faccio? {#not-recognised}

È segnato come “Da completare”. Il modo più rapido è trovare il DOI dell’articolo, scriverlo nel campo DOI dell’elemento e fare clic su “Riprova”. Se l’articolo è su arXiv, scrivi il suo indirizzo nel campo URL. Puoi anche compilare tu i dati.

## Che cosa significa “Non localizzata” su un’annotazione? {#unlocated}

Quando un PDF viene sostituito, Lanti cerca di nuovo il testo segnato. Se il testo non c’è più, o compare più di una volta, non tira a indovinare e segna l’annotazione come “Non localizzata”. Non è più disegnata sulla pagina, ma resta nell’elenco delle annotazioni.

## Perché dice che l’allegato non è su questo computer? {#missing}

Sono arrivati i dati e le annotazioni, ma non il PDF, di solito perché i PDF non sono in Git. Quelli presi dal web si recuperano con `lanti lib fetch`. Quelli che hai trascinato tu, copiali dall’altro computer.

## Posso spostare o rinominare le cose dal gestore di file? {#move}

Puoi spostare la cartella di un articolo in un’altra raccolta, ma i collegamenti a quell’articolo si interrompono. Non cambiare una chiave di citazione rinominando la cartella. La cosa più sicura è fare entrambe le operazioni nell’app, oppure con `lanti lib move` e `lanti lib rename`.

## Posso cercare nel testo degli articoli? {#full-text}

Il campo di ricerca della libreria guarda solo i dati. Con un articolo aperto, puoi cercare al suo interno. Per cercare in molti articoli, esegui `lanti grep "parole" "refs/**/*.pdf"` nella cartella del progetto.

## Posso citare in Word? {#word}

Sì, incollando. Seleziona gli articoli, copia la citazione o la bibliografia nello stile che ti serve e incollala. Non c’è un plugin per Word, LibreOffice o Google Docs, quindi quello che hai incollato non cambia da solo. In [Stili di citazione](/it/docs/styles/#bibliography) vedi come si fa. Per LaTeX, Typst e Markdown vai a [Citare](/it/docs/cite/#write).

## C’è un’app per il telefono? {#mobile}

No. Però la libreria è una cartella normale, quindi puoi aprire i PDF nel tuo servizio cloud con un’altra app sul telefono. Lì non vedrai le tue annotazioni, a meno che tu non [esporti un PDF che le contiene](/it/docs/read/#exchange).

## Posso usarlo insieme a Zotero? {#with-zotero}

Sì. Importare da Zotero non cambia nulla in Zotero, e le due app e le loro estensioni per il browser non si danno fastidio. Però non si sincronizzano tra loro.

## E se voglio smettere di usarlo? {#leave}

Non c’è nulla da tirare fuori: gli articoli e i loro dati sono già PDF e BibTeX in una cartella tua. Per passare a un altro gestore di riferimenti, esporta un unico `.bib`.

## Dove segnalo un problema? {#report}

[Su GitHub](https://github.com/ifsheldon/lanti/issues). Spesso il log mostra che cosa è andato storto: in “Impostazioni › Risoluzione dei problemi” trovi dov’è il file. Dagli un’occhiata prima di condividerlo, perché può contenere nomi di file. Conserva gli ultimi 3 giorni, e lì puoi cambiare la durata.
