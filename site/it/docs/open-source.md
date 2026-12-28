# Costruito sull’open source

Lanti è possibile grazie a molti progetti open source, i cui autori condividono il proprio lavoro perché chiunque possa usarlo e portarlo avanti. Questa pagina elenca i progetti a cui dobbiamo di più e dice che cosa fa ciascuno in Lanti. A chiunque vi abbia scritto, provato, tradotto o riparato qualcosa: grazie.

## Darkline {#darkline}

[Darkline](https://github.com/anomalyco/darkline) è il lettore di PDF su cui è costruito Lanti. Mostrare le pagine, evidenziare, compilare moduli, firmare e riconoscere il testo nelle scansioni sono in gran parte opera sua. Noi ci abbiamo costruito intorno la biblioteca e continuiamo ad accogliere i suoi miglioramenti. Grazie ad Anomaly e a chiunque abbia contribuito a Darkline, per un lettore così buono e per averlo regalato a tutti.

## Zotero {#zotero}

[Zotero](https://www.zotero.org) dimostra da molti anni che un programma per gestire i riferimenti può essere libero, aperto e fatto per chi fa ricerca. Senza Zotero, Lanti non esisterebbe:

- Il codice che cerca i dati bibliografici, e che legge e scrive i file di riferimenti, deriva da quello di Zotero.
- Il Lanti Connector, la nostra estensione per il browser, è uno [Zotero Connector](https://github.com/zotero/zotero-connectors) modificato.
- L’estensione conosce centinaia di siti grazie ai [translator di Zotero](https://github.com/zotero/translators), che i loro molti autori hanno scritto e poi riparato ogni volta che quei siti cambiavano.
- Quando Lanti non riesce a identificare un PDF da solo, chiede al servizio di riconoscimento di Zotero.

Grazie al team di Zotero e a ogni autore di un translator. Lanti è un progetto a sé: non è realizzato né approvato dal team di Zotero.

## Rune {#rune}

[Rune](https://github.com/anomalyco/rune) disegna tutto ciò che vedi nell’app: finestre, elenchi, testo, pulsanti e animazioni. Grazie a Rune, un solo codice produce l’app per macOS, Windows e Linux. Anche Rune è di Anomaly, quindi li ringraziamo due volte.

## Altri progetti dentro Lanti {#more}

| Progetto | Che cosa fa in Lanti |
|---|---|
| [Hayro](https://github.com/LaurenzV/hayro) | Legge i file PDF e capisce che cosa c’è in ogni pagina |
| [Vello](https://github.com/linebender/vello) | Disegna le pagine, con la scheda grafica o il processore |
| [Parley](https://github.com/linebender/parley), [HarfRust](https://github.com/harfbuzz/harfrust) e [ICU4X](https://github.com/unicode-org/icu4x) | Trovano i font e compongono il testo nelle scritture di tutto il mondo |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) e [RTen](https://github.com/robertknight/rten) | I modelli che riconoscono il testo nelle scansioni, e ciò che li esegue |
| [Oxc](https://github.com/oxc-project/oxc) e [PsychoScript](https://github.com/anomalyco/psychoscript) | Eseguono gli script dei moduli PDF |
| [RustCrypto](https://github.com/RustCrypto) e [rustls](https://github.com/rustls/rustls) | Firme digitali e connessioni sicure |
| [Citation Style Language](https://citationstyles.org), la [comunità cinese di Zotero](https://github.com/zotero-chinese/styles) e [citeproc-js](https://github.com/Juris-M/citeproc-js) | Gli stili di citazione, e il codice che li applica, derivato da citeproc-js |
| [SQLite](https://sqlite.org) | Legge la tua biblioteca di Zotero quando la importi, e ricorda dove hai smesso di leggere |
| [rust-pinyin](https://github.com/mozillazg/rust-pinyin) | Converte il cinese in pinyin, per la ricerca e le chiavi di citazione |
| [Fluent](https://projectfluent.org) | Gestisce i testi dell’app in 15 lingue |
| [Inter](https://rsms.me/inter/), [Noto Sans CJK](https://github.com/notofonts/noto-cjk) e [Liberation](https://github.com/liberationfonts/liberation-fonts) | Font di questo sito e del testo che modifichi in un PDF |

## E centinaia di altri {#everyone}

Lanti è scritto in [Rust](https://github.com/rust-lang/rust) e usa centinaia di altre librerie open source, molte delle quali curate da una o due persone nel tempo libero. Qui non possiamo nominarle tutte, ma l’app lo fa: apri “Informazioni su Lanti” e scegli “Ringraziamenti”. Ogni download contiene anche le loro licenze complete.

## Passare il testimone {#licence}

Anche Lanti è open source, con licenza [AGPL-3.0](https://github.com/ifsheldon/lanti/blob/lanti/LICENSE). Puoi usarlo, leggerne il codice, modificarlo e condividerlo. Se condividi una versione modificata, condividi il suo codice alle stesse condizioni.

Se Lanti ti è utile, parte del grazie spetta ai progetti di questa pagina. Molti accolgono volentieri segnalazioni di errori, traduzioni, codice o donazioni.
