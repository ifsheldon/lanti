# La cartella del progetto

Un progetto è una cartella normale, e i suoi file sono la libreria stessa. Non c’è un database nascosto altrove. Modificali in un editor, elaborali con uno script o falli cambiare a un agente: Lanti mostra subito il risultato.

## Com’è fatta {#layout}

```
my-research/
  lanti.toml                      identifica il progetto, contiene le sue impostazioni
  refs/                           gli articoli sono qui dentro
    transformers/                 una raccolta
      vaswani2017attention/       un articolo, chiamato come la sua chiave di citazione
        vaswani2017attention.pdf
        ref.bib                   i suoi dati
        metadata.toml             tag e data di aggiunta
        lock.toml                 da dove viene il PDF, e il suo checksum
        annotation.jsonc          annotazioni
        assets/                   note, slide, video
    course/week1/                 un’altra raccolta
      vaswani2017attention/
        link.toml                 un collegamento all’articolo qui sopra
```

Nella cartella del progetto possono stare anche il tuo manoscritto e il tuo codice. Lanti si occupa solo di `refs/`.

## File per file {#each}

| File | Che cosa contiene | Posso modificarlo? |
|---|---|---|
| `lanti.toml` | Il nome del progetto, lo stile di citazione e altre impostazioni | Sì |
| `KEY.pdf`, `KEY.epub` | L’articolo | Meglio di no: le annotazioni non sarebbero più al posto giusto |
| `ref.bib` | Una voce BibTeX | Sì |
| `metadata.toml` | I tag e la data di aggiunta | Sì |
| `annotation.jsonc` | Le annotazioni | Sì |
| `KEY.pdf.ocr.json` | Il testo riconosciuto in una scansione | Lo scrive Lanti |
| `assets/` | Qualsiasi altra cosa sull’articolo | Sì, mettici quello che vuoi |
| `lock.toml` | L’indirizzo da cui è stato scaricato ogni PDF e il suo checksum | Lo scrive Lanti |
| `link.toml` | Rimanda a un elemento in un’altra raccolta | Lo scrive Lanti |

Dopo le modifiche, controlla che tutto sia ancora leggibile:

```sh
lanti lib check
```

Cambia una chiave di citazione dall’app o con `lanti lib rename`, non rinominando la cartella: la chiave è scritta in diversi file.

## Le impostazioni del progetto {#project}

```toml
name = "Thesis"
refs = ["refs"]
style = "apa"
locale = "en-GB"
related = [
  ["he2016deep", "vaswani2017attention"],
]
```

È il file `lanti.toml`. Ogni riga è facoltativa, e basta anche un file vuoto.

- `name` è il nome del progetto nell’app. Se manca, vale quello della cartella.
- `refs` sono le cartelle in cui si trovano gli articoli.
- `style` è lo [stile di citazione](/it/docs/styles/#project), così chiunque abbia il progetto ottiene le stesse citazioni. Per uno stile che Lanti non comprende, metti il suo file `.csl` accanto a `lanti.toml` e scrivi qui il nome del file.
- `locale` è la lingua delle citazioni, per gli stili che non ne fissano una.
- `related` contiene gli [articoli correlati](/it/docs/library/#related), un gruppo per riga.

I commenti che ci scrivi vengono conservati.

## Dati bibliografici {#bib}

```bibtex
@misc{vaswani2017attention,
  author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki},
  title = {Attention {Is} {All} {You} {Need}},
  year = {2017},
  doi = {10.48550/arXiv.1706.03762},
}
```

Ogni file contiene una sola voce, e la sua chiave è il nome della cartella. Lettere accentate e caratteri cinesi si scrivono così come sono. Quando BibTeX non ha un tipo adatto, per esempio per un film o una conferenza, la voce è un `@misc`, ed `entrysubtype` dice che cos’è.

## Tag {#metadata}

```toml
tags = ["nlp", "da leggere con attenzione"]
track = ["notes.md"]
added = 2026-12-22T13:32:53Z
```

`track` è facoltativo. Anche i file di `assets/` elencati lì hanno un checksum in `lock.toml`.

## Annotazioni {#annotations}

Ogni annotazione sta su una riga a sé, così Git mostra quale è stata aggiunta o modificata.

```json
{
  "version": 1,
  "annotations": [
    {"id": "2tpc", "file": "vaswani2017attention.pdf", "page": 2, "kind": "highlight", "color": "#ffb702", "quads": [[209.84, 481.27, 363.91, 481.27, 209.84, 492.23, 363.91, 492.23]], "quote": "the Transformer, a model architecture", "comment": "tesi centrale", "by": "Claude", "created": "2026-12-22T13:32:54Z"}
  ]
}
```

- `quote` è il testo segnato, `comment` il commento e `by` chi l’ha aggiunta.
- Le posizioni, come `quads`, sono nelle coordinate del PDF stesso. Per aggiungere un’annotazione è più comodo [`lanti annotate`](/it/docs/agents/#annotate), che calcola la posizione per te.
- In un libro, `chapter` e `at` prendono il posto di `page` e `quads`: in quale capitolo si trova l’annotazione e su quali caratteri.
- Puoi scrivere commenti con `//`. Quelli che stanno su una riga a sé vengono conservati.

Per vedere il formato completo di uno di questi file, esegui per esempio:

```sh
lanti schema annotation.jsonc
```

## Che cosa non è nel progetto {#outside}

La pagina a cui sei, che cosa hai letto, la disposizione di finestre ed elenchi e le tue impostazioni restano solo su questo computer, fuori dal progetto. Se vanno perse, articoli e annotazioni ci sono ancora.

| Sistema | Impostazioni | Il resto | Log |
|---|---|---|---|
| macOS | `~/Library/Application Support/reifying.lanti` | la stessa cartella | `~/Library/Logs/reifying.lanti` |
| Windows | `%APPDATA%\reifying.lanti` | `%LOCALAPPDATA%\reifying.lanti` | `Logs` nella cartella precedente |
| Linux | `~/.config/reifying.lanti` | `~/.local/state/reifying.lanti` | `logs` nella cartella precedente |

Per sapere dove si trovano sul tuo computer, esegui:

```sh
lanti paths
```

- **Le impostazioni** sono in `settings.toml`. Il file le elenca tutte, ognuna con il valore predefinito e un commento, comprese alcune che non compaiono nella finestra delle impostazioni. Modificalo, e il cambiamento si vede quando torni alla finestra di Lanti.
- **Il log** conserva gli ultimi 3 giorni. Puoi cambiare la durata in “Impostazioni › Risoluzione dei problemi”.
