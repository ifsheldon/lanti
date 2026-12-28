# Travailler avec des agents

Lanti est fourni avec une commande `lanti`, que des agents IA comme Codex et Claude Code utilisent pour trouver des articles, les lire et surligner des passages. Ce qu’ils ajoutent apparaît aussitôt sur l’article que vous avez ouvert, avec leur nom.

Lanti ne contient aucune IA et n’envoie jamais vos articles à un modèle. C’est l’agent que vous utilisez qui détermine si ce qu’il lit est envoyé à son fournisseur.

## Mise en place {#setup}

Dans « Réglages › Général », la section « Ligne de commande et agents IA » installe deux choses :

- **La commande `lanti`.** Sous macOS, c’est ici que vous l’installez et la retirez. Sous Linux et Windows, elle est installée avec l’app.
- **Le skill pour les agents.** Des instructions qui expliquent à un agent comment utiliser Lanti. Elles vont dans `~/.claude/skills` (Claude Code) et `~/.agents/skills` (Codex et d’autres), et sont mises à jour avec l’app.

Lanti vous les propose aussi à la première ouverture. Pour installer le skill en ligne de commande :

```sh
lanti skill install
```

Si votre agent ne prend pas en charge les skills, demandez-lui d’exécuter `lanti --help`.

## Essayer {#try}

Ouvrez votre agent dans le dossier du projet et demandez avec vos propres mots :

- « Ajoute 1706.03762 depuis arXiv à la collection transformers. »
- « Quels articles sur l’apprentissage par renforcement est-ce que j’ai depuis 2020 ? »
- « Lis @vaswani2017attention, surligne le passage sur le coût de l’entraînement et ajoute un commentaire. »
- « Vérifie chaque citation de brouillon.tex. L’article dit-il vraiment cela ? »
- « Classe par sujet, dans des collections, les articles que je n’ai pas lus. »
- « Fais une bibliographie en APA des articles cités dans brouillon.md. »

## Surligner une phrase {#annotate}

```sh
lanti annotate @vaswani2017attention --page 2 \
  --quote "the Transformer, a model architecture" \
  --comment "idée centrale" --by Claude
```

- Après `@` vient la clé de citation.
- `--quote` est un texte de l’article. Lanti trouve où il se situe. S’il n’y est pas, ou s’il y est plusieurs fois, vous obtenez une erreur et rien n’est écrit.
- `--page` est facultatif. Sans lui, la recherche porte sur tout l’article.
- `--by` est le nom de l’agent, pour que vous puissiez distinguer ses annotations des vôtres.
- `--kind` peut aussi valoir `underline`, `squiggly`, `strikeout` ou `note` (qui demande `--comment`), et `--color` change la couleur.

Pour lister toutes les annotations d’un article :

```sh
lanti annotations @vaswani2017attention
```

Chacune a un identifiant dans cette liste. Il sert à la modifier ou à la supprimer :

```sh
lanti annotate edit @vaswani2017attention --id ID --text "appuie la section 3"
lanti annotate delete @vaswani2017attention --id ID
```

## Faire une bibliographie {#cite}

```sh
lanti lib cite --bibliography --style apa --format markdown \
  vaswani2017attention he2016deep
lanti lib style search nature
```

La première commande écrit la bibliographie des articles que vous indiquez, ou de tout le projet si vous n’en indiquez aucun. Sans `--style`, elle suit le style du projet ou, à défaut, APA. La seconde trouve un [style](/fr/docs/styles/) par son nom.

## Lire et écrire les fichiers {#files}

`lanti lib tag` étiquette des articles, retire des étiquettes et les renomme, et `lanti lib file edit` modifie les informations d’un `ref.bib`. Il n’y a pas de commande pour écrire des notes. Les agents modifient directement les fichiers du [dossier du projet](/fr/docs/files/), puis exécutent `lanti lib check` pour s’assurer que tout va bien.

## Ce que les agents ne peuvent pas abîmer {#safety}

- Les commandes `lanti` ne modifient jamais le PDF d’un article. Les modifications vont dans une copie, et un fichier de sortie ne peut pas remplacer ceux que Lanti garde avec un article.
- Les commandes qui modifient votre bibliothèque acceptent `--dry-run`, qui dit seulement ce qui se passerait.
- Si le projet est dans Git, vous voyez tout ce qu’un agent a changé, et vous pouvez revenir en arrière.
