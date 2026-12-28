# Stili di citazione

Lo stile di citazione decide l’aspetto delle citazioni e della bibliografia: APA, IEEE, Nature, GB/T 7714 o quello richiesto dalla tua rivista. Lanti ne include più di 11.000. Non c’è nulla da installare, e funzionano anche offline.

## Trovare uno stile {#find}

Dove scegli lo stile, scrivi una parte del nome, come `JAMA`, `7714` o `nature`. Gli articoli selezionati compaiono subito in quello stile, sia nel testo sia nella bibliografia, così vedi se è quello giusto.

Puoi anche filtrare l’elenco in base a come si cita (autore e anno, numeri, note a piè di pagina) e alla materia. Molte riviste usano lo stesso stile di un’altra, e l’elenco dice quale. La lingua si sceglie in basso, a meno che lo stile ne abbia una propria.

Dalla riga di comando:

```sh
lanti lib style search jama
```

Ogni riga comincia con l’id dello stile: è quello che va indicato in `--style`.

## Creare una bibliografia {#bibliography}

Fai clic destro sugli articoli selezionati, o su una raccolta, e crea una bibliografia. Puoi crearla anche per tutto il progetto. La vedi per intero prima di copiarla, stamparla o salvarla in RTF, HTML o Markdown. Word e LibreOffice aprono i file RTF. Se a un articolo manca l’anno, viene segnalato, e con un clic puoi aggiungerlo.

Per copiare in fretta, seleziona gli articoli e premi ⇧⌘C (Ctrl+Shift+C) per la bibliografia o ⌥⌘C (Alt+Shift+C) per la citazione, poi incolla nel testo che stai scrivendo. I corsivi restano. Lo stile che usi di solito si sceglie nelle impostazioni.

Quello che hai incollato non cambia da solo. Se più avanti citi un altro articolo, copia di nuovo la bibliografia.

Si può fare anche dalla riga di comando:

```sh
lanti lib cite --bibliography --style ieee -o references.rtf
lanti lib cite vaswani2017attention --style apa --locator "p. 5"
```

Il primo comando scrive in un file la bibliografia di tutto il progetto. Il secondo mostra `(Vaswani et al., 2017, p. 5)`. Il resto è in [Riga di comando](/it/docs/cli/#cite).

## Un solo stile per il progetto {#project}

Scegli uno stile mentre crei una bibliografia e spunta “Usalo sempre per questo progetto” sotto l’anteprima. Così tutti quelli che lavorano al progetto ottengono le stesse citazioni. Accanto alla casella c’è la riga che viene scritta in `lanti.toml`, nella cartella del progetto:

```toml
style = "ieee"
```

Puoi annullare, o togliere la spunta più avanti.

Uno stile che hai aggiunto tu va anche nel progetto, come file, perché gli altri non ce l’hanno. Per uno stile incluso in Lanti c’è una seconda casella, “Metti nel progetto anche il file dello stile”. Se la spunti, `lanti.toml` riporta il nome del file, come `ieee.csl`, e lo stile resta com’è ora, anche se una nuova versione di Lanti ne porta uno più recente.

Si può fare anche dalla riga di comando:

```sh
lanti lib style set ieee
lanti lib style set apa --locale it-IT
lanti lib style unset
```

`--locale` è la lingua. `--copy` mette nel progetto anche il file dello stile, e `--dry-run` mostra soltanto che cosa cambierebbe.

Puoi anche scriverlo tu in `lanti.toml`: `style` è l’id di uno stile, o un file `.csl` nella cartella del progetto, e `locale` è la lingua. `lanti lib check` ti avvisa se lo stile del progetto non si può usare o se ce l’hai solo tu.

## GB/T 7714 in cinese e in inglese {#gbt7714}

Cerca `7714` e scegli uno stile che abbia “双语” (bilingue) nel nome. Ci sono l’edizione del 2025 e quella del 2015, ognuna con numeri, autore e anno, oppure note. Le opere in cinese hanno allora “等” e quelle in inglese “et al.”:

```text
[1] Vaswani A，Shazeer N，Parmar N，et al. Attention Is All You Need[J]. Advances in Neural Information Processing Systems，2017，30：5998-6008.
[2] 张三，李四，王五，等. 深度学习综述[J]. 计算机学报，2020，43（1）：1-20.
```

Lanti riconosce la lingua dal titolo.

## Aggiungere un tuo stile {#own}

Se la rivista o l’università ti dà un file `.csl`, trascinalo sulla finestra in cui scegli lo stile, oppure aggiungilo in fondo all’elenco. Se nel file c’è qualcosa di sbagliato, Lanti ti dice che cosa e in quale riga.

Dalla riga di comando puoi indicare un file o un indirizzo web:

```sh
lanti lib style add my-journal.csl
```

Uno stile con lo stesso id sostituisce quello che avevi aggiunto prima. `lanti lib style list` mostra quelli che hai aggiunto. Gli stili nel vecchio formato, precedente al 2010, non si possono usare.

## Modificare uno stile {#change}

Un file `.csl` è testo semplice: puoi modificarlo con qualsiasi editor di testo, o chiederlo al tuo agente. Parti da uno stile simile a quello che ti serve: sono tutti su GitHub, dal [progetto CSL](https://github.com/citation-style-language/styles) e dalla [comunità cinese di Zotero](https://github.com/zotero-chinese/styles). Salvalo con un altro nome e cambia `<title>` e `<id>`, così conservi anche l’originale. La [documentazione di CSL](https://docs.citationstyles.org) spiega che cosa può contenere il file.

Dopo ogni modifica, controlla il file e guarda il risultato:

```sh
lanti lib style check my-journal.csl
lanti lib cite --bibliography --style ./my-journal.csl
```

`check` indica ogni errore con la sua riga:

```text
my-journal.csl:7: there is no variable titel; is it title?
```

Quando va bene, aggiungilo a Lanti, oppure lascialo nella cartella del progetto e scrivi il suo nome in `lanti.toml`.

## Chi fa gli stili {#authors}

Gli stili sono opera del [progetto Citation Style Language](https://citationstyles.org) e della comunità cinese di Zotero. I loro molti autori li condividono con la licenza [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). Grazie a tutti loro.

Le abbreviazioni dei nomi delle riviste vengono dall’elenco delle riviste di MEDLINE e dalla List of Title Word Abbreviations, curata dal [Centro internazionale ISSN](https://www.issn.org). Grazie anche a loro.
