# Confidentialité et réseau

Vos articles, vos annotations et vos notes restent sur votre ordinateur. Il n’y a pas de compte, et Lanti ne collecte aucune donnée d’utilisation.

## Quand Lanti se connecte à Internet {#network}

| Quand | Ce qui est envoyé | À qui |
|---|---|---|
| Vous ajoutez un PDF que Lanti ne peut pas identifier seul : glissé, depuis son adresse, ou enregistré dans le navigateur | Son nom de fichier, ses informations intégrées, et le texte et la mise en page de ses 5 premières pages | Le service de reconnaissance de Zotero |
| Vous ajoutez un article par DOI, identifiant arXiv ou ISBN, ou un PDF ou un EPUB a été identifié | Cet identifiant | doi.org, arXiv ou des catalogues de bibliothèques |
| Vous ajoutez un article depuis arXiv ou depuis une adresse | Une demande pour obtenir le PDF | Le site qui l’héberge |
| Vous ajoutez un style de citation depuis une adresse | Une demande pour obtenir le style | Le site qui l’héberge |
| Une fois par jour, pour chercher une nouvelle version | La version que vous avez | GitHub |
| Vous reconnaissez pour la première fois le texte d’un document numérisé (Windows et Linux) | Une demande pour obtenir le modèle de reconnaissance, rien de votre fichier | Le serveur de Darkline |
| Vous signez un PDF par un prestataire en ligne, ou avec un horodatage | Une empreinte à signer et, en ligne, vos identifiants de connexion ; rien du contenu du PDF | Le prestataire que vous avez choisi |
| Vous activez « Vérifier la Liste de confiance de l’UE » dans les Réglages, ou mettez la liste à jour | Une demande pour obtenir les listes | La Commission européenne et les États membres de l’UE |

Les PDF d’arXiv portent leur numéro sur la première page. Ce numéro suffit, et rien de leur contenu n’est envoyé. La reconnaissance du texte des documents numérisés se fait entièrement sur votre ordinateur.

## Désactiver l’accès au réseau {#switches}

Il y a quatre options dans « Réglages › Général », sous « Réseau » :

- **Reconnaître automatiquement les PDF déposés.** Cela vaut aussi pour les PDF venus d’une adresse ou du navigateur. Si l’option est désactivée, les articles impossibles à identifier sur votre ordinateur portent la mention « À compléter », et c’est à vous de saisir leurs informations.
- **Rechercher les données bibliographiques.** Si l’option est désactivée, un article ajouté par son identifiant n’a que cet identifiant.
- **Télécharger les PDF des articles.** Si l’option est désactivée, vous glissez les PDF vous-même. Si vous collez l’adresse d’un PDF, il est tout de même téléchargé.
- **Rechercher automatiquement les mises à jour.** Si l’option est désactivée, la recherche n’a lieu que lorsque vous choisissez « Rechercher les mises à jour ».

Une nouvelle version se télécharge toute seule et s’installe quand vous quittez. Pour que Lanti vous demande d’abord, désactivez « Télécharger automatiquement les mises à jour » sous « Mises à jour ».

Une version que vous avez compilée vous-même ne recherche pas les mises à jour et ne propose pas la dernière des quatre options.

## La ligne de commande {#cli}

Ces options ne s’appliquent pas aux commandes `lanti` que vous ou un agent exécutez. Celles qui se connectent à Internet sont surtout `lib add`, `lib complete`, `lib fetch` et `update`.

## L’extension du navigateur {#extension}

L’extension ne nous envoie rien. Elle n’a ni compte, ni statistiques, ni publicité, et n’enregistre rien sur les serveurs de Zotero. Dans Chrome et Edge, elle demande votre accord avant de lire quoi que ce soit.

- **Sur les pages que vous ouvrez**, elle vérifie dans le navigateur s’il y a un article à enregistrer, pour que son bouton puisse l’indiquer. Ce qu’elle trouve reste dans le navigateur.
- **Quand vous cliquez sur son bouton**, elle lit cette page : les informations de l’article, l’adresse et le titre de la page, et le PDF ou l’EPUB. Elle les transmet à Lanti sur le même ordinateur, et à personne d’autre.
- **Pour chercher un article**, elle consulte le site lui-même, doi.org, arXiv ou des catalogues de bibliothèques.
- **Les cookies** servent uniquement à lire les informations de l’article et à récupérer son PDF ou EPUB sur le site où vous êtes connecté, comme le ferait le navigateur. Ils ne sont ni conservés ni transmis à Lanti.
- **Si vous lisez par le proxy de votre établissement**, elle retient l’adresse du proxy et les sites que vous ouvrez par son intermédiaire. Cela reste dans le navigateur ; vous pouvez le modifier ou le désactiver dans les réglages de l’extension.

Nous ne vendons pas ces données, ne les transmettons à personne et ne les utilisons que pour enregistrer les articles que vous choisissez. L’utilisation des données par l’extension respecte le règlement du Chrome Web Store relatif aux données utilisateur, y compris ses exigences d’utilisation limitée.

Seuls les programmes de votre ordinateur peuvent atteindre le port sur lequel Lanti écoute. Les pages web ne peuvent pas l’utiliser.

## Agents {#agents}

Lanti ne fait appel à aucun modèle d’IA. Si vous faites lire un article à un agent, c’est cet agent qui détermine si le contenu est envoyé à son fournisseur.

## Ce site web {#site}

Il n’a pas de mesure d’audience et ne charge ni polices ni scripts venus d’ailleurs. La version d’essai en ligne télécharge un article d’exemple depuis arXiv.
