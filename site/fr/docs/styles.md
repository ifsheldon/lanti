# Styles de citation

Le style de citation décide de l’aspect des citations et de la bibliographie : APA, IEEE, Nature, GB/T 7714, ou celui que demande votre revue. Lanti en contient plus de 11 000. Il n’y a rien à installer, et ils fonctionnent hors ligne.

## Trouver un style {#find}

Là où vous choisissez un style, tapez une partie de son nom, comme `JAMA`, `7714` ou `nature`. Les articles sélectionnés apparaissent aussitôt dans ce style, dans le texte et dans la bibliographie : vous voyez tout de suite si c’est le bon.

Vous pouvez aussi filtrer la liste selon la façon de citer (auteur et année, numéros, notes de bas de page) et selon la discipline. Beaucoup de revues utilisent le même style qu’une autre, et la liste dit laquelle. La langue se choisit en bas, sauf si le style a la sienne.

En ligne de commande :

```sh
lanti lib style search jama
```

Chaque ligne commence par l’identifiant du style. C’est lui que vous donnez à `--style`.

## Créer une bibliographie {#bibliography}

Faites un clic droit sur les articles sélectionnés, ou sur une collection, et créez une bibliographie. C’est possible aussi pour tout le projet. Vous la voyez en entier avant de la copier, de l’imprimer ou de l’enregistrer en RTF, HTML ou Markdown. Word et LibreOffice ouvrent le RTF. Un article sans année est signalé, et un clic permet de l’ajouter.

Pour copier rapidement, sélectionnez les articles et appuyez sur ⇧⌘C (Ctrl+Shift+C) pour la bibliographie ou sur ⌥⌘C (Alt+Shift+C) pour la citation, puis collez là où vous écrivez. L’italique est conservé. Le style que vous utilisez d’habitude se choisit dans les réglages.

Ce que vous avez collé ne change pas tout seul. Si vous citez un autre article plus tard, copiez de nouveau la bibliographie.

La ligne de commande le fait aussi :

```sh
lanti lib cite --bibliography --style ieee -o references.rtf
lanti lib cite vaswani2017attention --style apa --locator "p. 5"
```

La première commande écrit la bibliographie de tout le projet dans un fichier. La seconde affiche `(Vaswani et al., 2017, p. 5)`. La page [Ligne de commande](/fr/docs/cli/#cite) dit le reste.

## Un seul style pour un projet {#project}

Choisissez un style pendant que vous créez une bibliographie, et cochez « Toujours l’utiliser pour ce projet » sous l’aperçu. Tous ceux qui travaillent sur le projet obtiennent alors les mêmes citations. À côté de la case figure la ligne qui sera écrite dans `lanti.toml`, dans le dossier du projet :

```toml
style = "ieee"
```

Vous pouvez annuler, ou décocher la case plus tard.

Un style que vous avez ajouté vous-même va aussi dans le projet, sous forme de fichier, car les autres ne l’ont pas. Pour un style fourni avec Lanti, il y a une deuxième case, « Mettre aussi le fichier du style dans le projet ». Cochez-la, et `lanti.toml` indique le nom du fichier, comme `ieee.csl` : le style reste alors tel quel, même si une nouvelle version de Lanti en apporte un plus récent.

La ligne de commande le fait aussi :

```sh
lanti lib style set ieee
lanti lib style set apa --locale fr-FR
lanti lib style unset
```

`--locale` est la langue. `--copy` met aussi le fichier du style dans le projet, et `--dry-run` montre seulement ce qui changerait.

Vous pouvez aussi l’écrire vous-même dans `lanti.toml` : `style` est l’identifiant d’un style, ou un fichier `.csl` du dossier du projet, et `locale` est la langue. `lanti lib check` vous prévient quand le style du projet ne peut pas être utilisé, ou quand personne d’autre ne l’a.

## GB/T 7714 en chinois et en anglais {#gbt7714}

Cherchez `7714` et choisissez un style dont le nom contient « 双语 » (bilingue). Il y a l’édition de 2025 et celle de 2015, chacune avec des numéros, l’auteur et l’année, ou des notes. Les ouvrages chinois reçoivent alors « 等 », et les anglais « et al. » :

```text
[1] Vaswani A，Shazeer N，Parmar N，et al. Attention Is All You Need[J]. Advances in Neural Information Processing Systems，2017，30：5998-6008.
[2] 张三，李四，王五，等. 深度学习综述[J]. 计算机学报，2020，43（1）：1-20.
```

Lanti reconnaît la langue d’après le titre.

## Ajouter votre propre style {#own}

Si votre revue ou votre université vous donne un fichier `.csl`, déposez-le sur la fenêtre où vous choisissez le style, ou ajoutez-le en bas de la liste. Si quelque chose ne va pas dans le fichier, Lanti dit quoi, et à quelle ligne.

La ligne de commande accepte un fichier ou une adresse web :

```sh
lanti lib style add my-journal.csl
```

Un style qui a le même identifiant remplace celui que vous aviez ajouté. `lanti lib style list` montre ceux que vous avez ajoutés. Les styles à l’ancien format, d’avant 2010, ne sont pas utilisables.

## Modifier un style {#change}

Un fichier `.csl` est du texte brut : vous pouvez le modifier dans n’importe quel éditeur de texte, ou le demander à votre agent. Partez d’un style proche de celui qu’il vous faut : ils sont tous sur GitHub, chez [le projet CSL](https://github.com/citation-style-language/styles) et [la communauté chinoise de Zotero](https://github.com/zotero-chinese/styles). Enregistrez-le sous un autre nom et changez son `<title>` et son `<id>`, pour garder aussi l’original. [La documentation de CSL](https://docs.citationstyles.org) explique ce que le fichier peut contenir.

Après chaque modification, vérifiez le fichier et regardez le résultat :

```sh
lanti lib style check my-journal.csl
lanti lib cite --bibliography --style ./my-journal.csl
```

`check` donne chaque erreur avec sa ligne :

```text
my-journal.csl:7: there is no variable titel; is it title?
```

Quand tout est bon, ajoutez-le à Lanti, ou gardez-le dans le dossier du projet et indiquez son nom dans `lanti.toml`.

## Qui fait les styles {#authors}

Les styles sont l’œuvre [du projet Citation Style Language](https://citationstyles.org) et de la communauté chinoise de Zotero. Leurs nombreux auteurs les partagent sous la licence [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). Merci à eux tous.

Les abréviations des noms de revues viennent de la liste des revues de MEDLINE et de la List of Title Word Abbreviations, tenue à jour par [le Centre international de l’ISSN](https://www.issn.org). Merci à eux aussi.
