# Organiser votre bibliothèque

La bibliothèque a trois parties : les collections et les étiquettes à gauche, la liste des articles au milieu, et les détails de l’article sélectionné à droite.

## Collections {#collections}

Les collections sont des dossiers, et peuvent en contenir d’autres.

- **En créer une :** cliquez sur + à côté de « Collections », à gauche. Pour en créer une dans une autre, faites un clic droit sur celle-ci et choisissez « Nouvelle collection ».
- **Y mettre des articles :** glissez-les de la liste sur la collection, ou coupez-les et collez-les.
- **En retirer des articles :** faites un clic droit sur un article et choisissez « Retirer de “…” ». Il reste dans la bibliothèque, mais plus dans cette collection.

Un nom ne peut pas contenir `/ \ : * ? " < > |`, pour que le dossier fonctionne sur tous les systèmes.

## Un article dans plusieurs collections {#links}

Utilisez un lien. Faites un clic droit sur l’article, choisissez « Ajouter un lien dans », puis une collection. Ou maintenez Alt (Option sur Mac) en déposant l’article sur une collection.

Un lien, c’est le même article. Quelle que soit la collection où vous l’ouvrez, vos surlignages et vos modifications se retrouvent dans toutes.

**Une copie, c’est autre chose.** C’est un élément distinct, avec sa propre clé de citation, et les deux évoluent ensuite chacun de leur côté.

Supprimer un lien dans une collection avec la touche Suppr (Delete) ne retire que le lien. L’article reste.

## Étiquettes {#tags}

Ajoutez et retirez des étiquettes dans les détails à droite. Cliquez sur une étiquette à gauche pour ne voir que les articles qui la portent.

Pour étiqueter plusieurs articles d’un coup, sélectionnez-les et choisissez « Étiquettes… ». Faites un clic droit sur une étiquette à gauche pour la renommer ou la supprimer dans tout le projet. Donnez-lui le nom d’une autre et les deux n’en font plus qu’une.

## Recherche {#search}

Appuyez sur ⌘F (Ctrl+F sous Windows et Linux) et tapez : la liste se réduit au fur et à mesure. La recherche porte sur les titres, les auteurs, les éditeurs scientifiques, les années, les revues et colloques, les maisons d’édition, les étiquettes et les clés de citation. Si vous tapez plusieurs mots, tous doivent correspondre. Les majuscules et les accents ne comptent pas.

Vous pouvez trouver les articles en chinois par leur pinyin. Pour 《深度学习综述》, tout ceci fonctionne :

- syllabes entières : `shendu xuexi`, `shenduxuexi`
- initiales : `sdxx`

La recherche porte sur les informations des articles, pas sur leur texte. Pour chercher dans le texte de nombreux PDF, utilisez [`lanti grep`](/fr/docs/cli/#pdf) en ligne de commande.

## Filtres {#filters}

Cliquez sur le bouton à côté du champ de recherche et choisissez un critère : étiquettes, auteurs, revue ou colloque, type d’élément, état de lecture, présence d’un PDF ou d’annotations, langue, maison d’édition ou période. Un clic droit sur l’en-tête d’une colonne marche aussi.

- Cochez autant de valeurs que vous voulez. Le nombre à côté indique combien d’articles vous verriez. Dans une longue liste, tapez pour trouver une valeur.
- Les articles auxquels il manque quelque chose sont sous « (vide) » : vous trouvez ainsi ceux sans auteur ou sans revue.
- Pour les étiquettes, choisissez s’il en suffit d’une ou s’il les faut toutes.
- Pour les dates, tapez une année, un mois ou un jour à chaque bout, par exemple de 2020 à 2023.

Les filtres restent affichés au-dessus de la liste. Cliquez sur l’un d’eux pour le modifier, ou sur son × pour l’effacer.

## Ce que contient un article {#contents}

L’icône devant un titre indique ce que c’est : un article de revue, une prépublication, un livre, une page web, etc. Laissez le pointeur dessus pour lire le type. Un trombone au bout de la ligne signifie qu’il y a un PDF ou un EPUB. S’il est pâle, le fichier n’est pas sur cet ordinateur.

Cliquez sur la flèche devant un article pour voir en dessous ses PDF, ses notes et ses autres fichiers, et sur la flèche devant un PDF pour voir vos annotations. Sélectionnez l’un d’eux pour en voir les détails à droite, ou double-cliquez dessus pour l’ouvrir.

## Colonnes {#columns}

Faites un clic droit sur l’en-tête d’une colonne pour :

- choisir les colonnes affichées ; les moins courantes sont sous « Plus de colonnes »
- ajuster la largeur au contenu
- filtrer par son contenu

Cliquez sur un en-tête pour trier, et glissez-le pour déplacer la colonne.

## Détails {#details}

Cliquez sur un champ pour le modifier, y compris sur le résumé. Vous écrivez du texte ordinaire, et Lanti se charge du BibTeX. Le champ est enregistré dès que vous avez fini. Faites un clic droit sur le nom d’un champ pour choisir ceux qui s’affichent. La référence, tout en haut, peut aussi être masquée.

Sous les champs se trouvent ses fichiers, ses notes et ses annotations. Cliquez sur une annotation pour aller à sa page.

Quand plusieurs articles sont sélectionnés (clic avec Shift, ou avec ⌘/Ctrl), vous pouvez copier d’un coup leur BibTeX, leurs clés de citation ou leur bibliographie, les exporter, les étiqueter ou les marquer comme lus.

## Articles associés {#related}

Sélectionnez au moins deux articles et choisissez « Associer les éléments », dans le menu du clic droit ou dans les détails. Chacun affiche alors les autres sous « Associés ». Cliquez sur l’un d’eux pour y aller, ou sur son × pour défaire l’association.

## Le même article en double {#merge}

Sélectionnez les exemplaires, cinq au plus, puis faites un clic droit et choisissez « Fusionner 2 éléments… ». Ils s’affichent côte à côte, avec l’article fusionné à droite. Cliquez sur une valeur pour l’utiliser, ou saisissez la vôtre.

Tous les PDF, notes, annotations et étiquettes sont conservés, et les originaux vont dans la corbeille. Vous avez quelques secondes pour annuler. Les clés de citation que vous n’avez pas choisies restent dans le champ `ids`, où biblatex les retrouve.

## Plusieurs projets {#projects}

Un projet est un dossier avec ses propres articles et collections. Vous pouvez par exemple garder vos lectures générales dans l’un, et ce qui sert à un article dans le dossier de cet article.

- **En ajouter un :** choisissez « Ajouter un projet… » dans le menu des projets en haut à gauche, puis n’importe quel dossier. Si c’est déjà un projet, Lanti l’utilise. Sinon, un dossier `refs` et un fichier de projet y sont créés, et vos autres fichiers ne sont pas touchés. Les PDF déjà présents dans le dossier ne sont pas ajoutés pour autant : [importez-les](/fr/docs/add/#folder).
- **Changer de projet :** dans le même menu.
- **Déplacer ou copier des articles :** coupez-les ou copiez-les, passez à l’autre projet et collez. Leurs informations, leurs PDF et leurs annotations suivent. Un article que l’autre projet contient déjà n’est pas ajouté une seconde fois.

Un lien peut aussi mener à un article d’un autre projet. Si vous partagez ensuite ce projet seul, cet article n’en fait pas partie, et Lanti vous le rappelle.

## Supprimer {#delete}

Appuyez sur Suppr (Delete) et l’article quitte la liste. Vous avez 6 secondes pour annuler. Ensuite, tout son dossier va dans la corbeille du système, où vous pouvez encore le récupérer. Si vous quittez ou changez de projet, il y va aussitôt.

Supprimer une collection supprime aussi les articles qu’elle contient, sauf ceux qui ont aussi un lien dans une autre collection.
