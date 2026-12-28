# Enregistrer depuis le navigateur

Ouvrez la page d’un article dans Chrome, Edge, Safari ou Firefox, cliquez sur l’extension et confirmez où il doit aller. L’article est dans votre bibliothèque, et son PDF suit.

## Installer l’extension {#install}

- **Chrome :** installez-la depuis le [Chrome Web Store](https://chromewebstore.google.com/detail/pkdhcijnhhodenmgnanemjpajgjnceip).
- **Edge :** installez-la depuis les [Modules complémentaires Microsoft Edge](https://microsoftedge.microsoft.com/addons/detail/lanti-connector/hnekpjkakbhkcjnhmjhgbgokmoeednok).
- **Safari :** elle est fournie avec Lanti pour macOS. Ouvrez Lanti une fois, puis cochez-la dans les réglages de Safari, sous Extensions. Il faut Safari 18.4 ou version ultérieure.

Chrome et Edge rangent les nouvelles extensions derrière la pièce de puzzle de la barre d’outils. Épinglez-la depuis cet endroit pour garder son bouton sous les yeux.

**Firefox :** l’extension n’est pas encore dans la boutique. Pour l’instant, compilez-la à partir du [code source](https://github.com/ifsheldon/lanti/tree/lanti/extension). Il vous faut Node.js, `jq`, `rsync` et `rsvg-convert` :

```sh
git clone https://github.com/ifsheldon/lanti.git
cd lanti
git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators
git -C zotero-pins/zotero-connectors submodule update --init src/translate src/utilities src/zotero-schema
extension/build.sh
```

Le résultat se trouve dans `target/extension/firefox`. Ouvrez `about:debugging`, choisissez « Ce Firefox », cliquez sur « Charger un module complémentaire temporaire » et choisissez `manifest.json` dans ce dossier. Il faudra la charger à nouveau après chaque redémarrage de Firefox.

## Enregistrer un article {#save}

1. Sur la page de l’article, cliquez sur le bouton de l’extension.
2. Vérifiez l’article et la collection où il va. Vous pouvez choisir une autre collection ou ajouter des étiquettes.
3. Cliquez sur « Enregistrer », ou appuyez sur Entrée.

Rien n’est écrit tant que vous n’avez pas enregistré. Échap annule.

Dans Chrome et Edge, la première fois que vous cliquez sur le bouton, l’extension demande si elle peut lire les pages que vous visitez. Tant que vous n’avez pas accepté, elle ne lit rien.

L’article va dans le projet et la collection utilisés en dernier dans Lanti. Si Lanti n’est pas ouvert, l’extension demande s’il faut l’ouvrir.

Quand un PDF est ouvert seul dans Firefox, tout cela se passe dans une petite fenêtre à part.

## En enregistrer plusieurs à la fois {#several}

Sur une page de résultats de recherche ou le sommaire d’une revue, le bouton liste les articles présents. Cochez ceux que vous voulez. Ceux qui sont déjà dans votre bibliothèque sont signalés.

## Articles que vous avez déjà {#duplicates}

L’extension vous prévient et vous laisse choisir : ajouter ou remplacer le PDF, prendre la version plus récente, garder les deux, enregistrer une autre copie, ou tout laisser tel quel.

## Pages web ordinaires {#pages}

Si une page ne contient aucun article que l’extension sache lire, choisissez « Enregistrer comme page web » pour garder son titre, son adresse et la date. Lanti n’enregistre pas de capture des pages web.

## Enregistrer sans ouvrir la fenêtre {#background}

Activez « Rester en arrière-plan » dans « Réglages › Général ». Vous pourrez alors enregistrer depuis le navigateur même après avoir fermé la fenêtre de Lanti. Il démarre à l’ouverture de votre session, avec une icône dans la barre des menus ou la zone de notification, d’où vous pouvez le quitter. Sur un bureau Linux qui n’affiche pas d’icônes de notification, comme GNOME sans extension pour cela, Lanti se ferme toujours avec sa dernière fenêtre.

## À côté de l’extension de Zotero {#with-zotero}

L’extension de Lanti est construite sur celle de Zotero et connaît les mêmes sites. Les deux utilisent des ports différents : vous pouvez les installer ensemble.
