# DÎME · Vêpre — Les Quais des absents

**V4 · Plan du prototype jouable en Rust et Bevy**

La première passe couvre P0 et P1. Le premier croisement doit être jouable dès P0 avec `cargo run`. P1 relie les itinéraires de l’îlot des Trois-Seuils et ajoute les quatre états de la fonderie. La revue visuelle de P1 précède les variantes procédurales de P2.

**Décision à prendre avec ce prototype** — Est-ce que le plaisir de se repérer, de descendre sous une route et de la retrouver plus haut existe déjà sans texture, sans mobilier et sans habitants ? La perspective doit donner envie de comprendre les passages qu’on aperçoit.

STRATE est un moteur de mondes réutilisable. Vêpre est son premier monde. Le choix du moteur de rendu final reste ouvert. L’[ADR-0001](../adr/ADR-0001-STRATE.md) définit les responsabilités et les critères de performance. Le présent plan définit les lieux et les parcours. En cas de conflit sur l’implémentation, appliquer l’ADR. Rust et Bevy servent ici à expérimenter le relief de Vêpre. Toutes les valeurs proposées sont réglables.

## 1. La scène à faire ressentir

Au premier carrefour, le joueur peut monter sur un quai ou se faufiler dans une venelle. En descendant quelques marches, il voit l’intrados d’une grande passerelle. Des appuis resserrent le passage. Il tourne deux fois, traverse une seconde fois sous une voie, puis remonte à revers des façades. Sur le quai, il comprend qu’il a rejoint le tablier qu’il voyait par-dessous. En traversant, il reconnaît sa rue huit mètres plus bas. Sur l’autre rive, une nef ouverte offre un point de repère et un second chemin de retour.

**La référence à The Ascent porte sur le rythme des déplacements en relief.** Concevoir un plan original. La rue elle-même monte, bifurque, se resserre, passe en intérieur et débouche sur du vide. Conserver des zones de repos visuel. Éviter la répétition de trois grands plateaux horizontaux reliés par un escalier chacun.

| Expérience | Traduction spatiale | Échec visible |
|---|---|---|
| Densité | Deux itinéraires et une façade profonde dans le même cadre, à des hauteurs différentes | Le sol ressemble à une arène entourée de tours |
| Labyrinthe lisible | Plusieurs chemins viables, détour court et repère retrouvé depuis un nouvel angle | Le joueur revient dans le même couloir sans reconnaître le lieu |
| Profondeur | Voir sous un tablier, suivre un appui vers le fond et retrouver le chemin inférieur | Seules les façades donnent une impression de hauteur |
| Continuité | Escaliers, pentes, seuils et rues couvertes partagent les mêmes coordonnées | Téléportation, fondu de transition ou saut brutal d’altitude |
| Crédibilité | Le regard peut suivre les appuis du tablier jusqu’au gros œuvre | Un palier flotte ou une poutre traverse une porte |

## 2. Observer la maquette 3D

Ouvrir [Vepre-Strates.html](Vepre-Strates.html) dans un navigateur moderne, en local. Le fichier fonctionne sans serveur et le prototype Rust reste autonome.

- **Quartier** montre comment les constructions se rejoignent. Glisser pour tourner, utiliser la molette ou les boutons de zoom. Observer les silhouettes en contre-plongée légère depuis le bord de l’îlot en abaissant la caméra au maximum.
- **Fonderie** cadre la rue ouest et masque certains volumes de premier plan. Choisir les états 01 à 04 successivement sans changer d’angle. Comparer les étages déposés à la travée réutilisée. Le menu **Époques** colore les apports. Les fragments recoupés apparaissent en vermillon. Les sols de visite restent clairs dans tous les états.
- **Joueur** suit une silhouette de 1,80 m. Essayer les deux traverses, la visite de la maison, les Gradins, le passage bas, la boucle du quartier et la grande passerelle. **Trajet** superpose le parcours, même derrière les obstacles. Pour juger la lisibilité, le désactiver.
- **Variante** modifie le dessin de certaines masses et des surélévations. Les tracés restent fixes afin de comparer les silhouettes. Les quatre étapes sont des états de conception déterministes, avec une histoire écrite pour la fonderie. Elles ne constituent pas une simulation de chantier. La maquette HTML utilise une visite guidée et une géométrie simplifiée. Dans Rust, rendre les chemins librement praticables et vérifier les ouvertures sur toute leur largeur.

La hiérarchie des références est la suivante. La section 5.1 fixe les raccords et les chemins. La section 5.2 fixe la logique de construction. Le HTML donne l’échelle et les intentions visuelles. En cas de conflit, conserver un gabarit jouable, puis corriger les volumes. Aucune dépendance au code de rendu HTML.

## 3. Choix techniques et démarrage

- Utiliser Rust stable, édition 2024 pour un nouveau paquet, et la branche publiée **Bevy 0.20** comme référence. Si le dépôt épingle déjà une version compatible, la conserver. Vérifier les exemples du tag correspondant avant d’employer une API. Conserver le fichier Cargo.lock de l’application.
- Sous Windows, privilégier la chaîne Rust MSVC native pour la première exécution graphique. En cas d’utilisation conjointe de WSL et de Windows, séparer les répertoires de compilation et préciser quelle cible a été testée.
- Dans un nouveau dépôt, utiliser les trois paquets décrits ci-dessous. Conserver les frontières équivalentes dans un projet existant. Aucun éditeur, moteur physique externe, import Blender, serveur ni système de streaming requis pour P0/P1. Si un contrôleur fiable existe déjà dans le dépôt, le réutiliser.
- Rendu 3D standard, matériaux mats unis, soleil oblique avec ombres, éclairage ambiant suffisant pour lire l’intrados. Partager le cube unitaire et les matériaux. Une surface inclinée pleine peut être un prisme. Pour un cube incliné, placer la face supérieure sur le segment voulu, puis décaler son centre sous cette face d’une demi-épaisseur selon la normale locale. Prévoir des joints verticaux francs aux paliers.
- Aucun décor détaillé, pluie, post-traitement spectaculaire, PNJ, simulation, armes, inventaire, son ou cinématique. Le premier lancement affiche la scène directement.

Pour un nouveau dépôt, placer le manifeste suivant à la racine. Le seul exécutable de la sandbox reste le point d’entrée par défaut.

```toml
[workspace]
members = ["crates/strate-core", "worlds/vepre", "apps/sandbox"]
default-members = ["apps/sandbox"]
resolver = "3"

[workspace.package]
version = "0.1.0"
edition = "2024"
publish = false

[workspace.dependencies]
strate-core = { path = "crates/strate-core" }
vepre = { path = "worlds/vepre" }
bevy = "0.20"
```

Dans chaque manifeste enfant, renseigner `[package]` avec le nom du tableau, `version.workspace = true`, `edition.workspace = true` et `publish.workspace = true`. Déclarer seulement les dépendances consommées dans `[dependencies]`, par exemple `strate-core.workspace = true`. La version de Bevy est une référence de départ pour le prototype.

| Emplacement | Nom Cargo | Entrée | Dépendances initiales du workspace |
|---|---|---|---|
| `crates/strate-core` | `strate-core` | `src/lib.rs` | Aucune |
| `worlds/vepre` | `vepre` | `src/lib.rs` | `strate-core` |
| `apps/sandbox` | `strate-sandbox` | `src/main.rs` | `strate-core`, `vepre`, `bevy` |

Commandes P0–P1 depuis la racine. Ne pas attendre le banc de mesure pour afficher le premier croisement.

```sh
cargo run
cargo test -p strate-core -p vepre
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo run --release
```

En P2 seulement, ajouter les arguments de génération et les tester avec les deux commandes suivantes.

```sh
cargo run -- --seed 42 --layout reference
cargo run -- --seed 42 --layout dense
```

## 4. Contrat de caméra et d’échelle

| Paramètre | Valeur initiale |
|---|---|
| Espace | Main droite, Y vertical, plan XZ, 1 unité = 1 m |
| Caméra joueur | Perspective, 45° d’azimut, 40° sous l’horizontale, champ vertical de 28° |
| Héros | Silhouette simple de 1,80 m, rayon de déplacement 0,35 m, origine aux pieds |
| Cible | Milieu du corps, décalage vertical de 0,90 m |
| Distance | Environ 30,7 m pour une silhouette verticale 3D proche de 9 % de l’écran |
| Vitesse | 4,3 m/s, marche lente à 2 m/s avec Maj |
| Vide | Fond de référence à −48 m, masses lointaines à des profondeurs différentes |

Le recul initial vaut approximativement `1.8 × cos(40°) / (2 × tan(14°) × 0.09)`. Projeter les pieds et la tête à l’écran et corriger le **recul** si nécessaire. Pour un futur sprite orienté face caméra, refaire cette mesure. Tester à 16:9 et 16:10. Conserver la perspective légère.

- Positionner la caméra du côté +X, +Z. Conserver son orientation en mode jeu. Projeter ses axes avant et droite sur XZ, les normaliser, puis normaliser l’entrée diagonale. Gérer les touches physiques WASD, correspondant à ZQSD sur un clavier français, et les flèches.
- Amortir le suivi avec une constante de temps indépendante des FPS, environ 0,12 s au départ. Utiliser la hauteur continue de la pente sous les marches. Ne jamais adoucir les collisions elles-mêmes à travers un plafond.
- Une caméra d’inspection libre est accessible séparément. F1 revient exactement au cadrage joueur. Le mode inspection ne déplace jamais le héros. Sauvegarder la dernière position valide pour le retour.

## 5. Géométrie reproductible à construire

Toutes les positions sont des **centres de surfaces praticables** en mètres dans l’ordre `[x, y, z]`. L’altitude désigne la face supérieure. Le premier prototype tient dans un secteur d’environ 80 m de côté. Le fond et les silhouettes peuvent déborder.

| Point | Coordonnées | Volume et fonction |
|---|---|---|
| A | [22, 0, 22] | Parvis bas de 12 × 12 m. Départ vers la rue, la maison et la venelle |
| B | [−22, 6, 22] | Palier ouest de 12 × 12 m. Accès à la grande passerelle |
| C | [−22, 12, −22] | Nef de 12 × 12 m. Quatre piliers et plafond à 8 m |
| D | [22, 6, −22] | Palier est de 12 × 12 m. Jonction entre venelle, rampe et passerelle |
| Beffroi | [−33, 0, −32] | Tour proche de C, silhouette ouverte au sommet, repère vertical jusqu’à +40 m |

Les polylignes suivantes définissent les axes. Les lettres réfèrent aux points du tableau. Découper les segments aux bords des paliers. Les tronçons de montée utilisent la distance horizontale **restante** après ces découpes.

```text
Venelle basse · largeur 3 m
A → [12,0,12] → [12,0,5] → [3,-2,5] → [3,-2,-10]
  → [12,-2,-10] → [12,-2,-26] → [4,0,-26] → [4,2,-33]
  → [22,6,-33] → D

Grande passerelle · largeur 3,8 m
B → D

Boucle extérieure · largeur 3,6 à 4 m
A → [10,0,22] → [10,2,30] → [1,2,30] → [1,4,22] → B
B → [-22,6,12] → [-26,6,12] → [-26,9,-2] → [-22,9,-2] → C
C → [-12,12,-22] → [12,6,-22] → D
D → [22,6,-12] → [22,3,0] → [22,0,12] → A
```

**Premier croisement** — à X = 3, Z = −3, le sol bas est à −2 m, le tablier à +6 m. L’écart de 8 m inclut l’épaisseur du tablier et le treillis. La circulation doit rester libre sous la structure. Aucun lien vertical entre les deux surfaces à cet endroit.

**Second croisement** — à X = 12, Z = −22, le passage bas reste à −2 m sous le départ de la rampe à +6 m. Ne pas amorcer la remontée avant d’avoir dégagé les poutres. Les deux ponts donnent sur la même voie basse depuis des directions différentes.

### Assemblage

1. Créer d’abord les paliers horizontaux aux coins, de côté égal à la largeur du chemin sauf aux quatre places. Couper les tronçons à leur intersection réelle avec le contour de ces places. Pour une diagonale, calculer l’intersection du ruban avec le polygone. Traiter les pointes restantes par un raccord triangulé. Ne pas laisser de faces coplanaires superposées.
2. Réserver l’enveloppe libre de chaque trajet avant de placer les masses. Viser 2,6 m de hauteur libre minimale sur les itinéraires et 2,2 m de largeur libre en venelle. Pour le jeu, ces chiffres sont des gabarits de conception. Valider aussi les angles du corps dans les virages.
3. Préférer une pente pour une inclinaison douce, un escalier pour les autres montées. Viser 0,16 à 0,18 m de hauteur de marche et au moins 0,28 m de giron. Si le recul manque, allonger la volée ou créer un retour avec palier. Pour un escalier, prendre par exemple `n = ceil(abs(dy) / 0.18)`, puis répartir exactement le dénivelé. La collision suit une pente continue.
   - Conserver le retour à Z = −33. Les deux demi-paliers de 1,5 m laissent 4 m utiles pour franchir les 2 m de dénivelé en 12 marches.
4. Dimensionner visuellement le tablier et les appuis. Les dalles ordinaires font environ 0,45 à 0,75 m. Sur la grande portée, ajouter deux treillis latéraux de 3 à 4 m de profondeur, contreventés et assis sur des culées aux extrémités. Relier les culées à de gros noyaux verticaux. Les marches et les paliers secondaires reposent sur consoles ou piles. Garder le centre du puits ouvert.
5. Placer un portique autour de [12, 0, 9], puis un passage couvert dans la nef. Conserver deux vrais seuils et un volume vide sous chaque couverture. Une façade percée se construit avec des jambages et un linteau, sans mur plein invisible.
6. Ajouter les masses du quartier autour des vides. En bas, utiliser des travées serrées, des surplombs et des retraits. En montant, espacer progressivement les volumes et augmenter la profondeur des terrasses. Faire traverser plusieurs altitudes à certains noyaux. Éviter tout changement uniforme à une cote donnée.

Ces vérifications mesurent la cohérence spatiale et la plausibilité visuelle des appuis. Elles ne constituent pas un calcul de résistance des matériaux.

### 5.1 · Îlot des Trois-Seuils — priorité de P1

**L’unité de conception est le trajet à travers un îlot habité.** Une arcade donne sur une rue, une cour distribue des cages d’escalier, un palier intérieur ressort sur une terrasse publique. Le joueur peut changer d’itinéraire en cours de route. Les bâtiments s’appuient les uns sur les autres, partagent des murs et intègrent les circulations dans leurs volumes. Conserver une grande traversée du vide comme moment exceptionnel.

Commencer P1 par le secteur A–D. Pour le tester, isoler temporairement cette partie du quartier, sans détour possible par B ou C. Conserver la grande passerelle en surplomb de la venelle pour voir l’étage supérieur. Le tableau ci-dessous contient tous les raccords nécessaires.

| A → D | Entrée perceptible depuis le parvis | Expérience en chemin | Arrivée sur D |
|---|---|---|---|
| Rue des Gradins | Emmarchement large entre deux socles | Montée directe en deux volées, place intermédiaire à +3 m, vues sur la ville | De face par le grand escalier |
| Maison des Guichets | Porte en retrait dans une façade, sur le côté du parvis | Hall traversant, escalier intérieur, galerie ouverte sur la rue, cour, deuxième cage | Par une loggia latérale à +6 m |
| Passage des Pompes | Rampe de livraison oblique et plus étroite | Venelle à −2 m, deux passages sous des voies, remontée à revers des façades | À l’arrière du quai, par une cour de livraison |

Les trois sorties sont ouvertes dès P1. Une partie de la rue peut être couverte par un encorbellement. La venelle longe des soubassements pleins et traverse un local de service évidé. La maison forme une masse habitée continue autour de sa cour. Ouvrir de vraies baies vers les deux autres itinéraires. Une bande de sol seule ne suffit pas à la faire percevoir comme un intérieur.

#### Implantation des chemins et des traverses

Utiliser ces coordonnées en complément des axes de la section 5. Les coordonnées désignent les centres des paliers. Conserver la venelle avec son retour corrigé à Z = −33. Pour que les parcours soient raccordés, placer explicitement les nœuds de liaison dans les surfaces concernées.

```text
Rue des Gradins · remplace le tronçon A–D de la maquette initiale
A → R0 [22,0,12] → R3 [22,3,0] → R6 [22,6,-12] → D

Maison des Guichets · est du parvis
A → H0 [33,0,22] → [33,0,11] → [39,0,11] → [39,3,0]
  → H3 [33,3,0] → [33,3,-11] → [39,3,-11] → [39,6,-22] → D

Passage des Pompes · nœuds ajoutés sur la venelle
A → V0 [12,0,12] → [12,0,5] → [3,-2,5] → [3,-2,-10]
  → [12,-2,-10] → [12,-2,-26] → [4,0,-26] → [4,2,-33]
  → [22,6,-33] → D

T0 · V0 ↔ R0 · porche sous un bâtiment, 10 m de long, sol à 0 m
T3 · R3 ↔ H3 · galerie marchande couverte, 11 m de long, sol à +3 m
```

- **T0** donne une seconde sortie au début de la venelle. Remplacer tout obstacle ou ancien pilier à cet emplacement par deux jambages décalés. Depuis le porche on doit distinguer le départ des marches au loin.
- **T3** ouvre le palier médian de la rue directement sur la maison. Prévoir un seuil dans le mur à X = 28, une largeur utile de 2,4 m et une vue plongeante sur la rue. Pouvoir entrer à mi-hauteur, puis quitter la maison par le haut ou par le bas.
- Depuis A, essayer **V0 → T0 → R0 → R3 → T3 → H3 → D**. Ce seul trajet fait vivre les trois ambiances sans revenir au départ. En sens inverse, la vue vers le porche doit permettre d’anticiper la descente.
- Les croisements à [3,−2,−3] et [12,−2,−22] restent sans connexion verticale. Une proximité en projection ne crée aucune porte.
- La maison occupe environ X = 28 à 44, Z = −27 à +27. Deux corps mitoyens s’articulent autour d’une cour ouverte. Donner une profondeur aux murs, réserver les cages d’escalier et découper les plafonds par travée pour la caméra. Déplacer les anciennes masses d’arrière-plan à l’est si elles empiètent sur ce volume. Dans le prototype, les salles et les cours sont vides.
- Pour chaque palier de la rue, réserver 4 × 4 m. Entre R0 et R3, puis entre R3 et R6, les 8 m horizontaux libres permettent 17 marches montant de 3 m au total, avec un palier de repos si nécessaire. Pour la maison, réserver des paliers de 3 × 3 m et deux volées de 3 m. Les portes restent à niveau. Un portail jouable est un segment de largeur positive, jamais le seul point commun entre deux polygones.

#### Contrat d’interconnexion

Pour les tests de l’îlot, réduire les suites de tronçons sans embranchement en arêtes. Conserver A, D, V0, R0, R3 et H3. Le graphe simplifié contient six sommets et neuf arêtes bidirectionnelles. Son nombre de cycles indépendants vaut 9 − 6 + 1 = 4. Ce calcul ne concerne que l’îlot isolé.

1. Prouver l’existence de trois itinéraires A–D sans sommet intermédiaire commun. Chacun doit fonctionner seul en fermant les deux autres familles d’accès ainsi que les traverses. Un bout de trottoir partagé ne compte pas comme un second itinéraire.
2. Fermer puis restaurer chaque arête à tour de rôle. Les six nœuds doivent rester reliés. Couper les deux traverses ensemble doit conserver les trois trajets de base. Avec les traverses ouvertes, couper la rue entre R3 et R6 et vérifier qu’on rejoint D par H3 sans redescendre.
3. Vérifier en déplacement réel les largeurs, les raccords et les tournants. Les portes de diagnostic doivent fermer à la fois le passage visuel, les collisions et la liaison logique. Une fermeture en cours de traversée ne doit pas coincer le joueur. Pour le premier test, la déclencher depuis A.
4. Filtrer les liens par capacités avant de chercher un chemin. P1 utilise uniquement la marche. En P2, le générateur peut ajouter un escalier de secours, un toit traversant, une échelle, un monte-charge ou une grille déverrouillable depuis l’autre côté. Un saut à sens unique ne garantit jamais le retour. Garder une route de sortie praticable lorsque le monte-charge est indisponible.
5. Réserver ces exigences à l’îlot témoin et aux grands nœuds urbains. Ailleurs, alterner immeubles traversants, petites impasses, cours confidentielles et voies à sens unique. La répétition du même triangle de rues dans chaque bloc rendrait la ville prévisible.

### 5.2 · La Fonderie des Quais — bâtir sur les vestiges

**Le caractère organique doit se lire dans la coupe autant que sur la silhouette.** Une nouvelle construction doit rendre visible ce qu’elle récupère, condamne ou traverse. Prendre pour témoin la rue qui monte de B vers C. À l’échelle du quartier, conserver une rue visible sous une masse construite par-dessus deux ateliers. À hauteur du personnage, voir ses culées de part et d’autre et sentir la baisse de lumière sous l’édifice.

#### Quatre états d’un site fixe à réaliser en P1

| État | Opération de géométrie | Preuve à l’écran |
|---|---|---|
| 01 · Origines | Deux ateliers fondés sur des murs épais, aux largeurs de travées et hauteurs différentes. Trois gaines côté ouest et un réservoir arrondi sur l’autre rive | La rue longe deux façades extérieures distinctes. On distingue le ciel en les séparant |
| 02 · Fusion | Installer des culées sur les deux noyaux, franchir la rue avec deux treillis, bâtir trois niveaux communs puis un dernier étage en retrait. Percer les anciens murs entre les volumes qui communiquent | L’ancienne rue devient couverte. Les deux ateliers partagent un même corps habité en hauteur. Retrouver les anciens murs dans la coupe |
| 03 · Démolition | Déposer l’étage sommital et la façade avant. Retirer des fractions différentes de chaque plancher du corps commun. Conserver le mur de fond, les travées saines et des amorces de piliers encore ancrées | La rue reçoit à nouveau de la lumière. Une échancrure traverse trois niveaux. Des dalles incomplètes montrent l’ancienne profondeur du bâtiment |
| 04 · Reprises | Recharger l’ancien noyau ouest avec un volume décentré, poser des logements sur l’autre rive et reprendre les décalages de façade par des consoles. Laisser une partie de la brèche ouverte | Depuis la place, lire deux couronnements inégaux. Depuis la rue, reconnaître des parties de façade autrefois extérieures et les attaches de l’extension |

**Repères locaux du témoin** — mêmes axes que la section 5. Rue vers X = −22, entre Z = −16 et −5. Atelier ouest centré vers [−33, 0, −9], atelier opposé vers [−13, 0, −10]. Conserver les volumes vides de la rue et de la nef. Le bas des treillis est vers +17,4 m. La première dalle commune est à +22,2 m. Les trois travées superposées culminent à +34,2 m. Les ajouts les plus hauts avoisinent +45 m. Une oblique de 6 à 11° sur une reprise suffit si la parcelle se décale réellement. Ne pas tourner arbitrairement chaque étage.

**Ordre de fabrication** — d’abord deux ateliers distincts et une rue. Ensuite une extension volumétrique commune. Puis une soustraction réelle de travées. Enfin une reprise incomplète. Les escaliers, le sol bas, les raccords et les vues de contrôle restent fixes. La visite P1 traverse les espaces publics sous et autour de la fonderie. L’aménagement exhaustif de ses étages est hors de cette passe. Conserver les hauteurs utiles et les réserves de circulation pour la suite.

#### Données et génération

En P1, réaliser les quatre états avec des opérations écrites à la main. Utiliser des primitives simples rendues par le même système que les sols. Éviter de coder quatre scènes indépendantes. En P2 seulement, sélectionner des opérations admissibles à partir d’une seed.

| Élément | Information à conserver |
|---|---|
| Parcelle et travée | Empreinte, orientation, largeur, cote de base, réserves de circulation |
| Partie bâtie | Identifiant stable, propriétaire d’origine, époque de création, rôle, forme, appuis |
| Intervention | Opération, pièces sources, pièces ajoutées ou retirées, date logique, raccords créés ou condamnés |
| Groupe après fusion | Noyaux reliés, surfaces de contact, ouvertures et usages communs. Préserver la provenance des pièces |
| Réserve vide | Gabarit de marche, cour, puits, accès au ciel, vue sur un repère. Indiquer quelles opérations peuvent l’occuper |

Approche géométrique proposée pour Rust. Décrire les murs, dalles, poutres et travées en repères locaux. Pour une démolition rectangulaire, partitionner la pièce aux plans de coupe et conserver les morceaux voulus. Créer les chants visibles, retirer les collisions et les liens de circulation disparus. Éviter un moteur de booléens 3D général au premier essai. Pour les ajouts obliques, employer des boîtes orientées et vérifier les contacts avec les pièces réelles. Deux volumes dont les boîtes englobantes se touchent peuvent rester séparés.

Une fusion possède une surface de plancher commune, une paroi effectivement ouverte et deux ancrages. Une poutre entre deux tours ne suffit pas à constituer une fusion. Lors d’une reprise, affecter chaque appui à un élément conservé. Si la construction déborde, matérialiser une ferme, une console ou une poutre de transfert. Laisser une trace fonctionnelle, comme une ancienne baie devenue accès intérieur ou une cour partiellement surplombée.

#### Variante procédurale P2

1. Générer les percées du quartier et réserver leurs volumes avant le bâti. Choisir des groupes de parcelles contiguës, des angles de rue, des murs en mitoyenneté et quelques vides durables.
2. Choisir une histoire par groupe. Varier entre une halle divisée en logements, deux ateliers réunis au-dessus d’une voie, un silo repris par une galerie, un bâtiment amputé dont seule une aile a été rebâtie et un édifice resté intact. Laisser des façades et des masses calmes.
3. Chaque opération lit l’état précédent. Déterminer les pièces candidates en fonction des contacts, de la largeur de travée et des accès disponibles. Choisir l’opération avec une seed dérivée du lieu, de l’époque et de la nature du choix. Ne pas faire dépendre la rue voisine du nombre de tirages d’un chantier.
4. Appliquer sur une copie locale et retester les chemins, les ouvertures, les appuis et les volumes réservés. Si l’opération détruit un accès indispensable ou laisse des pièces suspendues, corriger ou abandonner cette intervention. Journaliser le motif.
5. Favoriser les variations de silhouette, de profondeur et d’histoire. Mesurer aussi la répétition de motifs de façade et des profils d’étages. Une série de tours couronnées du même petit bloc de toit avec des tailles différentes doit ressortir comme répétitive.

#### Recette supplémentaire de P1

- Affecter les touches 7, 8, 9 et 0 aux quatre états en mode inspection. Conserver la caméra, le zoom et la seed. Ajouter une coloration par époque et un mode de coupe dédié à la fonderie. Dans le prototype, conserver le joueur sur une surface commune aux états ou le remettre sur B si sa surface disparaît.
- Comparer 02 et 03. Des pièces et des collisions doivent réellement disparaître. Comparer 01 et 04. Les gaines et le réservoir restent reconnaissables. La reprise conserve au moins un vide de démolition.
- Construire le graphe orienté des supports. Chaque groupe doit rejoindre une fondation par des contacts crédibles. Tester une console décalée de 15 cm qui ne touche plus le mur et un anneau de pièces sans fondation. Refuser les deux. Ce contrôle géométrique ne modélise ni charges ni résistance.
- Parcourir sous l’aile commune dans les deux sens et vérifier les six cheminements repères. Aucun pilier dans la venelle, aucun décrochement de plafond à hauteur de tête. Tester aussi les bords des passages et les angles.
- Placer la caméra au même endroit dans les quatre états, puis effectuer le test en matériaux gris unis sans légende. Un observateur doit pouvoir désigner le volume ajouté, l’étage manquant et l’ancienne rue qui passe sous les deux bâtiments. Si seul le code couleur le révèle, retravailler la coupe.

## 6. Implémentation par passes

### P0 · Rendre le premier croisement explorable immédiatement

Construire uniquement A, la partie de la venelle allant jusqu’au premier coude après le pont, B, D et leur passerelle. Ajouter une masse sous chaque extrémité et une paroi lointaine pour matérialiser le vide. Le jeu démarre à pied sur A. Une touche de diagnostic peut placer le personnage sur B pour voir la même scène depuis le haut. Retirer tout besoin de cette touche dès P1.

**Mouvement minimal fiable**

- Représenter chaque sol par un polygone convexe en XZ, une fonction de hauteur et un identifiant. Un plan incliné suffit pour les trajectoires droites. Pour une pente entre les points `a` et `b`, utiliser le paramètre de projection sur le segment horizontal pour interpoler Y.
- Conserver l’identifiant du sol actuel. Créer des portails entre deux bords contigus marchables, avec largeur, normale et cotes aux extrémités. Le passage sur un autre sol est permis exclusivement au franchissement de leur ouverture commune, avec tolérance de raccord de 2 cm. Les côtés restants sont des limites bloquantes.
- Balayer le déplacement du disque du joueur sur XZ, ou sous-diviser chaque pas en incréments de 0,10 m maximum. Les bords physiques tiennent compte du rayon. Laisser libre la jonction d’un portail et rétrécir son ouverture uniquement aux jambages. Gérer les deux côtés d’un escalier. Faire glisser le joueur le long des parois. Empêcher les sorties dans le vide pendant cette étude.
- Sélectionner la hauteur depuis la surface actuelle après résolution. **Ne jamais prendre le sol le plus haut du même XZ.** Éviter les sauts de niveau à la verticale d’un pont. Utiliser les mêmes données pour la géométrie visible, les collisions et le débogage.
- Afficher discrètement hauteur, nom du sol actif et mode de caméra. Prévoir un retour au départ.

**Critère de sortie** — marcher sous la passerelle, s’arrêter à son aplomb, revenir sur ses pas puis traverser au-dessus. La caméra ne tourne pas et le niveau actif reste correct.

### P1 · Relier les trajets et évaluer le jeu en relief

Réaliser d’abord la section 5.1 en isolant l’îlot, puis reconnecter B et C, construire la fonderie de la section 5.2 et compléter la scène de la section 5. Rendre chaque chemin praticable dans les deux sens. Prévoir trois accès de nature différente depuis A et trois sorties lisibles à D. Ne pas imposer de déplacement sur rail. Le raccourci B–D doit réellement raccourcir la marche entre ses deux extrémités.

**Traiter les occultations au plus tôt**

1. Découper les grandes couvertures, façades et ponts en tronçons masquables de quelques mètres. Chaque tronçon garde sa géométrie de collision, son rôle et son identifiant.
2. Tester les segments allant de la caméra aux pieds, au torse et à la tête, puis à un point du chemin environ 1,5 m devant le personnage. Tester en espace local des boîtes orientées lorsque la pièce est oblique. Utiliser la visibilité calculée avant masquage afin d’éviter la boucle disparition/réapparition.
3. Cacher seulement les éléments qui obstruent la vue et jamais le sol actif. Préserver les bords lointains d’une passerelle, les piliers latéraux et l’ombre au sol lorsque c’est possible. En P0, un masquage binaire suffit. En P1, ajouter une courte hystérésis au retour, puis une transition douce si elle reste lisible.
4. Si le héros reste masqué, afficher un repère de secours et consigner le lieu. Le repère signale un défaut à corriger. Prévoir un interrupteur de masquage pour inspecter les erreurs en vue joueur.

**Commandes proposées**

| Entrée | Action |
|---|---|
| WASD physiques ou flèches | Marcher librement par rapport à l’écran |
| Maj | Ralentir pour juger un seuil |
| F1 / F2 | Vue joueur / inspection orbitale avec zoom |
| F3 | Alterner gris, structure, surfaces et portails |
| F4 | Activer ou couper le masquage des obstacles |
| F6 | Depuis A, simuler la coupure de la montée R3–R6 ou la rétablir |
| F5 | Afficher ou masquer le tracé et les identifiants |
| 1 à 4 | Rejoindre A, B, C ou D en diagnostic uniquement |
| 7, 8, 9, 0 | Inspection de la fonderie, états 01 à 04 |
| Retour arrière | Rétablir A et la caméra initiale |
| N / P en P2 | Variante suivante / précédente, numéro visible |

En gris, garder les sols légèrement plus clairs que les façades, les dessous plus sombres et le héros orange ou ivoire bien contrasté. En mode structure, distinguer appuis, portées, sols et volumes voisins. L’évaluation se fait d’abord en gris, sans ligne de trajet.

**Livrable P1** — code, commandes fonctionnelles, tests, mini README, limites connues et si possible quatre vues réelles prises depuis la caméra de jeu. Ajouter le premier relevé de performance de l’ADR, section 8, dans la limite de l’environnement disponible. Le premier retour utilisateur porte sur la pente, les choix de chemin et les occultations. Ne lancer P2 qu’après cette revue.

### P2 · Produire un vrai labyrinthe urbain en relief

Après la revue de P1, conserver le plan de référence et ses tests. Permettre de basculer sans recompilation entre la référence et une variante dense. La seed doit influencer les chemins eux-mêmes. Appliquer les règles de la section 5.2 et vérifier la connectivité 3D, l’encombrement et les occultations sur des scènes reproductibles.

Travailler d’abord sur deux ou trois îlots. Utiliser un graphe de surfaces et de liens orientés dans l’espace, avec des règles locales. Chaque modification est bornée et réversible.

1. **Fixer les repères.** Garder A, B, C, D, la grande passerelle et le premier croisement. Réserver les axes de vue importants et le vide. Produire une variante à densité constante avant de faire varier plusieurs paramètres.
2. **Changer les chemins.** Choisir une longue rampe et la remplacer par une succession de volées, d’un palier intermédiaire décentré, d’une galerie qui traverse un volume et d’une sortie en balcon. Garder les mêmes ports de départ et d’arrivée. Une autre variante contourne le noyau par l’extérieur.
3. **Créer une boucle locale.** Depuis la partie basse de la venelle, ouvrir une nouvelle branche vers le secteur ouest par une halle traversante. La reconnecter par un escalier en retour. Le joueur doit pouvoir ressortir à une autre altitude ou par une autre façade. Réserver un détour facultatif court vers un belvédère d’où l’on reconnaît le chemin principal.
4. **Rendre les îlots irréguliers.** Jouer sur les décrochements de 1 à 4 m, les socles communs, les consoles, les ruelles obliques, les terrasses étagées et les ponts désaxés. Éviter de déplacer chaque sommet au hasard. Les bâtiments encadrent des espaces fonctionnels. Préserver des respirations de 8 à 14 m pour contraster avec les passages resserrés.
5. **Mélanger les strates.** Échantillonner une influence continue en 3D à partir de la hauteur, du voisinage des noyaux et de la proximité du vide. Moduler progressivement largeur, entraxe des travées, retrait et couverture. Une même structure peut porter un soubassement massif et une galerie plus récente.
6. **Valider puis matérialiser.** Rejeter une modification si elle coupe une route, compromet une ouverture, supprime tous les points de vue ou place un appui dans le gabarit d’une voie inférieure. Après quelques tentatives bornées, conserver le dernier état valide et signaler le repli. Ne jamais présenter la référence répétée comme une réussite procédurale.
7. **Rendre les comparaisons utiles.** Dériver les choix de la seed, de l’identifiant stable du lieu, de la version et du type de décision. Séparer les tirages de la topologie, de la forme et des volumes secondaires. Changer les toits ne doit pas déplacer un escalier. Conserver la seed et les paramètres des cas défaillants.

**Cibles d’exploration pour la variante dense** — comparer au moins trois trajets réellement distincts entre A et D, deux croisements sans connexion, une traversée intérieure et une boucle locale supplémentaire. Chercher plusieurs changements de cote perceptibles sur une promenade de 60 à 90 secondes. Ne pas remplir chaque mètre de marches. Un point haut calme doit permettre de recomposer mentalement le quartier.

### P3 · Étendre seulement après validation du quartier

Créer deux secteurs adjacents avec des raccords de rues, d’étages et de passerelles partagés. Une structure qui traverse la frontière a un propriétaire logique unique et des points d’ancrage communs. Générer d’abord gauche puis droite, puis inverser l’ordre et comparer les raccords. Après cette preuve, expérimenter chargement anticipé et déchargement. Mesurer les temps CPU de génération, de création des maillages et d’apparition des entités séparément. Reporter la ville entière, les intérieurs exhaustifs et les habitants.

## 7. Organisation Rust suggérée

| Paquet | Modules possibles | Responsabilité |
|---|---|---|
| `strate-core` | `geometry`, `topology`, `walk`, `building` | Surfaces, gabarits, portails, opérations génériques de construction, résolution d’un mouvement et validations réutilisables |
| `vepre` | `quais`, `trois_seuils`, `fonderie` | Coordonnées, identifiants des lieux, interventions historiques et tests de parcours. Ajouter les variantes générées à partir de P2 |
| `strate-sandbox` | `main`, `scene`, `camera`, `controls`, `diagnostics` | Composition de l’application, entités, caméra, masquage, mesures et adaptation des entrées au déplacement |

Conserver les invariants de l’ADR. Adapter le découpage des modules à la taille du code réel. Le noyau peut calculer le franchissement à partir d’un état local emprunté. Bevy peut détenir la pose active du joueur et la mettre à jour directement. Ne pas créer de protocole de commande par pas.

Privilégier des fonctions simples. Une surface contient un identifiant, un contour XZ, un plan de hauteur et des ouvertures. Un élément bâti contient une forme, une transformation, un rôle et les identifiants de ses appuis. Une liaison décrit deux bords et leur intervalle commun. Réutiliser ces descriptions pour afficher les erreurs directement sur la scène. Les identifiants persistants ne dépendent pas des identifiants temporaires d’entité Bevy.

## 8. Recette et critères de décision

### Tests automatiques à livrer

- Exécuter le contrat de la section 5.1 sur le seul îlot A–D avant d’ajouter les détours par B et C. Consigner, pour chaque porte bloquée, le trajet de secours effectivement parcouru.
- Au premier croisement, conserver −2 m en venant de la venelle et +6 m en venant de B ou D. Les deux surfaces occupent le même XZ et n’ont aucun portail commun. Répéter avec le second croisement.
- Parcourir réellement les ouvertures dans les deux sens avec le contrôleur. Vérifier la continuité sur les bords des pentes et la possibilité de tourner. Une recherche de chemin sur le graphe seule peut ignorer une poutre qui bloque le passage.
- Tester les bords de chaque route avec un gabarit de corps complet, y compris les virages, les jambages et les dessous de marche. Refuser les volumes pleins à l’intérieur du gabarit. Tester un grand pas de temps et une entrée diagonale.
- Pour chaque dalle, vérifier la présence d’un chemin d’appuis avec contacts géométriques jusqu’à une fondation ou une paroi ancrée. Inclure un cas invalide avec un palier flottant, un autre avec un pilier dans la venelle. Un cycle d’appuis sans ancrage doit échouer.
- Vérifier le retour depuis la caméra libre, la non-occultation du sol actif et le recadrage de la silhouette. Tester spécifiquement le passage de la caméra derrière une poutre oblique.
- En P2, rejouer les seeds 0 à 99 sans fenêtre, mesurer les replis et comparer les signatures de tracés. À paramètres identiques, retrouver les mêmes surfaces triées et les mêmes raccords. Vérifier que plusieurs topologies sont réellement produites.

### Essai des interconnexions

Depuis A, emprunter le porche T0 puis la galerie T3. Revenir depuis D par la ruelle de service. Fermer la montée haute de la rue avec F6 et chercher l’accès latéral à la maison sans activer le tracé. Si la porte est invisible, corriger la vue et le retrait de façade. Si tout se résout en suivant la rue principale, vérifier la fermeture réelle et les chemins qui contourneraient la porte.

### Visite manuelle de cinq minutes

| Temps | Action sans aide de navigation | Observation recherchée |
|---|---|---|
| 0–1 min | Depuis A, choisir instinctivement une sortie et descendre dans la venelle | Voir l’entrée du passage et distinguer le sol inférieur |
| 1–2 min | Passer sous le pont, s’arrêter puis repartir en sens inverse | Le corps et le prochain virage restent visibles, le pont conserve de la présence |
| 2–3 min | Remonter jusqu’à D, puis traverser vers B | Reconnaître la venelle sous ses pieds et la destination d’en face |
| 3–4 min | Atteindre C, franchir la nef et revenir par l’autre rive | Se repérer grâce à la silhouette du beffroi et aux différences de hauteur |
| 4–5 min | Inspecter la même scène de profil, puis revenir à pied | Comprendre qui porte chaque passerelle et identifier les volumes sans fonction |

**Si le quartier paraît plat**, modifier le parcours réel, notamment l’emplacement des paliers et la durée passée sur une même cote. **S’il paraît confus**, ouvrir une vue vers un repère sur une seule bifurcation à la fois. **Si la caméra efface tout le quartier**, déplacer la passerelle ou raccourcir la couverture avant d’ajouter des règles de transparence. **Si toutes les variantes se ressemblent**, comparer leurs embranchements, leurs coupes et la succession des montées. Les différences de hauteur des tours peuvent masquer des parcours identiques.

### Références techniques

- [Bevy 0.20, annonce et fonctionnalités](https://bevy.org/news/bevy-0-20/)
- [API Bevy 0.20.0](https://docs.rs/bevy/0.20.0/bevy/)
- [Installation et prérequis](https://bevy.org/learn/quick-start/getting-started/setup/)
- [Primitives de rendu 3D](https://bevy.org/examples/3d-rendering/3d-shapes/)
- [Caméra d’inspection orbitale](https://bevy.org/examples/camera/pan-orbit-camera-cad/)
