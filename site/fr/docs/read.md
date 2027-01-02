# Lire et annoter

Double-cliquez sur un article pour l’ouvrir. Ce que vous ajoutez est enregistré aussitôt, et le PDF lui-même ne change jamais.

## L’étagère de lecture {#shelf}

L’étagère est le deuxième onglet. Elle réunit les articles en cours de lecture, avec la page où vous en êtes, puis les nouveaux que vous n’avez pas encore ouverts. Chaque projet a sa rangée, et les PDF qui ne sont dans aucun projet ont la leur, tout en haut. Cliquez sur un article pour reprendre là où vous en étiez.

![L’étagère de lecture : une rangée par projet, avec la page où chaque article a été laissé](/pics/en-shelf-light.webp)

Un article est considéré comme en cours dès que vous l’ouvrez. Quand vous l’avez fini, faites un clic droit dessus et choisissez « Marquer comme lu » : il quitte l’étagère.

## Annoter {#annotate}

Sélectionnez du texte et cliquez sur « Surligner » dans la barre d’outils. Ou choisissez d’abord l’outil, puis marquez le texte.

- **Sur le texte :** surligner, souligner, souligner en ondulé, barrer
- **Sur la page :** note, dessin, rectangle, ellipse, ligne, flèche, zone de texte
- **Mesures :** longueur, périmètre, aire, comptage. Si la page est dessinée à l’échelle, choisissez d’abord « Définir l’échelle… »

Cliquez sur une annotation pour changer sa couleur, écrire un commentaire ou la supprimer. « Autre couleur… » vous permet de composer la vôtre. Faites glisser une extrémité d’un surlignage pour y inclure plus ou moins de texte, ou le coin d’une forme pour changer sa taille. ⌘Z (Ctrl+Z) annule.

![Un article ouvert, avec une phrase surlignée](/pics/en-read1-light.webp)

« Présentation › Barre latérale › Notes » ouvre à droite la liste de toutes les annotations, page par page, y compris celles que des agents ont ajoutées. Si elles portent plusieurs noms, vous pouvez n’en afficher qu’un.

« Présentation › Barre latérale › Balisages » les montre dans un tableau sous la page, avec la valeur des mesures. Vous pouvez le trier, le filtrer, marquer chacune comme acceptée ou rejetée, et exporter le tout en CSV ou en PDF.

Les annotations sont enregistrées à côté de l’article, dans `annotation.jsonc`. Le format est décrit dans [Le dossier du projet](/fr/docs/files/#annotations).

## Livres {#books}

Les livres EPUB s’ouvrent dans la même fenêtre, avec la même étagère de lecture, la même barre latérale et la même recherche. Cliquez sur « Aa » dans la barre d’outils pour régler la taille du texte, sa police et les marges.

Vous pouvez surligner, souligner, barrer et ajouter des notes. Vos annotations restent avec leurs mots quand les pages changent. « Fichier › Exporter › PDF avec annotations… » enregistre le livre en PDF, avec vos annotations sur les pages.

Le dessin et les mesures sont réservés aux PDF. Le texte vertical n’est pas encore pris en charge, et les formules sont écrites sur une ligne.

## Annotations déjà présentes dans un PDF {#own}

Ce que d’autres ont marqué dans un PDF s’affiche normalement, mais ne peut pas être modifié. Pour travailler dessus, appuyez sur ⇧⌘P (Ctrl+Shift+P) pour ouvrir « Toutes les commandes » et lancez « Copier les annotations du PDF dans la bibliothèque ».

## Échanger des annotations avec d’autres logiciels PDF {#exchange}

- **Pour d’autres personnes :** « Fichier › Exporter › PDF avec annotations… » crée un nouveau PDF avec vos annotations dessinées sur les pages. N’importe quel lecteur les affiche.
- **Pour un autre logiciel :** « Fichier › Exporter › Annotations (XFDF)… ». XFDF est un format standard pour les annotations, que beaucoup de logiciels PDF savent importer.
- **Pour en importer :** « Fichier › Importer des annotations… », puis un fichier XFDF ou un PDF. Vous pouvez aussi déposer un fichier `.xfdf` sur un article.

Les annotations que vous avez déjà sont ignorées, jamais ajoutées en double, et vos propres modifications sont conservées.

## Voir une référence sans quitter la page {#preview}

Laissez le pointeur sur une citation, ou sur un lien vers une figure, un tableau, une équation ou une section, et Lanti l’affiche sur place. Pour une citation, c’est l’entrée correspondante de la bibliographie. Cliquez sur le lien pour y aller.

Cela fonctionne avec les PDF et les EPUB qui contiennent de tels liens. Si un article n’en a pas, rien ne s’affiche.

## Vue partagée et fenêtres {#windows}

- Glissez un onglet vers le côté gauche ou droit de la page pour voir deux articles côte à côte.
- Pour voir le même article des deux côtés, appuyez sur ⌥⌘N (Alt+Shift+N) et choisissez « Ce document ». Faites un clic droit sur une citation ou un lien vers une figure et choisissez « Ouvrir en vue partagée » pour l’afficher de l’autre côté.
- Glissez un onglet hors de la fenêtre pour lui donner la sienne. Un article ouvert dans deux fenêtres montre les mêmes annotations dans les deux. Vous pouvez aussi faire un clic droit sur l’onglet et choisir « Déplacer dans une nouvelle fenêtre ».
- Les onglets peuvent être en haut, en bas, à gauche ou à droite, et la barre d’outils au-dessus ou au-dessous de la page. Faites un clic droit sur une partie vide de l’un ou de l’autre pour choisir.
- Si vous avez beaucoup d’onglets ouverts, appuyez sur ⇧⌘A (Ctrl+Shift+O) pour en chercher un.

## Couleur des pages {#colours}

« Présentation » dans la barre d’outils change les couleurs du papier et du texte : original, sombre, noir, neige, sépia, ou les vôtres. Avec « Suivre l’app », les pages sont sombres tant que l’app l’est. C’est seulement pour la lecture. Le fichier reste tel quel, et l’impression et l’exportation utilisent les couleurs d’origine.

Les photos gardent leurs couleurs sur les pages sombres. Pour les assombrir aussi, désactivez « Conserver les couleurs des images sur les pages sombres » dans « Réglages › Lecteur ».

« Présentation › Mode lecture » recompose le texte sur une seule colonne, ce qui est pratique dans une fenêtre étroite.

## Articles numérisés {#ocr}

Quand vous ouvrez un document numérisé, Lanti reconnaît son texte tout seul, pour que vous puissiez le sélectionner, y chercher et le surligner. Tout se passe sur votre ordinateur. Sous Windows et Linux, un modèle de 31 Mo est téléchargé la première fois.

Pour un article de votre bibliothèque, le texte est gardé dans le dossier de l’article : il n’est pas reconnu une seconde fois, ni sur cet ordinateur ni sur un autre avec lequel vous synchronisez.

Pour décider vous-même quand le texte est reconnu, désactivez « Reconnaissance automatique de texte » dans les réglages et utilisez « Outils › Reconnaître toutes les pages ». « Fichier › Enregistrer un PDF consultable… » enregistre une copie qui contient le texte, pour que d’autres apps puissent aussi y chercher.

## Modifier des PDF {#edit}

Lanti est aussi un éditeur PDF complet : modifier du texte et des tableaux, ajouter des images, signer, remplir des formulaires, masquer des passages, recadrer, ajouter et retirer des pages.

- **Articles de votre bibliothèque :** cliquez sur « Modifier » dans la barre d’outils. Vos modifications sont enregistrées dans une copie, placée dans le dossier `assets/` de l’article sauf si vous choisissez un autre endroit. Le PDF d’origine ne change pas.
- **Autres PDF :** modifiez-les et enregistrez-les directement.
- **Une version plus récente d’un PDF :** « Pages › Remplacer des pages… » met ses pages à la place des anciennes et garde ce que vous y avez annoté.
- **Comparer deux versions :** « Présentation › Comparer › Superposer avec… » les place l’une sur l’autre. En rouge, ce qui n’est que dans l’ancienne ; en bleu, ce qui n’est que dans la nouvelle.
- **Le texte invisible :** « Outils › Inspecter › Afficher le texte masqué » liste les mots qui sont dans le fichier mais ne se voient pas sur ses pages.
