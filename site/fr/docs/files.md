# Le dossier du projet

Un projet est un dossier ordinaire, et ses fichiers sont la bibliothèque elle-même. Il n’y a pas de base de données cachée ailleurs. Modifiez-les dans un éditeur, traitez-les avec des scripts ou laissez un agent les changer : Lanti affiche le résultat aussitôt.

## À quoi il ressemble {#layout}

```
my-research/
  lanti.toml                      marque le projet, contient ses réglages
  refs/                           les articles sont ici
    transformers/                 une collection
      vaswani2017attention/       un article, nommé d’après sa clé de citation
        vaswani2017attention.pdf
        ref.bib                   ses informations
        metadata.toml             étiquettes et date d’ajout
        lock.toml                 provenance du PDF et somme de contrôle
        annotation.jsonc          annotations
        assets/                   notes, diapositives, vidéos
    course/week1/                 une autre collection
      vaswani2017attention/
        link.toml                 un lien vers l’article ci-dessus
```

Votre manuscrit et votre code peuvent aussi être dans le dossier du projet. Lanti ne s’occupe que de `refs/`.

## Chaque fichier {#each}

| Fichier | Contenu | Puis-je le modifier ? |
|---|---|---|
| `lanti.toml` | Le nom du projet, son style de citation et d’autres réglages | Oui |
| `KEY.pdf`, `KEY.epub` | L’article | Mieux vaut éviter : les annotations ne seraient plus au bon endroit |
| `ref.bib` | Une entrée BibTeX | Oui |
| `metadata.toml` | Étiquettes et date d’ajout | Oui |
| `annotation.jsonc` | Annotations | Oui |
| `KEY.pdf.ocr.json` | Texte reconnu dans un document numérisé | Écrit par Lanti |
| `assets/` | Tout ce qui se rapporte à l’article | Oui, mettez-y ce que vous voulez |
| `lock.toml` | L’adresse de téléchargement et la somme de contrôle de chaque PDF | Écrit par Lanti |
| `link.toml` | Renvoie à un élément d’une autre collection | Écrit par Lanti |

Après une modification, vérifiez que tout reste lisible :

```sh
lanti lib check
```

Changez une clé de citation dans l’app ou avec `lanti lib rename`, pas en renommant le dossier : la clé est écrite dans plusieurs des fichiers.

## Les réglages du projet {#project}

```toml
name = "Thesis"
refs = ["refs"]
style = "apa"
locale = "en-GB"
related = [
  ["he2016deep", "vaswani2017attention"],
]
```

C’est le fichier `lanti.toml`. Toutes ses lignes sont facultatives, et un fichier vide suffit.

- `name` est le nom du projet dans l’app. Sans lui, c’est celui du dossier.
- `refs` donne les dossiers où sont les articles.
- `style` est le [style de citation](/fr/docs/styles/#project), pour que tous ceux qui ont le projet obtiennent les mêmes citations. Si Lanti ne fournit pas ce style, placez son fichier `.csl` à côté de `lanti.toml` et écrivez ici le nom du fichier.
- `locale` est la langue des citations, pour les styles qui n’en fixent pas.
- `related` contient les [articles associés](/fr/docs/library/#related), un groupe par ligne.

Les commentaires que vous y écrivez sont conservés.

## Informations {#bib}

```bibtex
@misc{vaswani2017attention,
  author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki},
  title = {Attention {Is} {All} {You} {Need}},
  year = {2017},
  doi = {10.48550/arXiv.1706.03762},
}
```

Il y a une entrée par fichier, et sa clé est le nom du dossier. Écrivez les lettres accentuées et les caractères chinois tels quels. Quand BibTeX n’a pas de type qui convient, par exemple pour un film ou un exposé, l’entrée est un `@misc`, et `entrysubtype` dit ce que c’est.

## Étiquettes {#metadata}

```toml
tags = ["nlp", "à lire de près"]
track = ["notes.md"]
added = 2026-12-22T13:32:53Z
```

`track` est facultatif. Les fichiers de `assets/` qui y sont listés ont aussi une somme de contrôle dans `lock.toml`.

## Annotations {#annotations}

Chaque annotation est sur sa propre ligne : Git montre ainsi laquelle a été ajoutée ou modifiée.

```json
{
  "version": 1,
  "annotations": [
    {"id": "2tpc", "file": "vaswani2017attention.pdf", "page": 2, "kind": "highlight", "color": "#ffb702", "quads": [[209.84, 481.27, 363.91, 481.27, 209.84, 492.23, 363.91, 492.23]], "quote": "the Transformer, a model architecture", "comment": "idée centrale", "by": "Claude", "created": "2026-12-22T13:32:54Z"}
  ]
}
```

- `quote` est le texte marqué, `comment` le commentaire qui l’accompagne, et `by` l’auteur de l’annotation.
- Les positions, comme `quads`, sont dans les coordonnées du PDF. Pour ajouter une annotation, [`lanti annotate`](/fr/docs/agents/#annotate) est plus simple, car la commande calcule la position pour vous.
- Dans un livre, `chapter` et `at` remplacent `page` et `quads` : le chapitre où se trouve l’annotation, et les caractères concernés.
- Vous pouvez écrire des commentaires avec `//`. Ceux qui sont seuls sur leur ligne sont conservés.

Pour voir le format complet de l’un de ces fichiers, exécutez par exemple :

```sh
lanti schema annotation.jsonc
```

## Ce qui n’est pas dans le projet {#outside}

La page où vous en êtes, ce que vous avez lu, la disposition des fenêtres et des listes, et vos réglages sont gardés uniquement sur cet ordinateur, en dehors du projet. S’ils sont perdus, vos articles et vos annotations sont toujours là.

| Système | Réglages | Le reste | Journal |
|---|---|---|---|
| macOS | `~/Library/Application Support/reifying.lanti` | le même dossier | `~/Library/Logs/reifying.lanti` |
| Windows | `%APPDATA%\reifying.lanti` | `%LOCALAPPDATA%\reifying.lanti` | `Logs` dans le dossier précédent |
| Linux | `~/.config/reifying.lanti` | `~/.local/state/reifying.lanti` | `logs` dans le dossier précédent |

Pour afficher leur emplacement sur votre ordinateur, exécutez :

```sh
lanti paths
```

- **Les réglages** sont dans `settings.toml`. Ce fichier les contient tous, avec leur valeur par défaut et un commentaire, y compris quelques-uns qui n’apparaissent pas dans la fenêtre des réglages. Modifiez-le, et le changement est visible quand vous revenez à la fenêtre de Lanti.
- **Le journal** garde les 3 derniers jours. Vous pouvez changer cela dans « Réglages › Dépannage ».
