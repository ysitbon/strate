# ADR-0001 — STRATE · Architecture du moteur de mondes procéduraux

**Statut** — Proposition pour le prototype P0–P1, à réexaminer après la première visite jouable et les premières mesures.

**Portée** — STRATE, premier monde Vêpre, application d’essai Bevy.

**Décision principale** — Stabiliser les résultats observables du moteur. Laisser évoluer les algorithmes, le stockage, l’ordonnancement et la représentation graphique.

## 1. Le problème à résoudre

Dans Vêpre, une venelle passe huit mètres sous un pont. Depuis les deux niveaux, la même position horizontale désigne deux sols distincts. Fermer un accès doit modifier les possibilités de passage. Masquer un pont qui cache le joueur ne doit jamais modifier ces possibilités.

Ce cas distingue trois responsabilités. STRATE définit les surfaces et les raccords. Vêpre définit les lieux et leurs transformations. L’application choisit comment les parcourir et les montrer. Le premier objectif reste de tester le relief à pied avec `cargo run`.

## 2. Dépendances initiales

Dans un dépôt neuf, commencer par trois paquets Cargo. Dans un dépôt existant, préserver les frontières équivalentes qui fonctionnent déjà.

| Paquet | Possède | Dépendances internes |
|---|---|---|
| `strate-core` | Identités, primitives spatiales, surfaces, portails, opérations génériques, validations et calculs de déplacement réutilisables | Aucune |
| `vepre` | Plan des Quais, règles locales, hauteurs, accès, scénarios de la fonderie et tests de parcours | `strate-core` |
| `strate-sandbox` | Composition de l’application, intégration Bevy, contrôles, caméra, rendu, inspection et mesures | `strate-core`, `vepre` |

Le cœur et Vêpre compilent et se testent sans Bevy, fenêtre ni GPU. Ils peuvent utiliser des bibliothèques spécialisées de mathématiques, de géométrie ou de parallélisme. Partager des structures numériques compatibles avec le rendu est souhaitable lorsque cela évite des conversions. Ne pas dupliquer une bibliothèque vectorielle par principe.

Dans la sandbox, séparer le code de projection générique des choix propres à Vêpre. Un second consommateur réel ou des contraintes de construction peuvent justifier d’extraire `strate-bevy`. Même logique pour `strate-generation`. Éviter les paquets vides et les interfaces conçues pour des consommateurs hypothétiques.

## 3. Ce que le moteur garantit

| Contrat | Test concret |
|---|---|
| Identité indépendante du rendu | Détruire et recréer les entités graphiques d’un pont. Son identifiant logique, ses raccords et ses accès sont inchangés. |
| Autorité explicite par donnée | Modifier l’occultation, le niveau de détail ou la caméra. Aucune modification du graphe navigable. |
| Reproductibilité logique | À entrées, version, paramètres et ordre des décisions identiques, retrouver les mêmes identifiants, ouvertures et cotes de raccord dans le périmètre numérique déclaré. |
| Édition cohérente | Refuser une démolition qui supprime le seul appui d’une dalle conservée. L’état publié reste intact. |
| Dépendances locales explicites | Fermer la montée R3–R6. Le passage par H3 reste accessible et les identifiants étrangers à la modification restent inchangés. |

Les contrats décrivent l’effet attendu. La forme exacte des fonctions Rust, les types de collections, l’usage de structures mutables et le nombre d’entités sont des décisions d’implémentation.

## 4. Garder les chemins critiques simples

**Mutation locale.** Une opération peut recevoir `&mut Region`, réutiliser un tampon, modifier une tranche ou traiter un lot en parallèle. Valider avant l’écriture lorsqu’elle devient alors infaillible. Sinon, préparer les changements concernés à part ou prévoir un retour arrière local. Une opération rejetée ne laisse aucun demi-raccord visible.

**Lecture directe.** Le contrôleur peut interroger directement un index de surfaces en mémoire. La caméra peut lire les transformations ECS. Aucun bus de messages, journal, sérialisation ou allocation de commande par pas, sommet ou entité n’est requis.

**Source unique par responsabilité.** Pendant P1, le personnage, les entrées, les animations, la caméra et les effets temporaires peuvent vivre exclusivement dans Bevy. STRATE conserve le plan et l’état des accès qui déterminent les parcours. Le calcul du franchissement reste testable hors écran. Il n’y a aucune raison de recopier la ville logique à chaque image ni de maintenir deux simulations du joueur.

**Granularité libre.** Une façade peut être un maillage par bloc, un ensemble d’instances ou plusieurs entités occultables. Conserver assez de découpage pour masquer une travée sans supprimer toute la rue. Un même élément logique peut produire plusieurs éléments graphiques et inversement.

**Données durables.** Seules les décisions qui doivent survivre à une reconstruction ont besoin d’une représentation durable. Pour la fonderie, quatre états obtenus par des opérations explicites suffisent. Différer le format de sauvegarde, le journal global et le rejeu intégral.

## 5. Deux cas qui guident l’implémentation

### Marcher sous le pont

1. Lire l’entrée et la surface active du personnage dans la sandbox.
2. Interroger les surfaces voisines et résoudre le déplacement avec les portails autorisés. Écrire la nouvelle pose et le nouvel identifiant de surface dans le composant du personnage.
3. Calculer le cadrage et le masquage dans Bevy. Conserver la collision du tablier même lorsqu’il est invisible.

Le rendu peut interpoler à une autre cadence. Une image sans édition de la ville ne doit déclencher ni régénération du quartier ni sérialisation de la topologie.

### Fermer la montée haute

1. L’action F6 cible l’identifiant stable du passage. Vérifier les conditions de fermeture, notamment la présence éventuelle du joueur sur le seuil.
2. Mettre à jour le passage et les données de collision nécessaires dans la même décision logique. Le prochain calcul de mouvement doit observer un état cohérent. Si l’opération échoue, garder la version précédente.
3. Signaler le changement à la projection. Une révision, un identifiant modifié ou une mise à jour directe suffisent selon l’implémentation. Ne pas bloquer le monde en attendant une reconstruction visuelle.
4. Vérifier le détour R3 → H3 → D et la réouverture. Si le coût est insignifiant, un recalcul simple de l’îlot est acceptable. Mesurer avant de développer un système d’invalidation.

Ce cas sert de test de découplage. Une modification des matériaux de la porte ne change aucun trajet. Une modification du trajet fonctionne sans moteur de rendu.

## 6. Déterminisme proportionné au besoin

En P0–P1, figer les identifiants, les connexions, les décisions de transformation et les points de raccord du plan. Quand une comparaison numérique l’exige, documenter son unité, son arrondi et sa tolérance. Ne pas confondre la tolérance de franchissement d’une marche avec la précision d’une sauvegarde. Tester les résultats logiques dans l’environnement de référence. L’identité binaire entre processeurs, compilateurs ou GPU différents n’est pas acquise.

La caméra, les ombres, les animations et l’ordre de préparation des ressources graphiques restent libres. Ne jamais trancher une décision de topologie par l’ordre fortuit d’une requête ECS, d’une collection non ordonnée ou d’une fin de tâche.

À partir de P2, dériver les choix des clés stables du lieu, de la version et du type de décision. Un ajout de toiture doit pouvoir changer sans déplacer une rue. Comparer les résultats dans un ordre canonique aux frontières utiles. Aucun tri global par image.

## 7. Ordonnancement et calcul parallèle

Ordonner seulement les systèmes dont le résultat dépend effectivement de l’ordre. Par exemple, appliquer une fermeture avant la résolution du mouvement concerné, puis mettre la caméra à jour après le déplacement. Une unique chaîne globale collecte → génération → validation → rendu rendrait tous les calculs dépendants du plus lent.

P0–P1 peut rester synchrone. Si les mesures justifient ensuite des tâches longues, procéder ainsi.

- Identifier le secteur, la version de l’algorithme, les paramètres et les révisions des entrées lues, y compris les bordures partagées.
- Calculer en parallèle sur les données nécessaires. Réutiliser les allocations et limiter le nombre de travaux en vol.
- Au retour, vérifier la validité des entrées. Écarter une proposition périmée sans écraser un changement plus récent.
- Publier indépendamment les secteurs disjoints. Pour une frontière commune, choisir un propriétaire logique unique ou publier les deux côtés ensemble. Résoudre les conflits par une règle stable.
- Si l’instant de disponibilité change le gameplay, définir une barrière logique pour les seules données requises ou une règle de repli reproductible. Écarter les résultats périmés ne suffit pas à garantir un rejeu identique.

Le GPU, le SIMD, les traitements par lots, les structures SoA, les caches et les index spécialisés sont possibles. Conserver un cas de référence comparable pour les calculs qui changent les décisions du monde.

## 8. Mesurer avant de figer

**À P1**, livrer le prototype puis établir un premier relevé. Sur la machine cible, lancer une compilation optimisée, consigner matériel, version, résolution, synchronisation verticale et paramètres. Séparer le démarrage à froid des parcours après échauffement. Refaire trois fois les mêmes séquences et conserver les résultats par passage.

| Scénario | Mesures utiles | Décision associée |
|---|---|---|
| Caméra immobile puis rotation en inspection | Temps d’image médian, p95, p99, temps CPU et GPU si disponibles, quantité de géométrie visible | Distinguer coût du rendu et coût du monde |
| Venelle → T0 → R3 → T3 → maison → D | Temps du déplacement et du masquage, nombre de candidats interrogés, pires images avec le lieu | Choisir s’il faut un index local ou revoir le découpage des occultants |
| Fermer et rouvrir R3–R6 depuis A | Délai de prise en compte, quantité de données recalculées, maillages reconstruits | Décider si l’invalidation locale vaut sa complexité |
| Passer entre les quatre époques puis revenir au début | Durée de transformation et d’affichage, nombre de ressources actives, mémoire après répétition | Vérifier les fuites et décider entre recalcul, cache ou tâche en arrière-plan |

À 60 images/s, une image dispose de 16,67 ms au total. C’est un repère de lecture, sans engagement de performance pour le prototype. Ne pas en faire un budget pour chaque système. Si le GPU ou l’affichage sont indisponibles, livrer les mesures réellement possibles et la procédure restante. Ne pas inventer de chiffres.

**À P2–P3**, comparer le plan de référence et le plan dense à seed fixe. Faire aussi varier le nombre de secteurs éloignés à zone active constante. Un coût de déplacement qui croît avec le monde entier indique un parcours global à examiner.

## 9. Quand revoir cette décision

Un changement de stockage, de parallélisme ou de rendu qui conserve les contrats relève du développement courant. Pour modifier un contrat, consigner le cas qui échoue, les mesures avant/après, les conséquences pour les mondes existants et le test qui protégera le nouveau comportement.

La réutilisation se juge ici de manière concrète. Construire deux surfaces et leur passage dans un test de `strate-core`, sans importer Vêpre. Construire ensuite l’îlot et en tester les détours dans `vepre`, sans Bevy. Enfin, afficher le résultat dans la sandbox. Ce sont les trois démonstrations attendues avant de proposer une nouvelle couche d’architecture.
