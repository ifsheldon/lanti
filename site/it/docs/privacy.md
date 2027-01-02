# Privacy e rete

Articoli, annotazioni e note restano sul tuo computer. Non serve un account, e Lanti non raccoglie dati di utilizzo.

## Quando Lanti va online {#network}

| Quando | Che cosa viene inviato | A chi |
|---|---|---|
| Aggiungi un PDF che Lanti non riesce a identificare da solo: trascinato, dal suo indirizzo o salvato dal browser | Il nome del file, i dati incorporati, e il testo e l’impaginazione delle prime 5 pagine | Il servizio di riconoscimento di Zotero |
| Aggiungi un articolo tramite DOI, ID arXiv o ISBN, oppure un PDF o un EPUB è stato identificato | Quell’identificativo | doi.org, arXiv o cataloghi di biblioteche |
| Aggiungi un articolo da arXiv o da un indirizzo | La richiesta del PDF | Il sito che lo ospita |
| Aggiungi uno stile di citazione da un indirizzo | La richiesta dello stile | Il sito che lo ospita |
| Una volta al giorno, per vedere se c’è una nuova versione | La versione che hai | GitHub |
| Riconosci per la prima volta il testo di una scansione (Windows e Linux) | La richiesta del modello di riconoscimento, nulla del tuo file | Il server di Darkline |
| Firmi un PDF con un fornitore nel cloud o con una marca temporale | Un hash da firmare e, per il cloud, i dati di accesso; nulla del contenuto del PDF | Il fornitore che hai scelto |
| Attivi “Verifica Elenco attendibile UE” nelle Impostazioni o aggiorni l’elenco | La richiesta degli elenchi | La Commissione europea e gli Stati membri dell’UE |

I PDF di arXiv hanno il loro numero stampato sulla prima pagina. Quel numero basta, quindi del loro contenuto non viene inviato nulla. Il riconoscimento del testo nelle scansioni avviene interamente sul tuo computer.

## Disattivarlo {#switches}

In “Impostazioni › Generali”, alla voce “Rete”, ci sono quattro opzioni:

- **Riconosci automaticamente i PDF trascinati.** Vale anche per i PDF presi da un indirizzo o dal browser. Se è disattivata, gli articoli che non si possono identificare sul tuo computer vengono segnati come “Da completare”, e i dati li compili tu.
- **Cerca i dati bibliografici.** Se è disattivata, un articolo aggiunto con il suo identificativo ha solo quello.
- **Scarica i PDF degli articoli.** Se è disattivata, i PDF li trascini tu. Se incolli l’indirizzo di un PDF, viene scaricato comunque.
- **Controlla automaticamente gli aggiornamenti.** Se è disattivata, il controllo avviene solo quando scegli “Controlla aggiornamenti”.

Una nuova versione viene scaricata da sola e installata quando esci. Se vuoi che ti venga chiesto prima, disattiva “Scarica automaticamente gli aggiornamenti” in “Aggiornamenti”.

Una versione compilata da te non cerca aggiornamenti e non ha l’ultima delle quattro opzioni.

## La riga di comando {#cli}

Queste opzioni non valgono per i comandi `lanti` eseguiti da te o da un agente. Quelli che vanno online sono soprattutto `lib add`, `lib complete`, `lib fetch` e `update`.

## L’estensione del browser {#extension}

L’estensione non ci invia nulla. Non ha account, statistiche né pubblicità, e non salva nulla sui server di Zotero. In Chrome ed Edge chiede il permesso prima di leggere qualsiasi cosa.

- **Nelle pagine che apri** controlla, dentro il browser, se c’è un articolo da salvare, così il suo pulsante può segnalarlo. Quello che trova resta nel browser.
- **Quando fai clic sul suo pulsante**, legge quella pagina: i dati dell’articolo, l’indirizzo e il titolo della pagina, e il PDF o l’EPUB. Li passa a Lanti sullo stesso computer, e a nessun altro.
- **Per cercare i dati di un articolo** visita il sito stesso, doi.org, arXiv o cataloghi di biblioteche.
- **I cookie** servono solo a leggere i dati dell’articolo e a prendere il PDF o l’EPUB dal sito in cui hai effettuato l’accesso, come farebbe il browser. Non vengono conservati né passati a Lanti.
- **Se leggi attraverso il proxy della tua biblioteca**, ricorda l’indirizzo del proxy e i siti che apri da lì. Questi dati restano nel browser; puoi modificarli o disattivare la funzione nelle impostazioni dell’estensione.

Non vendiamo questi dati, non li cediamo e non li usiamo per altro che per salvare gli articoli che scegli. L’uso dei dati da parte dell’estensione rispetta le norme relative ai dati utente del Chrome Web Store, compresi i requisiti di uso limitato (Limited Use).

Solo i programmi sul tuo computer possono raggiungere la porta su cui Lanti è in ascolto. Le pagine web non possono usarla.

## Agenti {#agents}

Lanti non usa modelli di IA. Se fai leggere un articolo a un agente, dipende da quell’agente se il contenuto arriva al suo fornitore.

## Questo sito {#site}

Non ha strumenti di analisi e non carica font o script da altri siti. La versione di prova online scarica un articolo di esempio da arXiv.
