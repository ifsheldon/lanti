# Riga di comando

Quasi tutto ciò che l’app fa con la tua libreria, il comando `lanti` può farlo senza aprire una finestra. Per installarlo, vedi [Lavorare con gli agenti IA](/it/docs/agents/#setup), oppure [Primi passi](/it/docs/#cli-only) se vuoi il comando senza l’app.

Ogni comando si spiega da sé, per esempio con `lanti lib add --help`. `lanti --help` li elenca tutti.

## Creare un progetto {#init}

```sh
cd my-research
lanti lib init --gitignore
```

Da qui in poi i comandi che esegui in questa cartella, o in una qualsiasi al suo interno, usano questo progetto, un po’ come con Git. Da un’altra posizione, indicalo con `--project CARTELLA`. `--global` indica la tua libreria principale.

## La tua libreria {#library}

| Comando | Che cosa fa |
|---|---|
| `lanti lib add COSA…` | Aggiunge articoli: PDF, EPUB, DOI, ID arXiv, ISBN, indirizzi, file di riferimenti |
| `lanti lib list` | Elenca gli articoli, se vuoi per raccolta, tag, autore, rivista o convegno, data, stato di lettura e altro |
| `lanti lib search PAROLE…` | Cerca in titoli, autori, curatori, anni, riviste e convegni, editori, tag e chiavi di citazione |
| `lanti lib show KEY` | Tutto su un articolo |
| `lanti lib shelf` | Lo scaffale di lettura: che cosa stai leggendo e che cosa c’è di nuovo |
| `lanti lib bib` | Il BibTeX di tutto il progetto, o dei soli articoli indicati; per un altro formato, `--to ris`, `csl-json` o `endnote-xml`; `--without abstract` omette un campo |
| `lanti lib fetch` | Scarica i PDF che non sono su questo computer e li controlla |
| `lanti lib complete KEY` | Cerca di nuovo i dati di un elemento da completare |
| `lanti lib rename VECCHIA NUOVA` | Cambia una chiave di citazione |
| `lanti lib move KEY… --collection PERCORSO` | Sposta in un’altra raccolta o in un altro progetto |
| `lanti lib copy KEY… --collection PERCORSO` | Crea una copia separata |
| `lanti lib link KEY… --collection PERCORSO` | Aggiunge un collegamento in un’altra raccolta |
| `lanti lib unlink KEY… --collection PERCORSO` | Toglie da una raccolta senza eliminare |
| `lanti lib delete KEY…` | Sposta articoli o raccolte nel cestino |
| `lanti lib tag add TAG KEY…` | Dà un tag a più articoli; `tag rename` e `tag remove` modificano un tag |
| `lanti lib relate KEY KEY…` | Mette in relazione degli articoli; `unrelate` annulla |
| `lanti lib merge KEY KEY…` | Unisce le copie di uno stesso articolo |
| `lanti lib collection rename PERCORSO NOME` | Rinomina una raccolta; i collegamenti al suo contenuto si aggiornano |
| `lanti lib relocate KEY` | Ritrova la posizione delle annotazioni dopo che il PDF è cambiato |
| `lanti lib export KEY --pdf -o FILE` | Esporta il PDF con le sue annotazioni |
| `lanti lib import zotero` | Importa da Zotero |
| `lanti lib import folder CARTELLA` | Copia tutti i PDF e gli EPUB di una cartella; le sue cartelle diventano raccolte |
| `lanti lib connector` | Riceve articoli dall’estensione del browser senza l’app |
| `lanti lib check` | Controlla se il progetto ha problemi |

Con `lib search`, scrivi più parole senza virgolette: `lanti lib search attention vaswani`.

Una chiave di citazione si può scrivere `KEY` o `@KEY`.

Qualche esempio:

```sh
lanti lib add arXiv:1706.03762v7 --collection transformers --tag nlp
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib
lanti lib list --collection transformers --year 2017- --unread
lanti lib bib -o references.bib
```

## File di riferimenti {#ref-files}

Un file `.bib`, RIS o un altro file di riferimenti preso da solo, senza un progetto.

| Comando | Che cosa fa |
|---|---|
| `lanti lib file show FILE` | Mostra che cosa contiene |
| `lanti lib file convert FILE -o OUT.ris` | Lo scrive come BibTeX, RIS, CSL JSON o EndNote XML e dice che cosa va perso |
| `lanti lib file rekey FILE.bib` | Dà alle voci chiavi di citazione come quelle di Lanti; `--dry-run` le elenca soltanto |
| `lanti lib file edit FILE.bib KEY --set year=2017` | Cambia un campo, e nient’altro nel file |
| `lanti lib file duplicates FILE` | Gli articoli che vi compaiono più di una volta |
| `lanti default-app` | Quale app apre i PDF e i file di riferimenti; con `--set bib,ris` diventa Lanti (su Windows si aprono le impostazioni, dove scegli tu) |

## Citazioni e bibliografie {#cite}

Articoli della tua libreria, scritti in uno [stile di citazione](/it/docs/styles/).

| Comando | Che cosa fa |
|---|---|
| `lanti lib cite KEY…` | La citazione, come `(Vaswani et al., 2017)` |
| `lanti lib cite KEY… --bibliography` | La bibliografia di questi articoli; senza chiavi, quella di tutto il progetto |
| `lanti lib cite --collection PERCORSO` | La bibliografia di una raccolta |
| `lanti lib style search PAROLE…` | Cerca uno stile per nome; `--kind numeric` e `--field biology` restringono la ricerca |
| `lanti lib style set STILE` | Imposta lo stile del progetto; `--locale` ne sceglie la lingua, `--copy` mette nel progetto anche il suo file |
| `lanti lib style unset` | Toglie lo stile dal progetto |
| `lanti lib style list` | Gli stili che hai aggiunto |
| `lanti lib style add FILE` | Aggiunge uno stile da un file `.csl` o da un indirizzo web |
| `lanti lib style remove ID` | Sposta nel cestino uno stile che hai aggiunto |
| `lanti lib style check FILE` | Dice che cosa c’è di sbagliato in un file `.csl`, e in quale riga |

Senza `--style` si usa lo stile del progetto, altrimenti APA. `--locale it-IT` imposta la lingua.

Per un solo articolo, `--locator "p. 5"` indica il punto, `--prefix` e `--suffix` aggiungono parole prima e dopo, e `--suppress-author` omette gli autori.

`-o` scrive un file: `.rtf`, `.html`, `.md` o `.txt`. Senza file, il formato si sceglie con `--format`. Gli articoli con i numeri di pagina non hanno l’indirizzo web, a meno che tu aggiunga `--urls`.

## Dentro un articolo {#pdf}

Dove un comando vuole un PDF, `@KEY` indica un articolo della tua libreria. Va bene anche il percorso di un file.

| Comando | Che cosa fa |
|---|---|
| `lanti text @KEY --pages 3-5` | Estrae il testo |
| `lanti search @KEY "parole"` | Cerca in un articolo |
| `lanti grep "parole" "refs/**/*.pdf"` | Cerca nel testo di molti PDF |
| `lanti outline @KEY` | L’indice |
| `lanti render @KEY --pages 1 -o page.png` | Trasforma una pagina in un’immagine |
| `lanti annotate @KEY --quote "testo"` | [Evidenzia una frase](/it/docs/agents/#annotate) |
| `lanti annotations @KEY` | Elenca le annotazioni |
| `lanti annotate edit @KEY --id ID --text "…"` | Cambia il commento di un’annotazione, o il colore con `--color` |
| `lanti annotate delete @KEY --id ID` | Elimina un’annotazione |
| `lanti annotate export @KEY -o FILE.xfdf` | Esporta le annotazioni |
| `lanti annotate import FILE --to @KEY` | Importa annotazioni |
| `lanti takeoff @KEY --csv FILE.csv` | Scrive le misure in una tabella |
| `lanti ocr @KEY` | Riconosce il testo di una scansione. Su Linux, apri prima una scansione nell’app una volta, per scaricare i modelli. Su Windows, farlo rende il riconoscimento più preciso |

Ce ne sono decine di altri per i PDF in generale: unire, dividere, ruotare, comprimere, crittografare, firmare, compilare moduli, confrontare due versioni e così via. Vedi `lanti --help`. Non cambiano mai un PDF della tua libreria e non sovrascrivono i file che Lanti conserva insieme all’articolo: usa `-o` per scrivere un altro file.

## Impostazioni e log {#paths}

`lanti paths` indica dove si trovano il file delle impostazioni, i log e l’elenco dei tuoi progetti, e a quale progetto appartiene la cartella corrente. Aggiungi un nome per avere un solo percorso, da usare in uno script:

```sh
cat "$(lanti paths settings)"
tail "$(lanti paths app-log)"
```

## Aggiornare {#update}

Il comando incluso nell’app si aggiorna con l’app. Se hai installato solo il comando, `lanti update` lo sostituisce con la versione più recente, mentre `lanti update --check` ti dice soltanto se ce n’è una.

## Negli script {#scripts}

- `--json` produce JSON. In quel caso anche gli errori, comprese le opzioni sbagliate, arrivano come JSON sullo standard error, con un codice e spesso un suggerimento.
- I comandi che modificano la libreria accettano `--dry-run`, che dice che cosa succederebbe e non cambia nulla.
- `lanti schema lib-list` descrive l’output di `lanti lib list`, e così per gli altri; `lanti commands --json` elenca tutti i comandi, le opzioni e i codici di errore.
- `lanti batch` legge molte operazioni dallo standard input e le esegue in parallelo.
- I comandi non si fermano mai per fare una domanda.

| Codice di uscita | Significato |
|---|---|
| 0 | Ha funzionato |
| 1 | È stato eseguito, e la risposta è no: l’articolo c’è già o non si può identificare, `grep` o `lib style search` non ha trovato nulla, `lib cite` non aveva nulla da citare, `lib check` o `lib style check` ha trovato errori, una conversione con `--strict` farebbe perdere dati, oppure un elemento è stato rinominato, spostato o eliminato ma non è stato possibile correggere un collegamento che vi rimandava |
| 2 | Opzioni sbagliate, oppure progetto, elemento o raccolta inesistente |
| 3 | Non è stato possibile leggere o scrivere un file, oppure un altro programma continuava a modificare il progetto |
| 4 | Un file è danneggiato o non ha senso |
| 5 | Serve una password |
| 6 | Un altro errore |
| 7 | Un problema con lo scanner |
| 8 | Errore della rete o di un servizio online |
