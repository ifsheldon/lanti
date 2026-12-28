# Primi passi

Lanti ti aiuta a raccogliere, leggere e citare articoli. In questa pagina vediamo come installarlo, aggiungere il primo articolo, evidenziare una frase e citare l’articolo in quello che scrivi.

## Installare Lanti {#install}

Scaricalo dalla [pagina di download](/it/download/).

- **macOS:** apri il file `.dmg` e trascina Lanti in Applicazioni. Serve un Mac con chip Apple e macOS 13 o successivo.
- **Windows:** avvia il programma di installazione. Non è ancora firmato, quindi Windows mostra un avviso: fai clic su “Ulteriori informazioni”, poi su “Esegui comunque”. Dopo l’installazione, Esplora file mostra la prima pagina dei PDF e la loro anteprima.
- **Linux:** esegui il comando qui sotto, oppure scarica un pacchetto e installalo con `sudo apt install ./FILE.deb` o `sudo dnf install ./FILE.rpm`. Serve Ubuntu 22.04, Debian 12, Fedora 35 o una versione successiva.

```sh
curl -fsSL https://github.com/ifsheldon/lanti/releases/latest/download/install.sh | sh
```

Su macOS, su Windows e con questo comando, Lanti si aggiorna da solo. Con un pacchetto Linux ti avvisa quando c’è una nuova versione, e la scarichi tu.

Su Windows puoi installarlo anche eseguendo questo in PowerShell:

```powershell
irm https://github.com/ifsheldon/lanti/releases/latest/download/install.ps1 | iex
```

Se prima vuoi dare un’occhiata, [provalo nel browser](/try/), senza installare nulla. La versione di prova contiene un racconto e un articolo, non puoi aggiungerne di tuoi e il browser deve supportare WebGPU.

## Solo la riga di comando {#cli-only}

L’app include il comando `lanti`. Dove l’app non serve, per esempio su un server, puoi installare soltanto il comando.

Su macOS e Linux, esegui questo in un terminale:

```sh
curl -fsSL https://lanti.reify.ing/install-cli.sh | sh
```

Su Windows, esegui questo in PowerShell:

```powershell
irm https://lanti.reify.ing/install-cli.ps1 | iex
```

Non servono i permessi di amministratore. Un Mac deve avere un chip Apple; per Linux va bene qualsiasi distribuzione. Per aggiornarlo in seguito, esegui `lanti update`.

Su macOS e Linux il comando viene messo in `~/.local/bin`. Se il terminale non trova `lanti`, aggiungi quella cartella al `PATH`.

## Compilarlo da sé {#build}

Installa Rust con [rustup](https://rustup.rs) e, su Linux, anche `libxkbcommon-dev`. Poi esegui:

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop
```

L’ultima riga apre l’app. Il comando è `lanti`, nella stessa cartella.

## La prima volta che lo apri {#first-launch}

Lanti ti chiede alcune cose. Puoi premere Invio fino in fondo e cambiare tutto più tardi nelle impostazioni:

1. **Come chiamarti.** Il tuo nome compare sulle annotazioni che aggiungi, per distinguerle da quelle di un agente. Puoi lasciarlo vuoto.
2. **L’aspetto.** La lingua, il tema chiaro o scuro e un colore.
3. **Dove mettere la libreria.** In una cartella `Lanti` dentro Documenti, se non ne scegli un’altra. Se la cartella che scegli contiene già una libreria, Lanti usa quella. Ti chiede anche se riconoscere automaticamente i PDF: per farlo [ne invia le prime pagine al servizio di Zotero](/it/docs/privacy/).
4. **La tua libreria di Zotero**, se ce n’è una su questo computer: puoi [copiarla in Lanti](/it/docs/zotero/) subito, oppure saltare questo passaggio e farlo più tardi dal menu File.
5. **Come si integra nel computer.** Se aprire con Lanti i PDF e i file `.bib` e `.ris`, se installare il comando `lanti` e le istruzioni per gli agenti e, su macOS, se restare in background.

## Aggiungere il primo articolo {#first-paper}

Va bene uno qualsiasi di questi modi:

- Trascina un PDF nella finestra.
- Copia un DOI, un ID arXiv o l’indirizzo di un articolo e incollalo nella libreria.
- Fai clic su “Aggiungi…” nella barra degli strumenti e scrivilo lì.

Titolo, autori, anno e altri dati vengono cercati per te. Un articolo aggiunto da arXiv arriva con il suo PDF.

Non hai un articolo a portata di mano? In una libreria vuota trovi “Prova con un articolo di esempio”.

![La libreria: raccolte e tag a sinistra, gli articoli al centro, i dettagli dell’articolo selezionato a destra](/pics/en-lib-light.webp)

## Leggere ed evidenziare {#read}

Fai doppio clic su un articolo per aprirlo. Seleziona una frase e fai clic su “Evidenzia” nella barra degli strumenti. Viene salvata subito, e il PDF non cambia.

Quando riapri l’articolo, ti ritrovi dove eri rimasto. Gli articoli che stai leggendo sono sullo [scaffale di lettura](/it/docs/read/#shelf).

## Citare {#cite}

Torna nella libreria, seleziona l’articolo, fai clic su “Copia BibTeX” o “Copia chiave di citazione” nei dettagli a destra e incolla nel testo che stai scrivendo. Per Word, fai clic destro sull’articolo e scegli “Copia come › Bibliografia”: incolli un riferimento già formattato. Per avere tutto il progetto in una volta, scegli “File › Esporta BibTeX…”. Trovi altro in [Citare](/it/docs/cite/) e in [Stili di citazione](/it/docs/styles/).

## Come continuare {#next}

- Vieni da Zotero: [Passare da Zotero a Lanti](/it/docs/zotero/)
- Vuoi salvare gli articoli con un clic: [Salvare dal browser](/it/docs/browser/)
- Vuoi farti aiutare da Codex o Claude: [Lavorare con gli agenti IA](/it/docs/agents/)
- Usi più computer: [Sincronizzazione e backup](/it/docs/sync/)
