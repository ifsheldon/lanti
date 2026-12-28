# Questions fréquentes

## Y a-t-il un programme d’installation ? {#download}

Oui, pour macOS, Windows et Linux, sur la [page de téléchargement](/fr/download/). [Premiers pas](/fr/docs/#install) explique comment l’installer.

## Est-ce payant ? {#free}

Non. Lanti est open source sous licence AGPL-3.0, et toutes ses fonctions sont gratuites.

## Un article n’a pas été reconnu. Que faire ? {#not-recognised}

Il porte la mention « À compléter ». Le plus rapide est de trouver le DOI de l’article, de le saisir dans le champ DOI de l’élément et de cliquer sur « Réessayer ». Pour un article d’arXiv, saisissez son adresse dans le champ URL. Vous pouvez aussi remplir les informations vous-même.

## Que veut dire « Non localisée » sur une annotation ? {#unlocated}

Quand un PDF est remplacé, Lanti cherche à nouveau le texte marqué. Si ce texte a disparu, ou s’il apparaît plusieurs fois, il ne devine pas et donne à l’annotation la mention « Non localisée ». Elle n’est plus dessinée sur la page, mais elle est toujours dans la liste des annotations.

## Pourquoi Lanti dit-il que la pièce jointe n’est pas sur cet ordinateur ? {#missing}

Les informations et les annotations sont arrivées, mais pas le PDF, en général parce que les PDF ne sont pas dans Git. Ceux qui viennent du web reviennent avec `lanti lib fetch`. Ceux que vous avez glissés vous-même sont à copier depuis l’autre ordinateur.

## Puis-je déplacer ou renommer des choses dans le gestionnaire de fichiers ? {#move}

Vous pouvez déplacer le dossier d’un article dans une autre collection, mais les liens vers cet article seront rompus. Ne changez pas une clé de citation en renommant le dossier. Le plus sûr est de faire les deux dans l’app, ou avec `lanti lib move` et `lanti lib rename`.

## Puis-je chercher dans le texte de mes articles ? {#full-text}

Le champ de recherche de la bibliothèque ne porte que sur leurs informations. Dans un article ouvert, vous pouvez chercher dans le texte. Pour chercher dans de nombreux articles, exécutez `lanti grep "mots" "refs/**/*.pdf"` dans le dossier du projet.

## Puis-je citer dans Word ? {#word}

Oui, en collant. Sélectionnez les articles, copiez leur citation ou leur bibliographie dans le style voulu, et collez. Il n’y a pas de module pour Word, LibreOffice ou Google Docs, et ce que vous avez collé ne change donc pas tout seul. La page [Styles de citation](/fr/docs/styles/#bibliography) explique comment faire. Pour LaTeX, Typst et Markdown, voyez [Citer](/fr/docs/cite/#write).

## Y a-t-il une app pour téléphone ? {#mobile}

Non. Comme la bibliothèque est un dossier ordinaire, vous pouvez ouvrir les PDF de votre espace de stockage en ligne avec une autre app sur votre téléphone. Vous n’y verrez pas vos annotations, sauf si vous [exportez un PDF qui les contient](/fr/docs/read/#exchange).

## Puis-je l’utiliser en même temps que Zotero ? {#with-zotero}

Oui. L’importation depuis Zotero n’y change rien, et les deux apps et leurs extensions de navigateur ne se gênent pas. En revanche, elles ne se synchronisent pas entre elles.

## Et si je veux partir ? {#leave}

Il n’y a rien à récupérer : vos articles et leurs informations sont déjà des PDF et du BibTeX dans un dossier à vous. Pour un autre gestionnaire de références, exportez un seul `.bib`.

## Où signaler un problème ? {#report}

[Sur GitHub](https://github.com/ifsheldon/lanti/issues). Le journal montre souvent ce qui n’a pas marché : « Réglages › Dépannage » indique où se trouve le fichier. Relisez-le avant de le partager, car il peut contenir des noms de fichiers. Il garde les 3 derniers jours, une durée que vous pouvez changer au même endroit.
