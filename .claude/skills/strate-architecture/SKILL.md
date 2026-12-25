---
name: strate-architecture
description: >-
  Utiliser pour concevoir, implémenter ou relire une modification de STRATE en Rust ou Bevy ECS
  qui touche aux responsabilités du moteur et de Vêpre, aux surfaces, à la navigation,
  aux transformations du bâti, au déterminisme ou aux performances de la projection 3D.
---

# Architecture de STRATE

Lire [ADR-0001](../../../docs/adr/ADR-0001-STRATE.md) avant une décision structurelle. Pour Vêpre, consulter les sections utiles du [plan des Quais](../../../docs/vepre/plan-v4.md). La section 5.1 fixe les raccords, la section 5.2 les transformations et la section 8 les essais. La maquette HTML illustre les volumes. Elle reste indépendante du programme Rust.

## Identifier le propriétaire de la donnée

Avant de changer le code, identifier le comportement observable, le paquet qui en décide et les autres systèmes qui le lisent. Respecter les dépendances existantes lorsqu’elles assurent ces frontières.

| Question | Emplacement par défaut | Exemple |
|---|---|---|
| Le calcul s’applique-t-il aussi à un autre monde ? | `strate-core` | Franchir une ouverture, vérifier un appui, relier deux surfaces |
| Le choix dépend-il du lieu ou de son histoire ? | `vepre` | Position de la galerie H3, étages démolis, scénario de fermeture |
| Le changement dépend-il de la caméra, des entrées ou du GPU ? | `strate-sandbox` | Masquer un tablier, interpoler la pose, regrouper des maillages |

Garder les deux premiers paquets testables sans Bevy. La sandbox peut détenir la pose active et modifier ses composants directement. Garder les identifiants logiques indépendants des entités ECS. Une surface masquée doit rester praticable. Une ouverture condamnée doit rester fermée après recréation de ses entités graphiques.

## Choisir une implémentation proportionnée

1. Trouver le chemin critique et les données lues ou modifiées. Pour un déplacement, interroger les surfaces voisines et mettre à jour la pose locale. Éviter la copie du quartier et la création d’un événement durable à chaque pas.
2. Pour une édition, valider les entrées avant publication ou préparer un changement local réversible. Rendre cohérents les accès et les collisions avant le prochain mouvement concerné. Sur rejet, vérifier que les deux restent inchangés.
3. Ordonner les systèmes qui partagent une dépendance observable. Préserver le parallélisme ailleurs. Pour une tâche différée, vérifier les révisions effectivement lues, y compris les bordures, avant de publier. Tester le retour tardif d’un résultat périmé.
4. Si plusieurs résultats sont valides, choisir avec une clé stable. Éviter toute dépendance à l’ordre des requêtes ECS, des tables non ordonnées ou des fins de tâches. Séparer les décisions topologiques des variations de rendu.
5. Conserver les mutations locales, les lots, les tampons réutilisés et les optimisations de stockage qui respectent ces contrats. Justifier toute nouvelle couche par un besoin actuel. Si une contrainte bloque une optimisation mesurée, décrire le compromis et le test qui protégera la nouvelle décision.

## Prouver le comportement

Sélectionner les essais correspondant au changement. Utiliser des exemples minimaux dans le cœur et les parcours réels dans Vêpre.

- **Navigation** — à X = 3 et Z = −3, arriver par la venelle puis par le pont. Vérifier les cotes −2 m et +6 m et l’absence de portail vertical.
- **Édition** — fermer R3–R6, franchir le détour R3 → H3 → D et rouvrir. Rejeter une dépose qui laisse une dalle sans appui.
- **Projection** — masquer ou recréer un élément graphique et vérifier que les identifiants et raccords logiques sont inchangés.
- **Génération** — rejouer à paramètres constants, permuter l’ordre de traitement et comparer les raccords canoniques. Une variante de toiture doit préserver le tracé.
- **Performance** — mesurer en mode optimisé avant et après sur le même trajet, la même seed et la même configuration. Distinguer coût CPU, GPU et génération. Rapporter les percentiles disponibles et les limites de mesure.

Pour une revue, présenter les régressions concrètes avec leur emplacement, le cas reproductible et le test manquant. Pour une implémentation, exécuter les vérifications pertinentes de la section 3 du plan lorsque le workspace existe. Distinguer les tests hors écran des contrôles visuels. Une modification documentaire seule ne nécessite pas de créer le workspace.
