# Ligne de commande

Presque tout ce que l’app fait avec votre bibliothèque, la commande `lanti` peut le faire sans ouvrir de fenêtre. Pour l’installer, voyez [Travailler avec des agents](/fr/docs/agents/#setup), ou [Premiers pas](/fr/docs/#cli-only) pour la commande sans l’app.

Chaque commande a sa propre aide, par exemple `lanti lib add --help`. `lanti --help` les liste toutes.

## Créer un projet {#init}

```sh
cd my-research
lanti lib init --gitignore
```

Les commandes que vous exécutez dans ce dossier, ou n’importe où en dessous, utilisent maintenant ce projet, un peu comme avec Git. Depuis un autre endroit, indiquez-le avec `--project DOSSIER`. `--global` désigne votre bibliothèque principale.

## Votre bibliothèque {#library}

| Commande | Ce qu’elle fait |
|---|---|
| `lanti lib add QUOI…` | Ajouter des articles : PDF, EPUB, DOI, identifiants arXiv, ISBN, adresses, fichiers de références |
| `lanti lib list` | Lister les articles, au besoin par collection, étiquette, auteur, revue ou colloque, date, état de lecture, etc. |
| `lanti lib search MOTS…` | Chercher dans les titres, auteurs, éditeurs scientifiques, années, revues et colloques, maisons d’édition, étiquettes et clés de citation |
| `lanti lib show KEY` | Tout sur un article |
| `lanti lib shelf` | L’étagère de lecture : vos lectures en cours et les nouveautés |
| `lanti lib bib` | Le BibTeX de tout le projet, ou des seuls articles indiqués ; pour un autre format, `--to ris`, `csl-json` ou `endnote-xml` ; `--without abstract` omet un champ |
| `lanti lib fetch` | Télécharger les PDF absents de cet ordinateur, et les vérifier |
| `lanti lib complete KEY` | Relancer la recherche pour un élément à compléter |
| `lanti lib rename ANCIENNE NOUVELLE` | Changer une clé de citation |
| `lanti lib move KEY… --collection CHEMIN` | Déplacer vers une autre collection ou un autre projet |
| `lanti lib copy KEY… --collection CHEMIN` | Faire une copie distincte |
| `lanti lib link KEY… --collection CHEMIN` | Ajouter un lien dans une autre collection |
| `lanti lib unlink KEY… --collection CHEMIN` | Retirer d’une collection sans supprimer |
| `lanti lib delete KEY…` | Placer des articles ou des collections dans la corbeille |
| `lanti lib tag add TAG KEY…` | Étiqueter plusieurs articles ; `tag rename` et `tag remove` modifient une étiquette |
| `lanti lib relate KEY KEY…` | Associer des articles entre eux ; `unrelate` défait l’association |
| `lanti lib merge KEY KEY…` | Fusionner les exemplaires d’un même article |
| `lanti lib collection rename CHEMIN NOM` | Renommer une collection ; les liens vers son contenu suivent |
| `lanti lib relocate KEY` | Retrouver la place des annotations après un changement de PDF |
| `lanti lib export KEY --pdf -o FICHIER` | Exporter le PDF avec ses annotations |
| `lanti lib import zotero` | Importer depuis Zotero |
| `lanti lib import folder DOSSIER` | Copier tous les PDF et EPUB d’un dossier, ses sous-dossiers devenant des collections |
| `lanti lib connector` | Recevoir les articles de l’extension du navigateur sans l’app |
| `lanti lib check` | Chercher d’éventuels problèmes dans le projet |

Avec `lib search`, donnez plusieurs mots sans guillemets : `lanti lib search attention vaswani`.

Une clé de citation peut s’écrire `KEY` ou `@KEY`.

Quelques exemples :

```sh
lanti lib add arXiv:1706.03762v7 --collection transformers --tag nlp
lanti lib add 10.1109/CVPR.2016.90 paper.pdf refs.bib
lanti lib list --collection transformers --year 2017- --unread
lanti lib bib -o references.bib
```

## Fichiers de références {#ref-files}

Un fichier `.bib`, RIS ou un autre fichier de références seul, sans projet.

| Commande | Ce qu’elle fait |
|---|---|
| `lanti lib file show FICHIER` | Voir ce qu’il contient |
| `lanti lib file convert FICHIER -o SORTIE.ris` | L’écrire en BibTeX, RIS, CSL JSON ou EndNote XML, et dire ce qui est perdu |
| `lanti lib file rekey FICHIER.bib` | Donner à ses entrées des clés de citation comme celles de Lanti ; `--dry-run` les liste seulement |
| `lanti lib file edit FICHIER.bib KEY --set year=2017` | Modifier un champ, et rien d’autre dans le fichier |
| `lanti lib file duplicates FICHIER` | Trouver les articles qui y figurent plusieurs fois |
| `lanti default-app` | Voir quelle app ouvre les PDF et les fichiers de références ; `--set bib,ris` choisit Lanti (sous Windows, les paramètres s’ouvrent et c’est vous qui choisissez) |

## Citations et bibliographies {#cite}

Des articles de votre bibliothèque, écrits dans un [style de citation](/fr/docs/styles/).

| Commande | Ce qu’elle fait |
|---|---|
| `lanti lib cite KEY…` | La citation, comme `(Vaswani et al., 2017)` |
| `lanti lib cite KEY… --bibliography` | La bibliographie de ces articles ; sans clé, celle de tout le projet |
| `lanti lib cite --collection CHEMIN` | La bibliographie d’une collection |
| `lanti lib style search MOTS…` | Trouver un style par son nom ; `--kind numeric` et `--field biology` limitent la recherche |
| `lanti lib style set STYLE` | Choisir le style du projet ; `--locale` en donne la langue, `--copy` met aussi son fichier dans le projet |
| `lanti lib style unset` | Retirer le style du projet |
| `lanti lib style list` | Les styles que vous avez ajoutés |
| `lanti lib style add FICHIER` | Ajouter un style depuis un fichier `.csl` ou une adresse web |
| `lanti lib style remove ID` | Placer dans la corbeille un style que vous avez ajouté |
| `lanti lib style check FICHIER` | Dire ce qui ne va pas dans un fichier `.csl`, et à quelle ligne |

Sans `--style`, c’est le style du projet, ou à défaut APA. `--locale fr-FR` choisit la langue.

Pour un seul article, `--locator "p. 5"` donne l’endroit, `--prefix` et `--suffix` ajoutent des mots avant et après, et `--suppress-author` omet les auteurs.

`-o` écrit un fichier : `.rtf`, `.html`, `.md` ou `.txt`. Sans fichier, le format se choisit avec `--format`. Les articles qui ont des numéros de page n’ont pas d’adresse web, sauf avec `--urls`.

## Dans un article {#pdf}

Partout où une commande attend un PDF, `@KEY` désigne un article de votre bibliothèque. Le chemin d’un fichier convient aussi.

| Commande | Ce qu’elle fait |
|---|---|
| `lanti text @KEY --pages 3-5` | Extraire le texte |
| `lanti search @KEY "mots"` | Chercher dans un article |
| `lanti grep "mots" "refs/**/*.pdf"` | Chercher dans le texte de nombreux PDF |
| `lanti outline @KEY` | Afficher la table des matières |
| `lanti render @KEY --pages 1 -o page.png` | Transformer une page en image |
| `lanti annotate @KEY --quote "texte"` | [Surligner une phrase](/fr/docs/agents/#annotate) |
| `lanti annotations @KEY` | Lister les annotations |
| `lanti annotate edit @KEY --id ID --text "…"` | Changer le commentaire d’une annotation, ou sa couleur avec `--color` |
| `lanti annotate delete @KEY --id ID` | Supprimer une annotation |
| `lanti annotate export @KEY -o FICHIER.xfdf` | Exporter les annotations |
| `lanti annotate import FICHIER --to @KEY` | Importer des annotations |
| `lanti takeoff @KEY --csv FICHIER.csv` | Écrire les mesures dans un tableau |
| `lanti ocr @KEY` | Reconnaître le texte d’un document numérisé. Sous Linux, ouvrez d’abord un document numérisé dans l’app, une seule fois, pour télécharger les modèles. Sous Windows, cela rend la reconnaissance plus précise |

Il y en a des dizaines d’autres pour les PDF en général : fusionner, diviser, faire pivoter, compresser, chiffrer, signer, remplir des formulaires, comparer deux versions, etc. Voyez `lanti --help`. Elles ne modifient jamais un PDF de votre bibliothèque, et n’écrasent pas non plus les fichiers que Lanti garde avec lui : utilisez `-o` pour écrire un autre fichier.

## Réglages et journaux {#paths}

`lanti paths` affiche où se trouvent le fichier de réglages, les journaux et la liste de vos projets, et à quel projet appartient le dossier en cours. Ajoutez un nom pour n’afficher qu’un chemin, dans un script :

```sh
cat "$(lanti paths settings)"
tail "$(lanti paths app-log)"
```

## Mise à jour {#update}

La commande fournie avec l’app est mise à jour avec elle. Si vous avez installé la commande seule, `lanti update` la remplace par la dernière version, et `lanti update --check` dit seulement s’il y en a une.

## Dans des scripts {#scripts}

- `--json` donne du JSON. Les erreurs, y compris les options incorrectes, arrivent alors en JSON sur la sortie d’erreur standard, avec un code et souvent une piste.
- Les commandes qui modifient votre bibliothèque acceptent `--dry-run`, qui dit ce qui se passerait et ne change rien.
- `lanti schema lib-list` décrit la sortie de `lanti lib list`, et ainsi de suite pour les autres ; `lanti commands --json` liste toutes les commandes et options, et tous les codes d’erreur.
- `lanti batch` lit de nombreuses tâches sur l’entrée standard et les exécute en même temps.
- Les commandes ne s’arrêtent jamais pour poser une question.

| Code de sortie | Signification |
|---|---|
| 0 | Tout a fonctionné |
| 1 | La commande s’est exécutée, et la réponse est non : l’article est déjà là ou ne peut pas être identifié, `grep` ou `lib style search` n’a rien trouvé, `lib cite` n’avait rien à citer, `lib check` ou `lib style check` a trouvé des erreurs, une conversion avec `--strict` perdrait des informations, ou bien un renommage, un déplacement ou une suppression est fait mais un lien concerné n’a pas pu être corrigé |
| 2 | Options incorrectes, ou projet, élément ou collection inexistants |
| 3 | Un fichier n’a pas pu être lu ou écrit, ou un autre programme modifiait sans cesse le projet |
| 4 | Un fichier est endommagé ou incompréhensible |
| 5 | Un mot de passe est nécessaire |
| 6 | Un autre échec |
| 7 | Un problème de scanner |
| 8 | Le réseau ou un service en ligne a échoué |
