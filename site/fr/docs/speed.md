# Performances

Lanti démarre 7 fois plus vite que Zotero, cherche plus de deux fois plus vite et, avec dix articles ouverts, utilise quatre fois moins de mémoire.

## Résultats {#results}

| | Lanti | Zotero 11.0 |
|---|---:|---:|
| Démarrage, 500 références | 113 ms | 866 ms |
| Démarrage, 5000 références | 167 ms | 1036 ms |
| Recherche, 500 références | 39 ms | 80 ms |
| Recherche, 5000 références | 42 ms | 123 ms |
| Mémoire, bibliothèque seule, 500 références | 179 Mo | 399 Mo |
| Mémoire, bibliothèque seule, 5000 références | 197 Mo | 441 Mo |
| Mémoire, avec dix PDF ouverts | 389 Mo | 1619 Mo |
| Dont le pilote graphique | 84 Mo | 116 Mo |

Mesures du 29 décembre 2026. Chaque nombre est une médiane : de dix essais pour le démarrage et la recherche, de cinq pour la mémoire.

## Comment nous avons mesuré {#method}

Lanti 0.1.3 et Zotero 11.0 ont tourné sur le même ordinateur Linux équipé d’une carte graphique NVIDIA, dans des fenêtres de 1920×1080, avec les mêmes références et les mêmes PDF, les deux utilisant la carte graphique pour l’affichage.

- **Démarrage :** de l’ouverture de l’app à la première référence à l’écran.
- **Recherche :** la recherche elle-même, jusqu’aux résultats à l’écran. Zotero attend d’abord une demi-seconde après la dernière frappe. Nous avons appuyé sur Entrée, ce qui lance la recherche aussitôt : cette attente n’est donc pas comptée.
- **Mémoire :** tout ce que l’app utilise, sans compter la mémoire de la carte graphique. La part du pilote graphique correspond aux fichiers du pilote lui-même, que charge toute app dont l’affichage passe par la carte.

## À garder en tête {#caveats}

- Les deux apps avaient déjà été ouvertes. Le premier démarrage après l’allumage de l’ordinateur est plus long, et nous ne l’avons pas mesuré.
- Il s’agit d’un seul ordinateur. Nous n’avons pas fait de mesures sous macOS ni Windows.
- Vos chiffres varieront selon votre ordinateur et votre bibliothèque.

Les scripts et la méthode complète sont publics, [dans docs/perf du code source](https://github.com/ifsheldon/lanti/tree/lanti/docs/perf) (en chinois).
