# Premiers pas

Lanti vous aide à rassembler, lire et citer des articles. Cette page vous guide pour l’installer, ajouter un premier article, surligner une phrase et citer l’article dans votre propre texte.

## Installer {#install}

Lanti se trouve sur la [page de téléchargement](/fr/download/).

- **macOS :** ouvrez le `.dmg` et glissez Lanti dans Applications. Il faut un Mac à puce Apple et macOS 13 ou version ultérieure.
- **Windows :** lancez le programme d’installation. Il n’est pas encore signé et Windows affiche un avertissement : cliquez sur « Informations complémentaires », puis sur « Exécuter quand même ». Une fois Lanti installé, l’Explorateur affiche la première page des PDF et leur aperçu.
- **Linux :** exécutez la commande ci-dessous, ou téléchargez un paquet et installez-le avec `sudo apt install ./FILE.deb` ou `sudo dnf install ./FILE.rpm`. Il faut Ubuntu 22.04, Debian 12, Fedora 35 ou une version ultérieure.

```sh
curl -fsSL https://github.com/ifsheldon/lanti/releases/latest/download/install.sh | sh
```

Sous macOS, sous Windows et avec cette commande, Lanti se met à jour tout seul. Avec un paquet Linux, il vous signale les nouvelles versions et c’est à vous de les télécharger.

Sous Windows, vous pouvez aussi l’installer en exécutant ceci dans PowerShell :

```powershell
irm https://github.com/ifsheldon/lanti/releases/latest/download/install.ps1 | iex
```

Pour vous faire une idée, [essayez-le dans votre navigateur](/try/), sans rien installer. Cette version d’essai contient une nouvelle et un article, vous ne pouvez pas y ajouter les vôtres, et le navigateur doit prendre en charge WebGPU.

## La ligne de commande seule {#cli-only}

L’app est fournie avec la commande `lanti`. Là où vous n’avez pas besoin de l’app, sur un serveur par exemple, vous pouvez installer la commande seule.

Sous macOS et Linux, exécutez ceci dans un terminal :

```sh
curl -fsSL https://lanti.reify.ing/install-cli.sh | sh
```

Sous Windows, exécutez ceci dans PowerShell :

```powershell
irm https://lanti.reify.ing/install-cli.ps1 | iex
```

Pas besoin d’être administrateur. Sur Mac, il faut une puce Apple ; sous Linux, toutes les distributions conviennent. Pour la mettre à jour plus tard, exécutez `lanti update`.

Sous macOS et Linux, la commande va dans `~/.local/bin`. Si votre terminal ne trouve pas `lanti`, ajoutez ce dossier à votre `PATH`.

## Compiler Lanti vous-même {#build}

Installez Rust avec [rustup](https://rustup.rs) et, sous Linux, `libxkbcommon-dev`. Exécutez ensuite :

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
cargo build --release
target/release/lanti-desktop
```

La dernière ligne ouvre l’app. La commande `lanti` est dans le même dossier.

## La première ouverture {#first-launch}

Lanti vous pose quelques questions. Vous pouvez appuyer sur Entrée jusqu’au bout et tout modifier plus tard dans les réglages :

1. **Comment vous appeler.** Votre nom est inscrit sur les annotations que vous ajoutez, pour les distinguer de celles d’un agent. Vous pouvez laisser ce champ vide.
2. **L’apparence.** La langue, le mode clair ou sombre, et une couleur.
3. **L’emplacement de votre bibliothèque.** Un dossier `Lanti` dans Documents, sauf si vous en choisissez un autre. Si le dossier choisi contient déjà une bibliothèque, Lanti utilise celle-là. Il demande aussi s’il faut reconnaître automatiquement les PDF, ce qui [envoie leurs premières pages au service de Zotero](/fr/docs/privacy/).
4. **Votre bibliothèque Zotero**, s’il y en a une sur cet ordinateur : [copiez-la dans Lanti](/fr/docs/zotero/) tout de suite, ou passez cette étape et faites-le plus tard depuis le menu Fichier.
5. **L’intégration à votre ordinateur.** Ouvrir ou non les PDF et les fichiers `.bib` et `.ris` avec Lanti, installer la commande `lanti` et les instructions pour les agents et, sous macOS, rester en arrière-plan.

## Ajouter votre premier article {#first-paper}

Au choix :

- Glissez un PDF dans la fenêtre.
- Copiez un DOI, un identifiant arXiv ou l’adresse d’un article, et collez-le dans la bibliothèque.
- Cliquez sur « Ajouter… » dans la barre d’outils et saisissez-le.

Lanti cherche pour vous le titre, les auteurs, l’année et le reste. Un article ajouté depuis arXiv arrive avec son PDF.

Pas d’article sous la main ? Une bibliothèque vide vous propose « Essayer avec un article d’exemple ».

![La bibliothèque : les collections et les étiquettes à gauche, les articles au milieu, les détails de l’article sélectionné à droite](/pics/en-lib-light.webp)

## Lire et surligner {#read}

Double-cliquez sur un article pour l’ouvrir. Sélectionnez une phrase et cliquez sur « Surligner » dans la barre d’outils. C’est enregistré aussitôt, et le PDF lui-même ne change pas.

Quand vous rouvrez l’article, vous le retrouvez là où vous l’aviez laissé. Les articles en cours de lecture sont sur l’[étagère de lecture](/fr/docs/read/#shelf).

## Citer {#cite}

De retour dans la bibliothèque, sélectionnez l’article et cliquez sur « Copier le BibTeX » ou « Copier la clé de citation » dans les détails à droite, puis collez là où vous écrivez. Pour Word, faites un clic droit sur l’article et choisissez « Copier comme › Bibliographie » : vous collez une référence déjà mise en forme. Pour obtenir tout le projet d’un coup, choisissez « Fichier › Exporter le BibTeX… ». Les pages [Citer](/fr/docs/cite/) et [Styles de citation](/fr/docs/styles/) en disent plus.

## Et ensuite {#next}

- Vous venez de Zotero : [Passer de Zotero à Lanti](/fr/docs/zotero/)
- Enregistrer des articles en un clic : [Enregistrer depuis le navigateur](/fr/docs/browser/)
- Vous faire aider par Codex ou Claude : [Travailler avec des agents](/fr/docs/agents/)
- Utiliser plusieurs ordinateurs : [Synchronisation et sauvegarde](/fr/docs/sync/)
