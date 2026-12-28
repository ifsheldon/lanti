# Salvare dal browser

Apri la pagina di un articolo in Chrome, Edge, Safari o Firefox, fai clic sull’estensione e conferma dove salvarlo. L’articolo finisce nella libreria, e il PDF lo segue.

## Installare l’estensione {#install}

- **Chrome:** installala dal [Chrome Web Store](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip).
- **Edge:** installala dai [Componenti aggiuntivi di Microsoft Edge](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok).
- **Safari:** è inclusa in Lanti per macOS. Apri Lanti una volta, poi attivala nelle impostazioni di Safari, in Estensioni. Serve Safari 18.4 o successivo.

Chrome ed Edge mettono le nuove estensioni dietro l’icona del puzzle, nella barra degli strumenti. Fissala da lì per averne il pulsante sempre in vista.

**Firefox:** l’estensione non è ancora nello store. Per ora va compilata dal [codice sorgente](https://github.com/ifsheldon/lanti/tree/lanti/extension). Servono Node.js, `jq`, `rsync` e `rsvg-convert`:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators
git -C zotero-pins/zotero-connectors submodule update --init src/translate src/utilities src/zotero-schema
extension/build.sh
```

Il risultato si trova in `target/extension/firefox`. Apri `about:debugging`, scegli “Questo Firefox”, fai clic su “Carica componente aggiuntivo temporaneo” e scegli `manifest.json` in quella cartella. Dopo aver riavviato Firefox dovrai caricarla di nuovo.

## Salvare un articolo {#save}

1. Nella pagina dell’articolo, fai clic sul pulsante dell’estensione.
2. Controlla l’articolo e la raccolta in cui andrà. Se vuoi, scegli un’altra raccolta o aggiungi dei tag.
3. Fai clic su “Salva” o premi Invio.

Finché non salvi, non viene scritto nulla. Con Esc annulli.

In Chrome ed Edge, la prima volta che fai clic sul pulsante ti viene chiesto se l’estensione può leggere le pagine che visiti. Finché non accetti, non legge nulla.

L’articolo va nel progetto e nella raccolta che hai usato per ultimi in Lanti. Se Lanti non è aperto, l’estensione ti chiede se aprirlo.

Se in Firefox è aperto direttamente un PDF, tutte queste domande compaiono in una piccola finestra separata.

## Salvarne più d’uno {#several}

In una pagina di risultati di ricerca o nel sommario di una rivista, il pulsante elenca gli articoli presenti. Seleziona quelli che vuoi. Quelli già nella tua libreria sono segnalati.

## Articoli che hai già {#duplicates}

L’estensione ti avvisa e ti lascia scegliere: aggiungere o sostituire il PDF, prendere la versione più recente, tenere entrambe, salvare un’altra copia o lasciare tutto com’è.

## Pagine web normali {#pages}

Se in una pagina non c’è un articolo che l’estensione sappia leggere, scegli “Salva come pagina web” per conservarne titolo, indirizzo e data. Lanti non salva istantanee delle pagine web.

## Salvare senza aprire la finestra {#background}

Attiva “Resta in background” in “Impostazioni › Generali”. Così puoi salvare dal browser anche dopo aver chiuso la finestra di Lanti. Lanti si avvia al login, con un’icona nella barra dei menu o nell’area di notifica da cui puoi chiuderlo. Su un desktop Linux che non mostra icone nell’area di notifica, come GNOME senza un’estensione per questo, Lanti si chiude comunque con l’ultima finestra.

## Insieme all’estensione di Zotero {#with-zotero}

L’estensione di Lanti si basa su quella di Zotero e riconosce gli stessi siti. Le due usano porte diverse, quindi puoi tenerle installate entrambe.
