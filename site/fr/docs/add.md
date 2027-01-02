# Ajouter des articles

Glissez-les, collez-les ou cliquez une fois dans votre navigateur. Lanti cherche les informations pour vous.

## Glisser des PDF {#pdf}

Glissez un ou plusieurs PDF au-dessus de la fenêtre. Avant que vous ne relâchiez, elle montre où ils vont arriver :

- Sur la liste des articles : dans la collection en cours.
- Sur une collection à gauche : dans cette collection.
- Sur un autre projet à gauche : dans ce projet.
- Sur un élément sans PDF : en pièce jointe de cet élément.
- Sur « Ouvrir seulement » à droite : ils s’ouvrent, sans être ajoutés à la bibliothèque.

![Un PDF que l’on glisse : la fenêtre montre où il sera ajouté](/pics/en-drag-light.webp)

Lanti copie le PDF et laisse l’original où il est.

Il identifie ensuite l’article et cherche ses informations. Les PDF d’arXiv portent leur numéro sur la première page : c’est lui qui est utilisé directement. Les autres passent par le service de reconnaissance de Zotero, qui reçoit le contenu des 5 premières pages. Vous pouvez [désactiver cela](/fr/docs/privacy/). Si vous déposez beaucoup de PDF à la fois, ils sont traités l’un après l’autre. Si vous quittez avant la fin, Lanti vous demande d’abord confirmation, et peut quitter tout seul une fois le travail terminé.

## Ajouter un livre {#books}

Glissez un EPUB de la même façon. Lanti lit ce que le livre dit de lui-même et, s’il y trouve un ISBN ou un DOI, cherche le reste. Rien du texte du livre n’est envoyé.

Un élément peut avoir à la fois un PDF et un EPUB. Un double-clic ouvre le PDF.

Les livres protégés contre la copie (DRM) peuvent être ajoutés, mais Lanti ne peut pas les ouvrir.

## Ajouter un dossier entier {#folder}

Choisissez « Fichier › Importer un dossier de PDF ou d’EPUB… », ou glissez le dossier sur la fenêtre. Lanti vous dit d’abord combien de fichiers il a trouvés. Quand vous confirmez, il les copie dans le projet en cours, et les dossiers qu’il contient deviennent des collections.

Le dossier d’origine reste tel quel et ne devient pas un projet. Pour utiliser un dossier là où il est, [ajoutez-le comme projet](/fr/docs/library/#projects). Si vous importez à nouveau le même dossier plus tard, seules les nouveautés sont ajoutées.

## Coller un identifiant ou une adresse {#identifiers}

Collez-le dans la bibliothèque, ou cliquez sur « Ajouter… » et saisissez-le. Lanti comprend :

- les DOI, comme `10.1109/CVPR.2016.90`
- les identifiants arXiv, comme `1706.03762`, ou une version précise : `1706.03762v7`
- les ISBN
- les adresses de DOI et d’articles arXiv
- l’adresse d’un PDF ou d’un EPUB

Un identifiant arXiv apporte aussi le PDF. Un DOI n’apporte que les informations : glissez vous-même le PDF sur l’élément.

## Importer des fichiers de références {#files}

Glissez un fichier exporté depuis un autre logiciel ou une base de données, ou collez son contenu. Lanti regarde ce qu’il y a dedans : une mauvaise extension de fichier n’a pas d’importance.

- **Formats courants :** BibTeX, RIS, CSL JSON, EndNote, PubMed (nbib), RefWorks, Web of Science
- **Catalogues de bibliothèques :** MARC, MARCXML, MAB2, MODS, METS
- **Autres :** Zotero RDF, OVID, Citavi, Primo, DSpace, Crossref, JSON de DataCite et d’OpenAlex, favoris exportés d’un navigateur

Les clés de citation du BibTeX sont gardées quand c’est possible. Les fichiers doivent être en UTF-8 ou en UTF-16. L’ajout depuis un fichier de références n’utilise pas Internet et ne télécharge pas de PDF. Si un fichier contient des champs que la bibliothèque ne peut pas accueillir, Lanti indique ceux qu’il a laissés de côté.

## Ouvrir sans ajouter {#open-file}

Un fichier `.bib`, RIS ou similaire peut aussi s’ouvrir seul, sans être ajouté à la bibliothèque : déposez-le sur « Ouvrir seulement » à droite, ou passez par « Fichier › Ouvrir… ». Vous pouvez alors :

- Modifier des champs et des clés de citation, et enregistrer avec ⌘S (Ctrl+S). Dans un `.bib`, seul ce que vous avez modifié est réécrit : les commentaires et la mise en page restent. Les autres formats sont enregistrés dans un nouveau `.bib`.
- Le convertir en BibTeX, RIS, CSL JSON ou EndNote XML. Si quelque chose n’y trouve pas sa place, vous en voyez la liste avant l’enregistrement.
- Trouver les doublons, et donner aux entrées des clés de citation qui suivent toutes la même règle.
- Ajouter à votre bibliothèque une partie des entrées, ou toutes.

Pour ouvrir ces fichiers d’un double-clic, cochez les types voulus dans « Réglages › Général ». Une app que vous avez compilée vous-même n’a pas ce réglage.

## Partir d’un élément vide {#blank}

Choisissez un type sous « Fichier › Nouvel élément », comme article de revue, livre ou thèse de doctorat, et remplissez les informations à droite. La touche Tab passe au champ suivant. Dès qu’il y a un titre ou un auteur, Lanti propose une vraie clé de citation.

## Éléments à compléter {#incomplete}

Si un PDF n’est pas reconnu, ou si vous êtes hors ligne au moment de l’ajouter, il est ajouté quand même, avec la mention « À compléter ». Sélectionnez-le, puis :

- cliquez sur « Réessayer » pour relancer la recherche,
- trouvez son DOI, saisissez-le dans le champ DOI et cliquez sur « Réessayer », ou
- remplissez les informations vous-même.

Un DOI, un identifiant arXiv ou un ISBN demande une connexion. Hors ligne, rien n’est ajouté, et vous pouvez cliquer sur « Réessayer » plus tard.

Vous pouvez aussi déposer ou coller autre chose qu’une référence, par exemple une image ou un document Word. Lanti vous demande d’abord, puis en fait un élément à compléter.

Ensuite, la clé de citation ne change pas toute seule. Lanti vous demande si vous voulez la nouvelle.

## Articles que vous avez déjà {#duplicates}

- **Le même article.** Même fichier, même DOI ou même identifiant arXiv, ou même ISBN pour un livre : il n’est pas ajouté une seconde fois et Lanti vous montre celui que vous avez. Si vous en voulez vraiment deux, cliquez sur « Ajouter quand même ».
- **Peut-être le même article.** Même titre, même premier auteur et même année : il est ajouté, et Lanti vous dit à quel autre il ressemble.
- **Une autre version d’un article arXiv.** Lanti vous demande s’il faut remplacer le PDF ou garder les deux. Si vous le remplacez, vos annotations suivent leur texte à son nouvel emplacement. Celles dont le texte est introuvable portent la mention « Non localisée ».
