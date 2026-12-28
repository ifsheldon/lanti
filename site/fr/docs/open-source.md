# Construit sur l’open source

Lanti doit son existence à de nombreux projets open source, dont les auteurs partagent leur travail pour que chacun puisse l’utiliser et le prolonger. Cette page cite les projets auxquels nous devons le plus et dit ce que chacun fait dans Lanti. À toutes les personnes qui y ont écrit, testé, traduit ou réparé quelque chose : merci.

## Darkline {#darkline}

[Darkline](https://github.com/anomalyco/darkline) est le lecteur de PDF sur lequel Lanti est construit. L’affichage des pages, le surlignage, les formulaires, les signatures et la reconnaissance du texte des documents numérisés sont pour l’essentiel son œuvre. Nous avons ajouté la bibliothèque autour, et nous continuons d’intégrer ses améliorations. Merci à Anomaly et à toutes les personnes qui ont contribué à Darkline, pour un si bon lecteur et pour l’avoir offert à tous.

## Zotero {#zotero}

[Zotero](https://www.zotero.org) montre depuis de nombreuses années qu’un gestionnaire de références peut être libre, ouvert et fait pour la recherche. Sans lui, Lanti n’existerait pas :

- Le code qui recherche les données bibliographiques, et qui lit et écrit les fichiers de références, est porté depuis celui de Zotero.
- Le Lanti Connector, notre extension de navigateur, est un [Zotero Connector](https://github.com/zotero/zotero-connectors) modifié.
- L’extension connaît des centaines de sites grâce aux [translators de Zotero](https://github.com/zotero/translators), que leurs nombreux auteurs ont écrits puis réparés au fil des changements de ces sites.
- Quand Lanti ne peut pas identifier un PDF seul, il interroge le service de reconnaissance de Zotero.

Merci à l’équipe de Zotero et à chaque auteur de translator. Lanti est un projet distinct : il n’est ni réalisé ni approuvé par l’équipe de Zotero.

## Rune {#rune}

[Rune](https://github.com/anomalyco/rune) dessine tout ce que vous voyez dans l’application : fenêtres, listes, texte, boutons et animations. Grâce à lui, un seul code donne l’application pour macOS, Windows et Linux. Rune vient aussi d’Anomaly : nous leur disons donc merci deux fois.

## D’autres projets dans Lanti {#more}

| Projet | Son rôle dans Lanti |
|---|---|
| [Hayro](https://github.com/LaurenzV/hayro) | Lit les fichiers PDF et détermine ce que contient chaque page |
| [Vello](https://github.com/linebender/vello) | Dessine les pages, sur la carte graphique ou le processeur |
| [Parley](https://github.com/linebender/parley), [HarfRust](https://github.com/harfbuzz/harfrust) et [ICU4X](https://github.com/unicode-org/icu4x) | Trouvent les polices et mettent en forme le texte dans les écritures du monde entier |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) et [RTen](https://github.com/robertknight/rten) | Les modèles qui reconnaissent le texte des documents numérisés, et ce qui les exécute |
| [Oxc](https://github.com/oxc-project/oxc) et [PsychoScript](https://github.com/anomalyco/psychoscript) | Exécutent les scripts des formulaires PDF |
| [RustCrypto](https://github.com/RustCrypto) et [rustls](https://github.com/rustls/rustls) | Signatures numériques et connexions sécurisées |
| [Citation Style Language](https://citationstyles.org), la [communauté chinoise de Zotero](https://github.com/zotero-chinese/styles) et [citeproc-js](https://github.com/Juris-M/citeproc-js) | Les styles de citation, et le code qui les applique, porté depuis citeproc-js |
| [SQLite](https://sqlite.org) | Lit votre bibliothèque Zotero lors de l’importation, et retient où vous en étiez dans votre lecture |
| [rust-pinyin](https://github.com/mozillazg/rust-pinyin) | Convertit le chinois en pinyin, pour la recherche et les clés de citation |
| [Fluent](https://projectfluent.org) | Gère les textes de l’application en 15 langues |
| [Inter](https://rsms.me/inter/), [Noto Sans CJK](https://github.com/notofonts/noto-cjk) et [Liberation](https://github.com/liberationfonts/liberation-fonts) | Polices de ce site et du texte que vous modifiez dans un PDF |

## Et des centaines d’autres {#everyone}

Lanti est écrit en [Rust](https://github.com/rust-lang/rust) et utilise des centaines d’autres bibliothèques open source, dont beaucoup sont entretenues par une ou deux personnes sur leur temps libre. Nous ne pouvons pas toutes les citer ici, mais l’application le fait : ouvrez « À propos de Lanti » et choisissez « Remerciements ». Chaque téléchargement contient aussi le texte complet de leurs licences.

## Transmettre à notre tour {#licence}

Lanti est lui aussi open source, sous licence [AGPL-3.0](https://github.com/ifsheldon/lanti/blob/lanti/LICENSE). Vous pouvez l’utiliser, lire son code, le modifier et le partager. Si vous partagez une version modifiée, partagez son code aux mêmes conditions.

Si Lanti vous est utile, une part des remerciements revient aux projets de cette page. Beaucoup accueillent volontiers des signalements de bugs, des traductions, du code ou des dons.
