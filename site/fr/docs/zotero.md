# Passer de Zotero à Lanti

Lanti peut copier toute votre bibliothèque Zotero : éléments, collections, étiquettes, notes, fichiers et annotations de vos PDF. Rien ne change dans Zotero, et vous pouvez continuer à utiliser les deux.

## Importer {#import}

1. À la première ouverture, Lanti vous le propose si vous avez Zotero. Plus tard, choisissez « Importer depuis Zotero… » dans le menu Fichier, ou cliquez dessus dans une bibliothèque vide.
2. Lanti trouve votre bibliothèque Zotero tout seul. Sinon, choisissez le dossier qui contient `zotero.sqlite`.
3. Choisissez ce qu’il faut importer. En plus de « Ma bibliothèque », vous pouvez prendre des bibliothèques de groupe : chacune va dans une collection à son nom.
4. Cliquez sur « Importer ».

Zotero peut rester ouvert. Les bibliothèques de Zotero 5 et des versions suivantes conviennent. Si vous arrêtez en cours de route, relancez l’importation et Lanti récupère le reste.

La ligne de commande le permet aussi. Faites d’abord un essai à blanc pour voir ce qui serait importé :

```sh
lanti lib import zotero --dry-run
lanti lib import zotero
```

## Ce que devient chaque chose {#mapping}

| Dans Zotero | Dans Lanti |
|---|---|
| Collections | Des collections, c’est-à-dire des dossiers. Les collections vides sont importées aussi |
| Un élément présent dans plusieurs collections | Il va dans l’une d’elles, et chacune des autres reçoit un [lien](/fr/docs/library/#links) |
| Éléments | Du BibTeX dans `ref.bib` |
| Clés de citation | Les clés de Zotero ou de Better BibTeX sont gardées quand c’est possible. Les autres sont recréées, et le résultat en donne la liste |
| Marqueurs que vous avez ajoutés | Étiquettes |
| Marqueurs automatiques | Le champ `keywords` dans le BibTeX |
| Éléments associés | [Articles associés](/fr/docs/library/#related) |
| Le PDF ou l’EPUB de l’article | `KEY.pdf`, `KEY.epub` |
| Autres PDF, EPUB, documents | Les pièces jointes de l’élément |
| Vidéos, enregistrements, images, captures de pages web | Le dossier `assets/` de l’élément |
| Fichiers liés | Copiés dans la bibliothèque |
| Notes | Des fichiers Markdown dans `assets/` |
| Surlignages, soulignements, notes, dessins et zones sur les PDF et les EPUB | Des annotations de Lanti, au même endroit et de la même couleur |
| La page où vous en étiez | Vous reprenez à cette page |

## Ce qui n’est pas importé {#left-out}

- Les éléments de la corbeille de Zotero, et les flux.
- Les styles de citation que vous avez ajoutés vous-même à Zotero. Lanti en fournit [plus de 11 000](/fr/docs/styles/). Pour en ajouter un autre, déposez son fichier `.csl` sur la fenêtre où vous choisissez le style.
- Les fichiers introuvables. L’élément est tout de même importé, et le résultat indique ce qui manque. Vous pourrez [les ajouter plus tard](#again).
- Les articles déjà dans votre bibliothèque, d’après leur DOI ou leur identifiant arXiv, et l’ISBN pour les livres. En ligne de commande, `--force` les importe quand même.

## Si vous ajoutez d’autres articles dans Zotero {#again}

Importez à nouveau. Ce qui a déjà été importé reste tel que vous l’avez dans Lanti. Les modifications faites dans Zotero sur des éléments déjà importés ne sont pas reprises. Un élément supprimé dans Lanti revient s’il est encore dans Zotero : supprimez-le là aussi.

Les fichiers introuvables la fois précédente sont ajoutés s’ils sont là maintenant. Leurs annotations et leurs notes sont déjà dans Lanti. Si le résultat signale un fichier manquant, remettez-le dans Zotero et importez à nouveau.
