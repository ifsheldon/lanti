# Lavorare con gli agenti IA

Lanti include il comando `lanti`, con cui agenti come Codex e Claude Code trovano gli articoli, li leggono ed evidenziano passaggi. Quello che aggiungono compare subito sull’articolo che hai aperto, con il loro nome.

Lanti non ha un’IA propria e non invia mai i tuoi articoli a un modello. Dipende dall’agente che usi se ciò che legge viene inviato al suo fornitore.

## Preparazione {#setup}

In “Impostazioni › Generali”, “Riga di comando e agenti IA” installa due cose:

- **Il comando `lanti`.** Su macOS lo installi e lo rimuovi da qui. Su Linux e Windows viene installato insieme all’app.
- **La skill per gli agenti.** Istruzioni che spiegano a un agente come usare Lanti. Vanno in `~/.claude/skills` (Claude Code) e `~/.agents/skills` (Codex e altri) e si aggiornano con l’app.

Lanti te li propone anche la prima volta che lo apri. Per installare la skill dalla riga di comando:

```sh
lanti skill install
```

Se il tuo agente non supporta le skill, fagli eseguire `lanti --help`.

## Provare {#try}

Apri il tuo agente nella cartella del progetto e chiedi con parole tue:

- “Aggiungi 1706.03762 di arXiv alla raccolta transformers.”
- “Quali articoli sul reinforcement learning dal 2020 in poi ho?”
- “Leggi @vaswani2017attention, evidenzia dove parla del costo dell’addestramento e aggiungi un commento.”
- “Controlla tutte le citazioni in bozza.tex. L’articolo dice davvero così?”
- “Dividi per argomento, in raccolte, gli articoli che non ho ancora letto.”
- “Prepara una bibliografia in APA degli articoli citati in bozza.md.”

## Evidenziare una frase {#annotate}

```sh
lanti annotate @vaswani2017attention --page 2 \
  --quote "the Transformer, a model architecture" \
  --comment "tesi centrale" --by Claude
```

- Dopo `@` va la chiave di citazione.
- `--quote` è un testo dell’articolo. Lanti trova dov’è. Se non c’è, o se compare più di una volta, ricevi un errore e non viene scritto nulla.
- `--page` è facoltativo. Senza, la ricerca riguarda tutto l’articolo.
- `--by` è il nome dell’agente, così distingui le sue annotazioni dalle tue.
- `--kind` può essere anche `underline`, `squiggly`, `strikeout` o `note` (che richiede `--comment`), e `--color` cambia il colore.

Per elencare tutte le annotazioni di un articolo:

```sh
lanti annotations @vaswani2017attention
```

Ognuna ha un ID in quell’elenco. Usalo per modificarla o eliminarla:

```sh
lanti annotate edit @vaswani2017attention --id ID --text "sostiene la sezione 3"
lanti annotate delete @vaswani2017attention --id ID
```

## Fare una bibliografia {#cite}

```sh
lanti lib cite --bibliography --style apa --format markdown \
  vaswani2017attention he2016deep
lanti lib style search nature
```

Il primo comando scrive la bibliografia degli articoli che indichi, o di tutto il progetto se non ne indichi nessuno. Senza `--style` usa lo stile del progetto o, se non c’è, APA. Il secondo trova uno [stile](/it/docs/styles/) dal suo nome.

## Leggere e scrivere i file {#files}

`lanti lib tag` dà tag agli articoli, li toglie e li rinomina, e `lanti lib file edit` modifica i dati di un `ref.bib`. Non c’è un comando per scrivere note: gli agenti modificano direttamente i file nella [cartella del progetto](/it/docs/files/), poi eseguono `lanti lib check` per verificare che sia tutto a posto.

## Che cosa gli agenti non possono rovinare {#safety}

- I comandi `lanti` non cambiano mai il PDF di un articolo. Le modifiche vanno in una copia, e un file di output non può sostituire quelli che Lanti conserva insieme all’articolo.
- I comandi che modificano la libreria accettano `--dry-run`, che dice soltanto che cosa succederebbe.
- Se il progetto è in Git, vedi tutto ciò che un agente ha cambiato e puoi tornare indietro.
