# Wirebay Graphic Prototype — édition Rear partielle, validation utilisateur attendue

## Première édition du document (depuis `d69d5f6`)
- Vue studio Rear : prises visibles au zoom de rack, extrémités pointées par
  leur véritable `End` et non par leur texte ; sidebar avec prise, câble et
  extrémité distante. Un câble sélectionné est tracé derrière les panneaux
  (pas de diagramme complet supposé) ; ses fiches arrière sont repérées.
- Glisser une prise Rear libre vers une autre prise libre crée un câble via
  `Document::drop_end` ; une extrémité déjà câblée vers une prise libre
  repatche et conserve son ID, ses métadonnées et les validations du métier.
  Déposer une prise câblée sur le **fond vide de la même vue** débranche un
  câble simple et retire ses routes graphiques ; undo les rétablit avec l'ID
  et les propriétés d'origine. Les multipaires et les câbles Y sont refusés
  pour ce débranchement. Dépôt sur une carte sans prise, hors viewport ou
  cible invalide annule ; Échap annule le geste. Clic sur cellule de mode :
  cycle des valeurs autorisées par `BayWiring::normal_modes`, mutation validée
  par `Document::set_normal_mode`. Historique local borné à 32 gestes,
  Ctrl+Z/Ctrl+Y pour ces opérations ; les caméras Studio et baie conservent
  leurs cadrages respectifs.
- Sauvegarde uniquement sur Ctrl+S avec `--save-as /chemin/nouveau.wirebay.json`.
  `Project::save(..., false)` valide et écrit atomiquement une **copie neuve**,
  refuse tout chemin existant et ne touche jamais au fichier ouvert. Une
  deuxième sauvegarde sur le même chemin est refusée : choisir un autre
  chemin au prochain lancement. Q/fermeture avertit avant de quitter avec
  des edits non sauvegardés ; second Q confirme l'abandon de session.
- Vérifications : `cargo fmt --check`, `cargo check --locked --offline`,
  Clippy strict, `cargo test --locked --offline` (18 tests), release ; core
  `cargo test --no-default-features --lib --locked` (44 tests). X11 de la
  station à 800×600 : pointage prise, prévisualisation et repatch vers RT24,
  puis copie vérifiée différente de la fixture source ;
  `/tmp/opencode/wb-repatch-{preview,after}-800.png`. Édition de mode,
  Ctrl+Z reçu par la fenêtre active et Ctrl+S vers copie vérifiés
  (`/tmp/opencode/wb-mode-ui-undo-focused-800.png`). Création Rear avec
  câble #126 vérifiée en X11 et copie rechargée ; captures du dernier
  binaire `/tmp/opencode/wb-current-created-800.png` et
  `/tmp/opencode/wb-current-rack-1024.png`. Débranchement du câble #26
  vérifié en X11 à 800×600, copie enregistrée avec un câble de moins et
  source inchangée (`/tmp/opencode/wb-disconnect-800.png`). Atom/eCafé non testé.
- Limites : Front/inter-faces, assemblages, câblage par plages, sélection
  multiple et matrice restent absents. Seuls ces gestes locaux participent à
  l'historique du prototype ; ne pas
  prétendre qu'il est l'historique complet de Wirebay 1. Les documents hors
  racks, cartes matérielles détaillées et autres câbles non sélectionnés ne
  sont pas encore composés. Prochain chantier : Front/inter-faces et
  assemblages avec le métier existant et histoire transactionnelle étendue,
  puis présentation et diagnostics avancés sans réinventer la simulation.

## Vue studio — poursuite du brief (depuis `b6b9281`)
- `--open` démarre désormais sur une vue des racks de la fixture, sans
  empiler les appareils dont la position `rear` brute est `[0, 0]` :
  composition depuis `ProjectLayout.frames[].rack.origin/order`. Racks et
  appareils nommés, positions lisibles à 800×600 et 1024×600 ; sidebar
  « RACKS » zoome sur un rack, clic sur une baie ouvre son détail. Bouton
  STUDIO et Tab reviennent à la vue d'ensemble ; pan/zoom restent disponibles.
- Vérifications : `cargo fmt --check`, `cargo check --locked --offline`,
  Clippy strict, `cargo test --locked --offline` (13 tests), release ; captures
  X11 de la station `/tmp/opencode/wb-studio-final-{800,1024}.png`,
  `/tmp/opencode/wb-studio-rack-800.png` et navigation vers PB1
  `/tmp/opencode/wb-studio-bay-800.png`. Test de la fixture : des membres
  partagent la position brute mais ont des cartes distinctes selon l'ordre
  du rack ; navigation rack → PB1 → racks couverte par un test. Aucun test
  Atom/eCafé.
- La vue studio est un **navigateur en lecture seule**, pas encore une scène
  physique complète : dimensions des cartes provisoires, appareils hors racks
  non composés, pas de câbles, drag-and-drop, undo/redo ou sauvegarde. La
  patchbay détaillée demeure le seul composant métier dessiné. Prochaine
  étape : composer les appareils/ports/câbles réels dans le canvas puis
  brancher les gestes d'édition aux transactions et sauvegarde du métier,
  sans faire croire qu'un déplacement graphique altère déjà le document.

## Suite après `ae6c688` — hauteur compacte et diagnostic de continuité
- Rack documentaire ajusté à 6 px logiques sous le cadre de la baie : la bande
  vide sous les labels disparaît, sans déplacer prises, hit-testing ou référence
  graphique à modules. Captures du dernier release sur X11 de la station :
  `/tmp/opencode/wb-proto-tight-{800,1024}.png` avec la fixture Lab.
- Continuité Rear Top ↔ Rear Bottom issue de `CabledPorts::normal_continuity`
  (moteur Rust), calculée une fois au changement de baie/face. Un point dans
  la cellule mode et le détail de la paire sélectionnée indiquent contact
  ouvert/fermé/inconnu, **pas** présence d'un signal audio ; la référence
  graphique sans document affiche N/A. Test sur toutes les paires PB1 de la
  fixture contre le calcul métier.
- `cargo fmt --check`, `cargo check --locked --offline`, Clippy strict,
  `cargo test --locked --offline` (11 tests) et release : réussis. Vue encore
  en lecture seule : drag-and-drop, undo/redo et sauvegarde explicite sont
  toujours à réaliser avant toute mutation. Atom/eCafé non testé.
- Prochaine étape : intégrer les gestes d'édition via transactions du métier
  existant, sans écrire directement dans le fichier de fixture ni présenter
  la lecture seule comme un éditeur achevé.

## Correction locale — séparation rack / patchbay
- Le cadre de la baie chevauchait le titre du rack : baie abaissée de 16 px
  logiques et hauteur du rack documentaire adaptée, sans modifier la caméra
  ni les zones de clic indépendamment du rendu. Test de géométrie ajouté.
- `cargo fmt --check`, `cargo test --locked --offline` (11 tests),
  Clippy strict et release réussis. Vérification X11 de la fixture Lab
  à 1024×600 : `/tmp/opencode/wb-proto-rack-spacing-1024.png` (station,
  pas Atom). Prochain point : vérifier l'ergonomie avec l'utilisateur ;
  drag-and-drop documentaire toujours absent et vue en lecture seule.

## Itération atlas / patchbay (depuis `bd7b0ff`)
- Atlas graphique unique **512×512** : `gfx/wirebay/wirebay.aseprite`
  éditable, `wirebay.png`, slices nommées exportées en `wirebay.json`,
  et RGBA native ; boutons/états, cadres et 9-slices, champs, onglets,
  scrollbars, icônes, curseur, prises, embouts et indicateurs préparés.
  Assets UI officiels Aseprite réemployés avec attribution conservée ;
  connectiques et autres ajouts initiaux neutres/provisoires. Pivots des
  prises et embouts utilisés par les widgets. Voir `gfx/wirebay/README.md`
  pour le workflow d'édition/export ; `R` recharge manuellement sans
  recompilation, et `--gfx` permet un dossier alternatif. Aucun watcher ;
  fontes et palettes restent indépendantes.
- Référence PB2 : seule la portion T24–T13 / B24–B13 est renseignée ;
  la seconde page ne prétend rien connaître de T12–T01. Groupes Top/Bottom
  indépendants, ordre physique et cellules de modes corrigés. Chrome
  compact ; sidebar repliable/redimensionnable, sélection, pagination,
  pan/zoom. `--open` charge un projet Rust validé, labels/modes/occupations
  réels et navigation Rear/Front ; **lecture seule** pour préserver le métier
  et la persistance de Wirebay 1. Les modules/câbles de la référence sont
  uniquement des échantillons graphiques, non des connexions documentaires.
- `cargo fmt --check`, `cargo check --locked --offline`, Clippy strict,
  `cargo test --locked --offline` (10 tests) et release : réussis dans
  `rust_proto/`. Export Python : 23 slices ; cel Aseprite, PNG et RGBA native
  comparés octet pour octet. Captures X11 de cette version sur la station :
  `shots/atlas-final-800x600.png` (référence) et
  `shots/atlas-final-1024x600.png` (fixture Lab).
- Limites : atlas graphique posé pour l'interface du prototype, pas encore
  intégré aux widgets de Wirebay 1 ; certains sprites préparés ne sont pas
  encore utilisés (curseur, scrollbar, champs). La composition de la fixture
  réelle et les polices à zoom fractionnaire restent à améliorer. Pas
  d'édition, de simulation visuelle ni de validation sur Atom/eCafé ; Aseprite
  indisponible sur cette station, donc ouverture/édition par son interface
  utilisateur non vérifiée (structure du fichier et export vérifiés).
- Prochain lot : valider la direction graphique et le workflow d'édition
  dans Aseprite, puis étendre l'interface métier par gestes transactionnels,
  sans introduire d'état documentaire parallèle.

## Historique P0

Base Wirebay 1 gelée : `5db6c72` ; aucun fichier hors `rust_proto/` modifié
par le prototype. Sous-projet Cargo autonome X11, scène statique 24 paires,
deux modules, sections Top/Bottom indépendantes, 4 câbles colorés, courbe
synthétique ×4 ; interface fixe avec planche de widgets. Pan/zoom ancré,
clipping, culling, rendu sur fenêtre seulement, redraw événementiel.

Fonte principale Cozette BDF complète (6046 glyphes) et Unscii HEX complètes
8, 8-alt, 16 (3191/3191/3240), converties hors exécution ; variantes et
pictogramme Cozette comparés dans la scène. Atlas sombre officiel Aseprite :
14 parties utiles, cadres neuf tranches, centre indépendant, sprites natifs.
Licences et sources sont conservées sous `gfx/`. Pas de moteur métier.

Captures **réelles du programme sur X11 de la station de développement** :
`shots/p0-1024x600.png`, `shots/p0-800x600.png`,
`shots/p0-800x600-detail.png`, `shots/p0-800x600-pan.png`.
À comparer à `../brief/wirebay_mockup/` : cadres/onglets plus structurés,
prises et câbles identifiables, mais la qualité plastique et la composition
globale restent en retrait. À 800×600 le cadrage complet ≈73 % rend les
glyphes fractionnaires nettement irréguliers et certains micro-labels
difficiles à lire ; le détail à ≈114 % est net mais ne montre pas tout.
Compromis non validé, pas de prétention à une grille uniforme en zoom
fractionnaire. Les polices et la planche de widgets attendent le choix
esthétique final de l'utilisateur.

Vérifications sur l'état P0 : `cargo fmt --check`, `cargo check --locked
--offline`, Clippy strict tous targets, `cargo test --locked --offline`
(5 tests) et `cargo build --release --locked --offline` réussis. En X11,
molette et glisser exercés ; RSS client 5 868 Kio (1024) / 5 240 Kio (800),
0 tick CPU en deux secondes stabilisées pour les deux fenêtres. Redraw
initial + expose : 15,97/12,15 ms à 1024, 17,88/8,24 ms à 800 ;
interactions 800 de 5,17 à 9,82 ms (station, raster + envoi X11,
pas latence écran). Binaire release : 1 685 944 octets. Atom/eCafé,
VRAM serveur X11, autres visuels et édition non vérifiés.

**Suite** : attendre la validation de la direction et du compromis de
lisibilité à 800 px. Puis P1 (vocabulaire et véritables états de widgets),
sans P5 tant que la fondation graphique n'est pas acceptée.
