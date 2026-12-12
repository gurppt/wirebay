# Reprise de Wirebay — du diagnostic au studio physique

## Présentation matérielle — reprise après `03c9a0d`

Le brief de présentation remplace l'organisation en blocs de graphe.
Le canvas et les aperçus utilisent des panneaux colorés, avec titre en
haut et prises internes. Les prises ordinaires suivent l'ordre de la
définition sur des rangées à pas fixe, sans séparation graphique par rôle.
Les pédales gardent leurs sorties à gauche et entrées à droite. Les baies
gardent les colonnes physiques en miroir en Rear, les modes et les deux
affectations indépendantes. Les courbes, les rubans et le pointage utilisent
les mêmes ancrages que le dessin. Le pivot du bloc et les empilements de
compteurs de câbles au niveau des jacks sont retirés.

Les panneaux libres et rangés ont la même position et les mêmes dimensions
en Front et Rear, même sur une face sans prise. Pour un ancien fichier,
le placement Rear fait foi ; la position Front reste la référence des
sources historiques qui n'avaient pas de placement Rear. Les racks
recalculent la hauteur de leurs étages à partir des panneaux. Le format
v10 porte la hauteur en U facultative ; la fixture reprend cette valeur
de Lab. Les IDs, câbles et modes électriques ne migrent pas. Un ancien
fichier enregistré en Front garde sa caméra : au chargement elle suit le
panneau le plus proche lorsque le placement partagé remplace l'ancien
emplacement Front. Un cordon visible au-dessus d'un panneau reste la cible
du clic ; les prises gardent la priorité.

Restent ouverts : réglage du mou, lisibilité du regroupement ×N et du
dédoublonnage, commande directe des sources et recette exhaustive des
interactions. Les deux faces sont désormais choisies indépendamment dans
Split (voir le lot ci-dessous).

## Split : deux faces indépendantes — après `88c0bff`

Chaque panneau du Split porte sa propre face et sa propre caméra. La barre
REAR/FRONT agit sur le panneau actif sans refermer le Split ; `Vue > Split`
referme et rattache la caméra du panneau actif à sa face. Les deux panneaux
peuvent afficher Rear/Rear, Front/Front, Rear/Front ou Front/Rear, garder
des zooms et des pans différents, et un glisser de fiche traverse les deux
panneaux même lorsque la face est identique. Le survol et le clic utilisent
la face du panneau sous le pointeur. Relâcher une fiche occupée dans le vide
de l'autre face annule le débranchement ; seul le vide de la face d'origine
retire le câble.

- Persistance v11 : `pane_faces` et `active_pane` facultatifs ; un projet v10
  sans ces champs reprend l'ancienne affectation Rear/Front et la face
  enregistrée. Fermer le Split conserve la caméra du panneau actif.
- La fixture native passe en v11 et ouvre ses 26 relations d'appareils pour
  montrer les 125 cordons individuels ; empreinte
  `f691b74f7b115ec37057300a46755ce328de4ba5a269825d8699b8ecc72f257f`.
- Tests : 43 métier et 84 binaires réussis, dont aller-retour de faces et de
  caméras, Front/Front, Rear/Rear, survol du panneau inactif, câblage entre
  deux panneaux de même face et annulation du débranchement dans l'autre face.
- Contours de cordons affinés en zoom rapproché (2 px de corps, 1 px de
  contour) pour rester lisibles sur les panneaux sombres.
- Livré dans `695c2a7759208ac736d65ad6c790076e9fe6eca1`, poussé sur
  `origin/main`. Vérification sur copie Git isolée : formatage, check,
  Clippy strict, 43 tests métier, 84 tests binaires, tests métier sans
  desktop et release réussis. La fixture se vérifie dans l'arbre de travail
  car la copie isolée n'embarque pas `py_proto/`.
- Captures X11 1024 × 600 : `/tmp/opencode/wirebay-panels-v6/` ; références
  Lab : `/tmp/opencode/wirebay-lab-visual/`. La recette visuelle complète
  des dix états reste à joindre à la clôture de la refonte.

## Reprise fonctionnelle : racks

Le correctif du catalogue `4a823f8` est accepté. Le mandat de reprise suivant
annule la priorité donnée au placement libre de secours : `WB-UX-026` reste
pertinent pour les modules hors rack, mais ne conditionne plus le chantier
physique. Le nouveau conteneur utilise des étages ordonnés ; l'alignement
libre à l'intérieur d'un rack est remplacé par ce rangement. Les anciens
cadres conservent leur placement et leur sémantique à la lecture. Les
prescriptions de géométrie Manhattan (coudes, rails, réparations, ponts et
poignées orthogonales) héritées du 06 sont obsolètes pour le futur tracé
souple ; elles ne sont plus un critère du lot physique.

- `Ctrl+G` crée un rack physique depuis une sélection libre ou un rack vide
  depuis le fond. Glisser le titre déplace le rack. Glisser le corps d'un
  module vers un rack le range ; le geste inverse le sort. Une manipulation
  de rack ou de ses membres est annulable en une opération. Les câbles et
  les IDs restent en place dans le document.
- Pleine largeur par défaut, demi-largeur pour PRE-73, tiers pour MicroVerb,
  moniteurs, DI et sources, quart pour les modèles de pédale. Un plateau
  accueille plusieurs modules tant que leurs fractions tiennent. Les deux
  faces projettent la même position et les mêmes dimensions des membres ;
  une face sans prise affiche le module sans inventer de connectique.
- Format v9 pour les projets avec rack physique. L'origine et l'ordre des
  modules sont sauvegardés ; les étages sont calculés. Les anciens cadres
  (v1–v8) ne deviennent pas des racks par simple ouverture.
- Périmètre du checkpoint : racks, fractions et géométrie partagée des
  membres. Les appareils non rangés gardent pour l'instant leur présentation
  historique. Les commandes de pliage et de renommage restent disponibles.

## Reprise fonctionnelle : cordons Rear

En Rear, cliquer un lien ×N déploie les courbes plutôt que des trajets
orthogonaux. La géométrie échantillonnée est commune au dessin, au pointage,
aux labels et aux marqueurs de circulation. Les extrémités suivent les
ancrages et leur orientation ; Front et Rear partagent le contour et les
petits embouts. Les rubans ne masquent les voies que lorsqu'ils sont
effectivement dessinés.

Les guides des installations existantes restent lus, stockés sans
modification et sauvegardés avec le câble et son label. Le nouveau dessin
ignore leurs coordonnées ; aucun effet sur le câble physique. La
réparation orthogonale, l'espacement des rails, les ponts et les commandes
de poignées sont retirés. Les anciens boutons restent interprétables dans
les profils de raccourcis pour que leur lecture ne perde pas les autres
affectations. Le déplacement du label le long du dessin reste possible.

## Reprise fonctionnelle : brassage entre faces et studio Lab

- En Split, glisser une fiche entre les deux panneaux relie les vraies
  prises, quel que soit le sens du geste. Un même ID est affiché par une
  terminaison repérée dans chacun des panneaux. Pendant le drag, la couleur
  indique l'état du dépôt. Le lâcher dans le vide de l'autre panneau annule ;
  le lâcher dans sa propre vue débranche. Le repatch conserve l'ID, les fiches
  et les propriétés du câble. `F:` ou `R:` permet aussi de désigner l'autre
  face dans Connecter ; sans préfixe, la face de départ reste la valeur
  implicite.
- Le document, la simulation et l'inventaire partagent ce même cordon.
  Un cordon touchant la façade relève de l'exploitation ; une liaison
  entièrement arrière est permanente. Les presets ne prennent pas une
  prise utilisée par un câble permanent ni un ID réservé par un multipaire.
  Les voies de multipaire et les deux types de Y restent Rear.
- [Fixture native et provenance](../fixtures/WIREBAY_LAB.md) : 33 modules,
  489 prises, 125 câbles Rear, 72 modes de normalisation et six racks.
  L'application ouvre le studio en Rear ; `Fichier → Ouvrir` ou
  `wirebay --open fixtures/wirebay-lab-base.wirebay.json`.

**Recette.** En X11 réel à 1024 × 600, sur Ryzen 7 2700X, profil isolé :
la recette indépendante des racks a couvert création vide/sélection,
transfert, déplacement, renommage, undo/redo et réouverture ; les trois
cordons de la fixture n'ont changé dans aucun des 14 instantanés. Sur une
Samson en Split, drag Rear T1 → Front B2, annulation sur fond de l'autre
panneau, débranchement sur fond du panneau d'origine, undo et repatch vers
Front T4 : vérifiés par les JSON écrits. Sur le studio Lab : Rear, relation
PB3/Drawmer déployée, Front, Split et sauvegarde ; les 125 câbles sauvegardés
sont identiques à la fixture. Deux secondes observées au repos : zéro tick
CPU client et RSS de 7 120 Kio sur ce poste. Ce relevé court ne mesure ni les
réveils système ni le comportement sur eCafé.

**Reste ouvert.** En Split, les caméras sont indépendantes et le
séparateur est redimensionnable dans les deux orientations ; les panneaux
sont encore assignés à Rear et Front. Il faut découpler l'identité du
panneau et sa caméra de la face affichée pour choisir les deux faces
indépendamment. La géométrie commune est déployée pour les membres d'un
rack ; les placements libres hérités restent distincts. Restent aussi le
réglage du mou visuel, la recette des rubans et signaux en charge, les états
Lab non convertis, puis les chantiers d'édition et de simulation listés dans
le mandat. Ce checkpoint n'est pas une clôture de la refonte.

## Audit initial et correctif du catalogue

Base `16d88b47e78d10a899cbae72dd350ae08bdf8382`, branche `main`. Les commits
`63b9e1c`, `c94fb47` et `16d88b4` contiennent déjà Nouveau avec protection des
modifications, l'installation directe et la suppression collective avec undo.
Le diff de départ comporte des travaux locaux de présentation, de menus et de
traduction ; ils ne font pas partie de cette livraison.

## Lot : disponibilité de la bibliothèque

Mandat de reprise §§4, 13 et 27, Addendum 08 §2, brief 05 §§4 et 13 :
`WB-UX-203`, `WB-MET-161`, `WB-SOC-088`. Sur un document vierge en release X11
1024 × 600, un fichier local tronqué provoque un catalogue à **0 modèle**.
Le chargement `App::open_catalog` s'arrête sur le premier fichier invalide,
avant de réunir les modèles intégrés et génériques. Le lot porte sur
`src/catalog.rs` et le pied du catalogue dans `src/render/editor.rs`.
Vérifier modèle local valide, modèle invalide, modèles embarqués, diagnostic,
installation directe, annulation et conservation intégrale des fichiers.
Le placement en canvas saturé et les recettes complètes B0 restent ouverts.

## Diagnostic

| Domaine | État observé et décision |
|---|---|
| Document, historique, sauvegarde | Garder `Document`, les IDs stables, les définitions copiées dans les instances, les transactions de câblage et la persistance Rust v1–v8 avec validation et écriture atomique. Le parcours Nouveau/ajout/Suppr existe déjà ; les preuves intégrées restent à compléter. Le placement de secours pose un bloc même quand il ne tient pas ou chevauche d'autres modules. |
| Racks, faces et split | Garder les caméras, le diviseur et les cadres logiques. Rear et Front observent le même document, mais ont deux géométries séparées ; Front ne représente pas encore tous les appareils. Les cadres ne rangent pas les modules par étages fractionnaires. Le split impose Rear d'un côté et Front de l'autre. Le modèle et le repatch refusent explicitement les extrémités de faces différentes : modifier le découpage seul ne suffit pas. |
| Cordons et matrice | Garder les gestes, validations, lots ordonnés et historique communs. Front a déjà des courbes ; les trajets Rear déployés et certains rubans utilisent toujours routeur, réparation locale, espacement et caches distincts. La commande globale de masquage reste présente ; les relations ×N locales ont un usage distinct. Garder la matrice native, qui utilise déjà le même document, et reprendre sa recette de rollover, scroll et conflits. |
| Éditeur | Garder le brouillon de définition, les identifiants de ports, les séries et les relations déclaratives. Connectique et Routage restent des onglets séparés avec des chemins d'entrée et d'aperçu distincts. Le cadrage automatique de l'aperçu et les listes actuelles ne satisfont pas le mini-canvas ni les deux scrolls indépendants demandés. |
| Simulation, presets, inventaire | Garder `simulate`, les contacts Samson, les profils traversants, les deux types de Y, les assemblages physiques, les états de routes et le cache de simulation. Les tests existants couvrent notamment les combinaisons Samson, la distinction insert/distribution et les conflits de sources. Les sources sont sauvegardées dans le projet mais absentes de `PatchState` ; un rappel ne les restaure pas. Il reste à qualifier les prises au premier cran, le routage virtuel, le monitoring indépendant et le phantom. |

### Banc Wirebay Lab

Le dossier courant contient le prototype PySide6 (fenêtre, modèle, layout,
bibliothèque et générateur, huit tests), une esquisse Tkinter antérieure et des
archives historiques. `c` est une copie de l'archive 0.4 ; l'archive 0.5
diffère du `main.py` courant. `test_studio.json` contient 3 câbles. Les
sept documents de `wirebay_studio_presets/` ont chacun 33 modules, 489 ports,
6 conteneurs et 6 presets ; l'archive correspond aux fichiers dépliés. Leurs
125 liaisons permanentes sont identiques et les six scénarios ajoutent de 2 à
17 cordons de façade. Les liaisons chargées ne contiennent ni extrémité absente
ni prise doublement occupée. La base comprend notamment les trois Samson
24 paires, les deux Mackie, les convertisseurs, deux DI et deux enceintes.

À reprendre : rangement par étages, faces stables, dépôt entre viewports,
sources groupées et infrastructure séparée de l'exploitation. À traiter
comme des limites du prototype : rappel des seuls cordons, continuité
verticale du modèle Qt dirigée de Rear Top vers Rear Bottom, ADAT agrégé,
DI réciproque simplifiée, validation approximative des connecteurs et
recalcul/redessin par timer toutes les 80 ms. Les longueurs génériques de
1 m et la connectique provisoire ne sont pas un inventaire d'achat ni des
données constructeur. Le JSON Lab ne suit pas le schéma versionné Rust ;
préparer une conversion de fixture séparée avec correspondances et écarts
explicites. La copie native locale identifiée porte 6 appareils et 11
cordons ; l'ancien projet **natif** de 17 appareils/125 cordons, les fichiers
`patchbay.js`/`patchbay.html` et l'importeur Stikbay ne sont pas retrouvés dans
le workspace.

## Correctif et recette du lot

Le catalogue écarte les modèles locaux invalides individuellement, sans
écriture. Une copie valide garde sa priorité sur la clé intégrée ; une copie
invalide permet d'utiliser la référence intégrée. Le pied indique le nombre
de fichiers écartés et le premier diagnostic. Un échec de placement prend
la priorité dans ce pied. Le chemin spécial d'installation des baies est
conservé. Suppression du constructeur de catalogue vide devenu inutile ;
aucune dépendance ou version de fichier ajoutée.

Recette X11 réelle (Ryzen 7 2700X, Linux x86-64, fenêtre 1024 × 600, profil
HOME/XDG isolé) :

1. Document vierge, `Modele-invalide.json` contenant seulement `{` : le
   binaire initial affiche 0 modèle. Le binaire corrigé avec un modèle local
   supplémentaire affiche 30 modèles et le diagnostic. Échap ferme la
   bibliothèque, Placer installe le modèle local ; `/`, `Drawmer`, Entrée,
   Entrée installe le DL241. Ctrl+S puis réouverture : deux instances,
   aucun câble. SHA-256 des modèles identiques.
2. Sur le binaire construit à partir des seuls fichiers livrés, donner la
   clé `3630` à un modèle local nommé « Alesis local de recette » et tronquer
   `DL241.json`. Ouvrir la bibliothèque, cliquer la ligne du modèle local :
   son détail reste visible et l'erreur DL241 reste en pied. Rechercher
   `local de recette`, Entrée, Entrée puis Ctrl+S : la définition locale est
   installée. Ctrl+Z et Ctrl+S reviennent à zéro instance. Rechercher
   `Drawmer`, installer et enregistrer : le modèle embarqué est utilisé.
   Les deux fichiers locaux sont identiques octet pour octet.
3. Rejouer A/B/C/D sur copie, rectangle A+B, F10, Échap, Suppr, sauver,
   Ctrl+Z puis Ctrl+Maj+Z : les JSON écrits confirment C/D et leur lien
   seuls après retrait, puis restitution exacte des modules, positions et
   IDs des câbles à l'annulation, puis répétition exacte du retrait.

État : scénario de catalogue dégradé vérifié pour `WB-UX-203` et
`WB-MET-161` ; placement saturé ou tronqué encore ouvert (`WB-UX-026`).
`WB-SOC-088` partiel : pas de recette continue de Nouveau au second câblage
après réouverture, ni des trois issues dirty par entrée. `REC-SEL` et
`REC-UI` restent partiels : dépendances observées dans inventaire/simulation,
sélection mixte, reprise après capture de trajet et tous les états des
contrôles restent à vérifier. Revue indépendante statique du correctif :
aucun défaut bloquant signalé.

Sur copie source de `16d88b4` avec le seul correctif livré : `cargo fmt
--check`, `cargo check --locked`, `cargo clippy --all-targets --locked --
-D warnings`, `cargo test --locked`, `cargo test --no-default-features --lib
--locked` et `cargo build --release --locked` réussis. 127 tests desktop
réussis (41 métier + 86 application), 3 bancs Rear historiques ignorés,
41 réussis sans desktop. Sur le workspace avec diff préexistant,
`cargo fmt --check` échoue dans `src/app/dock.rs`, `src/render.rs` et
`src/render/files.rs`. `python3 -B -m unittest discover -s py_proto -v` :
8 réussis. L'interface Qt n'a pas été relancée : `PySide6` est absent de
l'environnement local. La charge complète Rust sur fixture Lab, les mesures
de repos et l'essai sur eCafé sont encore à faire.

## Suite ordonnée

1. Finir la stabilisation : traiter le placement sous curseur sans
   recadrage en canvas saturé et jouer `REC-DOC` en continu dans une copie.
2. Mettre les racks et leurs étages dans une géométrie commune aux faces
   au-dessus du document actuel. Découpler l'identité des deux viewports
   de la face affichée et régler représentation, persistance et
   classification d'inventaire d'un câble entre faces avant de lever le
   garde-fou du modèle.
3. Remplacer le tracé Rear automatique par des courbes souples en
   conservant ×N, rubans physiques et IDs. Décider du traitement des guides
   sérialisés avant de retirer le moteur actif et ses tests exclusifs.
4. Réunir Connectique et Routage avec aperçu à caméra propre. Exercer
   Matrix et les contacts avec les cas Lab, ajouter progressivement
   routages conditionnels, monitoring, DAW, rappel des sources, puis
   métadonnées électriques et avertissements. Vérifier la compatibilité
   v1–v8 et les exports à chaque changement de document.
