# Synchronisation et sauvegarde

Votre bibliothèque est un dossier : synchronisez-la comme vos autres fichiers. Lanti n’a pas de synchronisation à lui, ni de compte.

## Avec un espace de stockage en ligne {#cloud}

Placez le dossier du projet dans iCloud Drive, OneDrive, Dropbox ou un autre service. Sur votre autre ordinateur, attendez que les fichiers soient arrivés, puis choisissez « Ajouter un projet… » dans le menu des projets et sélectionnez le dossier.

Si vous annotez le même article sur deux ordinateurs en même temps, la plupart de ces services gardent deux versions du fichier. Laissez la synchronisation se terminer avant de changer d’ordinateur.

## Avec Git {#git}

À part les PDF et les fichiers que vous ajoutez vous-même, tout ce que Lanti écrit est du texte. Avec une ligne par annotation et par champ BibTeX, vous voyez d’un coup d’œil ce qui a changé, et les fusions donnent rarement des conflits.

Les PDF des articles n’ont en général pas leur place dans un dépôt public. Faites-les ignorer par Git quand vous créez un projet :

```sh
lanti lib init --gitignore
```

Si vous avez déjà un projet, ajoutez ces lignes à `.gitignore` :

```
/refs/**/*.pdf
/refs/**/*.epub
```

La personne qui récupère le dépôt peut alors exécuter la commande ci-dessous. Les PDF venus du web sont téléchargés à nouveau depuis la même adresse, et Lanti vérifie que ce sont bien les mêmes fichiers :

```sh
lanti lib fetch
```

Les PDF que vous avez glissés vous-même n’ont pas d’adresse : transmettez-les par un autre moyen.

## Partager avec d’autres {#share}

Partagez le dossier ou le dépôt Git. Chaque annotation indique qui l’a ajoutée, avec le nom inscrit dans « Réglages › Général ». Si le projet a un [style de citation](/fr/docs/styles/#project), les citations sont les mêmes pour tous. Lanti n’a pas d’autre fonction pour travailler à plusieurs.

## Ce qui ne suit pas {#local}

La page où vous en êtes et ce que vous avez lu sont mémorisés séparément sur chaque ordinateur.

## Sauvegarde {#backup}

Une sauvegarde du dossier du projet suffit. Lanti est encore jeune : pensez vraiment à en garder une.
