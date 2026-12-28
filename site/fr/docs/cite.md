# Citer

Chaque article a une clé de citation, comme `vaswani2017attention`. C’est elle qui désigne l’article pendant que vous écrivez, et BibTeX s’occupe de la bibliographie. Lanti peut aussi [créer lui-même la bibliographie](#styles), dans le style qu’il vous faut.

## Copier {#copy}

Sélectionnez un article et cliquez sur « Copier la clé de citation » ou « Copier le BibTeX » dans ses détails. Les deux sont aussi dans le menu du clic droit. Si plusieurs articles sont sélectionnés, vous les obtenez tous, avec les clés séparées par des virgules, prêtes pour `\cite{}`.

## Exporter tout le projet {#export}

« Fichier › Exporter le BibTeX… » écrit tout le projet dans un seul fichier `.bib`. Il contient toujours tous les articles, quelle que soit la collection affichée.

La ligne de commande fait la même chose, et vous pouvez donc l’ajouter au script qui compile votre article :

```sh
lanti lib bib -o references.bib
```

## Exporter quelques articles {#export-some}

Faites un clic droit sur un article, sur plusieurs articles sélectionnés ou sur une collection, puis choisissez « Exporter » : BibTeX, RIS, CSL JSON ou EndNote XML. L’export d’une collection comprend les collections qu’elle contient.

## Omettre des champs {#fields}

Le BibTeX copié ne contient ni le résumé ni le chemin du fichier sur votre ordinateur. Choisissez les champs vous-même dans « Réglages › Général », sous « Champs omis ». Votre bibliothèque garde tout.

À l’export, vous voyez d’abord quels champs ont les articles. Ceux que vous cochez ne sont pas écrits dans le fichier ; ceux des réglages sont déjà cochés.

En ligne de commande, indiquez les champs :

```sh
lanti lib bib --without abstract,file -o references.bib
```

## Dans votre texte {#write}

**LaTeX**

```tex
Le Transformer repose uniquement sur l’attention~\cite{vaswani2017attention}.

\bibliographystyle{plain}
\bibliography{references}
```

**Typst**

```typ
Le Transformer repose uniquement sur l’attention @vaswani2017attention.

#bibliography("references.bib")
```

**Markdown (Pandoc, Quarto)**

```md
Le Transformer repose uniquement sur l’attention [@vaswani2017attention].
```

Ce sont ces outils qui décident de l’aspect des citations.

## Bibliographies et styles de citation {#styles}

Lanti peut aussi écrire lui-même les citations et les bibliographies, dans [plus de 11 000 styles](/fr/docs/styles/). Copiez-les et collez-les dans Word, LibreOffice, Google Docs ou un e-mail.

Il n’y a pas de module pour ces logiciels, et ce que vous avez collé ne change donc pas tout seul. Si vous écrivez en Markdown, Pandoc peut produire le fichier Word, avec les mêmes styles `.csl` :

```sh
pandoc article.md --citeproc --bibliography references.bib --csl my-journal.csl -o article.docx
```

## Passer du TeX au PDF et inversement {#synctex}

Si vous écrivez en LaTeX, Lanti peut afficher l’article que vous rédigez et rester synchronisé avec votre éditeur. Compilez-le avec `-synctex=1` ; `latexmk -synctex=1` convient aussi.

- **Du PDF à la source :** maintenez ⇧⌘ (Ctrl+Shift) et cliquez, ou faites un clic droit et choisissez « Aller à la source TeX ». Choisissez d’abord votre éditeur dans « Réglages › Lecteur » : VS Code, Cursor, Zed, Sublime Text, Emacs, VimTeX ou un autre programme.
- **De la source au PDF :** faites exécuter cette commande par votre éditeur, avec ses propres variables pour le fichier et la ligne :

```sh
lanti synctex forward --open --source main.tex --line 42 main.pdf
```

## Clés de citation {#keys}

Une clé est créée quand vous ajoutez un article : le nom du premier auteur, l’année et le premier mot significatif du titre. Les noms et les titres chinois sont transcrits en pinyin. Si la clé est déjà prise, `a` ou `b` est ajouté.

Ensuite, elle ne change jamais toute seule, car vous l’avez peut-être déjà utilisée dans votre texte.

Pour la modifier, cliquez sur la clé de citation dans les détails, saisissez la nouvelle et appuyez sur Entrée. Le dossier, le nom du PDF et la clé dans le BibTeX changent ensemble. Dans votre manuscrit, c’est à vous de la mettre à jour.

Une clé peut contenir des lettres, des chiffres, `_`, `-` et `.`, et commence par une lettre ou un chiffre.

## Modifier les informations {#edit}

Modifiez-les dans les détails, ou ouvrez `ref.bib` dans le dossier de l’élément avec n’importe quel éditeur. Lanti ne remplace pas vos modifications par ce qu’il trouve en ligne.

Dans les détails, vous écrivez du texte ordinaire, tel qu’il s’affiche. Lanti ajoute ce qu’il faut à BibTeX : des accolades autour des mots qui doivent garder leurs majuscules, comme `{BERT}`, et une barre oblique inverse devant des signes tels que `&` et `%`. Ce que vous ne modifiez pas reste écrit comme avant.
