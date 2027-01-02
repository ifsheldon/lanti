# Sincronizzazione e backup

La tua libreria è una cartella: sincronizzala come fai con gli altri tuoi file. Lanti non ha una sincronizzazione propria, né un account.

## Con un servizio cloud {#cloud}

Metti la cartella del progetto in iCloud Drive, OneDrive, Dropbox o un altro servizio. Sull’altro computer aspetta che i file siano arrivati, poi scegli “Aggiungi un progetto…” nel menu dei progetti e seleziona la cartella.

Se annoti lo stesso articolo su due computer nello stesso momento, la maggior parte dei servizi cloud conserva due versioni del file. Lascia finire la sincronizzazione prima di cambiare computer.

## Con Git {#git}

A parte i PDF e i file che aggiungi tu, tutto ciò che Lanti scrive è testo. Ogni annotazione e ogni campo BibTeX ha la sua riga, quindi vedi a colpo d’occhio che cosa è cambiato, e i merge vanno raramente in conflitto.

Di solito i PDF degli articoli non devono stare in un repository pubblico. Quando crei un progetto, fai in modo che Git li ignori:

```sh
lanti lib init --gitignore
```

Se hai già un progetto, aggiungi queste righe a `.gitignore`:

```
/refs/**/*.pdf
/refs/**/*.epub
```

Chi riceve il repository può poi eseguire il comando qui sotto. I PDF che venivano dal web vengono scaricati di nuovo dallo stesso indirizzo, e Lanti controlla che siano gli stessi file:

```sh
lanti lib fetch
```

I PDF che hai trascinato tu non hanno un indirizzo, quindi mandali in un altro modo.

## Condividere con altri {#share}

Condividi la cartella o il repository Git. Ogni annotazione dice chi l’ha aggiunta, con il nome indicato in “Impostazioni › Generali”. Se il progetto ha uno [stile di citazione](/it/docs/styles/#project), le citazioni sono uguali per tutti. Lanti non ha altre funzioni per lavorare insieme.

## Che cosa non si sposta {#local}

La pagina a cui sei e che cosa hai letto vengono ricordati separatamente su ogni computer.

## Backup {#backup}

Basta un backup della cartella del progetto. Lanti è ancora giovane, quindi fallo davvero.
