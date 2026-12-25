# STRATE

STRATE est un projet de moteur Rust pour générer et transformer des mondes 3D. Vêpre, la ville verticale de DÎME, sert de premier terrain d’essai. Bevy assure la visualisation et les interactions du prototype prévu.

## Explorer les Quais

Après avoir récupéré le dépôt, ouvrir [Vepre-Strates.html](docs/vepre/Vepre-Strates.html) dans un navigateur. Cette maquette autonome propose une visite guidée. Le code Rust reste à implémenter.

1. Choisir **Fonderie** et comparer les quatre époques sous le même angle. Repérer l’ancienne rue sous le bâtiment commun.
2. Choisir **Joueur**, puis **Les deux traverses** et **Visite**. Observer le passage de la venelle à la rue, puis à la galerie.
3. Revenir à **Quartier** et activer **Trajet** pour situer les croisements en dénivelé.

## Concevoir et vérifier le moteur

- [ADR-0001 — Architecture de STRATE](docs/adr/ADR-0001-STRATE.md) définit les responsabilités du moteur, du monde et de la sandbox, ainsi que les mesures de performance.
- [Plan V4 — Les Quais des absents](docs/vepre/plan-v4.md) décrit les parcours, la caméra, les transformations du bâti et les tests du prototype.
- [Guide d’architecture pour les agents](.claude/skills/strate-architecture/SKILL.md) aide à implémenter ou à relire un changement. Il est disponible dans Claude Code sous `/strate-architecture`.

[Licence Apache 2.0](LICENSE)
