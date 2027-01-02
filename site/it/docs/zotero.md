# Passare da Zotero a Lanti

Lanti può copiare tutta la tua libreria di Zotero: elementi, raccolte, tag, note, file e le annotazioni sui PDF. In Zotero non cambia nulla, e puoi continuare a usarli entrambi.

## Importare {#import}

1. La prima volta che apri Lanti, te lo propone lui se hai Zotero. Più tardi, scegli “Importa da Zotero…” nel menu File, oppure fai clic sulla stessa voce in una libreria vuota.
2. Lanti trova da solo la tua libreria di Zotero. Se non la trova, scegli la cartella che contiene `zotero.sqlite`.
3. Scegli che cosa importare. Oltre a “La mia biblioteca” puoi selezionare le librerie di gruppo: ognuna va in una raccolta con il suo nome.
4. Fai clic su “Importa”.

Zotero può restare aperto. Funziona con le librerie da Zotero 5 in poi. Se interrompi a metà, importa di nuovo e Lanti aggiunge il resto.

Funziona anche dalla riga di comando. Fai prima una simulazione per vedere che cosa verrebbe importato:

```sh
lanti lib import zotero --dry-run
lanti lib import zotero
```

## Che cosa diventa che cosa {#mapping}

| In Zotero | In Lanti |
|---|---|
| Raccolte | Raccolte, cioè cartelle. Anche quelle vuote |
| Un elemento in più raccolte | Va in una di esse, con un [collegamento](/it/docs/library/#links) in ognuna delle altre |
| Elementi | BibTeX in `ref.bib` |
| Chiavi di citazione | Quelle di Zotero o di Better BibTeX vengono mantenute quando è possibile. Le altre vengono create da capo, e il risultato le elenca |
| Tag aggiunti da te | Tag |
| Tag automatici | Il campo `keywords` nel BibTeX |
| Elementi correlati | [Articoli correlati](/it/docs/library/#related) |
| Il PDF o l’EPUB dell’articolo | `KEY.pdf`, `KEY.epub` |
| Altri PDF, EPUB, documenti | Gli allegati dell’elemento |
| Video, registrazioni, immagini, istantanee web | La cartella `assets/` dell’elemento |
| File collegati | Copiati nella libreria |
| Note | File Markdown in `assets/` |
| Evidenziazioni, sottolineature, note, disegni e aree sui PDF e sugli EPUB | Annotazioni di Lanti, nello stesso punto e dello stesso colore |
| La pagina a cui eri | Riprendi da lì |

## Che cosa non viene importato {#left-out}

- Gli elementi nel cestino di Zotero e i feed.
- Gli stili di citazione che hai aggiunto tu a Zotero. Lanti ne comprende [più di 11.000](/it/docs/styles/). Per aggiungerne un altro, trascina il suo file `.csl` sulla finestra in cui scegli lo stile.
- I file che non si trovano. L’elemento viene importato lo stesso, e il risultato dice che cosa manca. Puoi [aggiungerli più tardi](#again).
- Gli articoli che la tua libreria ha già, in base al DOI o all’ID arXiv, e per i libri all’ISBN. Dalla riga di comando, `--force` li importa comunque.

## Se aggiungi altri articoli in Zotero {#again}

Importa di nuovo. Ciò che era già arrivato resta come l’hai in Lanti. Le modifiche che fai in Zotero a elementi già importati non vengono riprese. Un elemento che hai eliminato in Lanti invece ritorna, se in Zotero c’è ancora: eliminalo anche lì.

I file che l’ultima volta non si trovavano vengono aggiunti, se ora ci sono. Le loro annotazioni e note sono già in Lanti. Se nel risultato vedi un file mancante, rimettilo al suo posto in Zotero e importa di nuovo.
