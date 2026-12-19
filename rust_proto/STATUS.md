# Wirebay prototype — intégration en cours

Base avant recadrage : `231a10a`. Le mandat utilisateur de refonte bitmap
et d'intégration de Wirebay prime sur les anciennes démonstrations P0/P1.
Référence : `../brief/wirebay_mockup/` et fixture Lab. Aucune acceptation
ergonomique ou recette Atom/eCafé à ce stade.

## Refonte du canvas bitmap (base `d276562`)
- Racks, façades, textes, prises, modes et câbles sont composés en pixels
  logiques fixes. Le pointage échantillonne le même pixel logique que le
  rendu ; les glyphes sont natifs aux zooms entiers et filtrés localement
  aux zooms fractionnaires à partir de 50 %. Les contours gardent leur
  rendu natif. Le chrome reste en pixels écran et un lien inter-panneaux
  joint les deux ancrages projetés.
- Sans caméra enregistrée, le studio ouvre à 100 % sur le premier objet ;
  `1` cadre l'ensemble. Les caméras enregistrées (y compris `auto_fit`)
  restent prises en compte. Les sections contiguës Samson conservent
  leurs noms et couleurs indépendants par rangée, avec une teinte
  automatique commune à leur appareil. Les 24 paires et leurs modes
  restent sur la même façade.
- Release contrôlé sous Xvfb en 800×600 et 1024×600 : même extrait Lab
  (PB1, TL Audio 5050, UMC1820 et sept câbles) à 68/85/100/134/200 % ;
  fixture complète en Rear, Front, détail et Split. Le panneau Split
  inactif est identique pixel par pixel après zoom de l'autre. À 54,4 %,
  clic de mode et repatch du câble nº 3 vérifiés dans une copie sauvegardée,
  avec conservation de l'ID et annulation des deux gestes. Pan et zoom
  ancré contrôlés.
- Captures finales : `/tmp/opencode/wb-canvas/final/{800,1024}/` (`work-*.png`,
  `lab-pb1-all.png`, `lab-fit-*.png`, `lab-split*.png`, `gesture-*.png`).
  `cargo fmt --check`, check, Clippy strict, 39 tests et build release
  réussis pour le manifeste du prototype, Cargo verrouillé hors ligne.

## Présent
- `main.rs` est un point d'entrée de 11 lignes ; état, historique, exécution
  X11, géométrie des racks, dessin des câbles et tests sont dans des modules
  distincts. `Project` reste la source documentaire. Modes de sélection,
  largeurs de slots et calcul d'insertion par étagère partagés avec Wirebay 1 ;
  aucune nouvelle dépendance.
- Canvas commun : six racks de la fixture avec ordre physique et largeurs
  plein/demi/tiers/quart d'après les règles de Wirebay 1 ; appareils libres
  depuis leurs placements. Test fixture : 33 appareils et 125 câbles. Les
  patchbays réelles ont toutes leurs paires simultanément, dont 24 sur
  Samson ; mêmes labels, groupes contigus, modes et numéros physiques que la
  vue détaillée. Aucune donnée inventée pour la page inconnue de la référence.
  Composition à 1× sans réduction locale : cellules de paire de 52 px,
  groupes et désignations sur jusqu'à trois lignes Cozette 6×13, titres
  Unscii-16. Les cartes des appareils suivent leur nombre de rangées de
  prises et la hauteur U déclarée ; dessin, pointage et câbles partagent les
  positions de prises. La projection espace les placements historiques
  d'un facteur deux et reconvertit au dépôt, sans migration du fichier.
  Le clic dans la liste des racks cadre à 100 % ; `1` cadre l'ensemble.
- Toutes les connexions physiques **dont les deux extrémités sont visibles
  sur la face courante** sont dessinées derrière les appareils ; les câbles
  simples entre mêmes appareils sont groupés en relation ×N par défaut.
  Les multipaires ont un tronc et des éclatés dans l'ordre des voies physiques,
  les Y un départ partagé et une identification insert/split. Les relations
  ×N ont un cartouche et s'appliquent aux cordons simples inter-faces en Split.
  Sélection d'un câble
  déploie sa relation ; Maj+F sur une prise sélectionnée bascule le repli de
  cet appareil (persisté dans `ProjectLayout.unfolded`, annulable). Couleurs
  des cartes issues du modèle métier et des placements ; les dix couleurs de
  la palette câbles sont distinctes du thème UI, et les couleurs explicites
  suivent `ProjectLayout.device_palette` quand il existe. Câble sélectionné
  distingué. Rear et Front montrent la même géométrie de racks avec leurs
  propres prises. Split côte à côte ou empilé : diviseur mobile annulable,
  face et caméra indépendantes par panneau, changement de face dans le
  panneau actif. Le même canvas assure le branchement et le repatch entre
  panneaux ; un câble mixte relie ses deux prises quand elles sont visibles.
  Câble inter-faces créé et enregistré, puis annulé et réenregistré à
  800×600 et 1024×600 sous Xvfb. La navigation Split reste locale à la session.
  Clic sur cellule de mode dans le canvas ; glisser de prise à prise et
  débranchement sur fond vide utilisent le métier Rust. Retirer un Y retire
  l'assemblage entier ; retirer une voie de multipaire laisse sa réservation.
  Undo restaure le câble physique, ses fiches et le dessin de ses branches.
  Ctrl/Maj-clic sélectionne les prises dans l'ordre ; clic sur le départ de
  la rangée cible prévisualise, G choisit contigu / prises libres et Entrée
  applique toute la plage d'un coup. Le menu contextuel propose les actions
  de prise, de module ou de fond. Ctrl+M / Ctrl+Maj+M assemble / dissocie
  les voies sélectionnées sans recréer de câbles.
- Glisser l'en-tête d'un rack déplace le rack ; glisser un module le réordonne,
  le transfère vers un autre rack ou le place sur le canvas libre. Les
  modules sélectionnés se déplacent ensemble. Le fond permet une sélection
  rectangulaire (Maj ajoute, Ctrl bascule) ; bouton milieu pour le pan.
  Suppr enlève le groupe et ses câbles dans une opération réversible, avec
  restauration des IDs, placements, réservations et dessins. Enregistrement
  et réouverture de la copie testés ; geste, sauvegarde et undo vérifiés sous
  Xvfb aux deux tailles.
  Racks, cartes, câbles et relations utilisent la géométrie provisoire pendant
  le glissé. Au transfert, les autres cartes se réorganisent et l'emplacement
  proposé est marqué ; les nouveaux chevauchements, cadres verrouillés et
  dépôts hors canvas sont signalés et refusés. Échap revient à l'état initial ;
  au dépôt, une seule édition de placement alimente undo/redo. Un repatch
  affiche le câble depuis son autre extrémité et signale la prise cible.
  Les deux éditeurs utilisent la même pile bornée et les mêmes inverses
  pour câbles et dessins, y compris les plages. L'historique de placement
  travaille sur la projection du layout ; le document n'est pas cloné au
  mouvement. Déplacement du rack
  vérifié sous Xvfb à 800×600 et 1024×600, bouton maintenu, puis Échap,
  dépôt, undo et redo contrôlés par comparaison des pixels du canvas.
- Un projet sans patchbay s'ouvre dans le studio sans créer de baie fictive ;
  les contrôles de détail sans cible ne sont pas affichés. Les placements
  libres existants sont composés depuis `ProjectLayout.rear`.
- Menu File : Nouveau, Ouvrir, Enregistrer et Enregistrer sous. Navigateur
  borné partagé avec Wirebay 1, validation avant remplacement du studio,
  confirmation enregistrer/ignorer/annuler, sauvegarde atomique et refus si
  la cible a changé à l'extérieur. `--save-as` garde le comportement de copie
  explicite. Recette Xvfb aux deux tailles : `/tmp/opencode/wb-files-*`.
- Device / Inser ouvre la bibliothèque intégrée et les modèles portables.
  Le catalogue, la validation des copies de modèles et la recherche d'une
  position libre sont partagés avec Wirebay 1. Ajout de matériel ou de baie
  dans un studio vierge, annulation et rétablissement avec les mêmes IDs.
  Recherche, ajout, Ctrl+Z/Ctrl+Y et sauvegarde testés sous Xvfb aux deux tailles
  (`/tmp/opencode/wb-library-*`).
- Matrix utilise les lignes, adresses et états de cellule communs à Wirebay 1.
  Choix de baie et de rangée, recherche, défilement dans les deux axes,
  marqueurs C/M/Y et survol possible/existant/impossible ; plage atomique
  et déplacement de fiches par Ctrl+gauche/droite. Cas vérifiés sous Xvfb
  aux deux tailles, dont repatch ordonné et undo (`/tmp/opencode/wb-matrix-*`).
- Éditeur de modules (`b47ec14`) : brouillon, aperçu des routes et application
  transactionnelle. Préférences (`84351a7`) : thème, palette, épaisseur et
  mou des câbles enregistrés explicitement dans le JSON portable. Simulation
  (`8f2755b`) : sources ON/OFF par prise et stéréo, propagation partagée mise
  en cache, marqueurs sur Canvas/Split et détail des baies.
- Inventaire : comptage physique partagé, besoin courant ou incluant les pics
  des presets, stock annulable et achats. CSV câblage et achats, JSON Stikbay
  par baie ; écritures atomiques avec confirmation de remplacement. Stock,
  undo/redo et exports vérifiés sous Xvfb à 800×600 et 1024×600
  (`/tmp/opencode/wb-reprise/inventory-*`) : un multipaire de deux voies
  compte pour un, le pic ajoute un cordon aux besoins, Top/Bottom sont
  indépendants. Compréhension du JSON par l'importeur Stikbay non vérifiée.
  Prototype : formatage, check, Clippy strict, build et 37 tests verrouillés
  hors ligne, dont le refus des destinations réservées ou modifiées.
- Atlas Aseprite utilisateur inchangé. Captures Xvfb 800×600 Rear/Front
  (`/tmp/opencode/wb-relations-rack-800.png`) et 1024×600 Rear
  (`/tmp/opencode/wb-relations-1024.png`), déplacement
  `/tmp/opencode/wb-move-ui-800.png`, palette complète sur dernier release
  (`/tmp/opencode/wb-colored-canvas-{800,1024}.png`), zoom de travail
  (`/tmp/opencode/wb-24pairs-workzoom.png`). `cargo fmt --check`,
  `cargo check --locked --offline`, Clippy strict, `cargo test --locked
  --offline` (35 tests), vérifications Wirebay 1 et release réussis sur la
  station de développement. Pas de mesure sur matériel Atom/eCafé.
  Recette de composition native à 800×600 et 1024×600 :
  `/tmp/opencode/wb-native/`. À 800×600, les douze colonnes documentées de
  la référence sont lisibles ensemble à 100 % ; la suite se parcourt au pan.
  Plage depuis le menu, validation, undo, assemblage et dissociation vérifiés
  avec copies enregistrées sous Xvfb aux deux tailles (`/tmp/opencode/wb-wiring-*`).

## Manques explicites et suite
- Le cadrage global des 33 appareils reste une vue d'ensemble : prises et
  textes deviennent trop petits pour le travail de détail. Le pointage direct
  des tracés (câbles, troncs et relations) et l'éditeur de voies multipaires
  restent à intégrer.
- Les configurations des baies et des sources spécialisées restent réservées ;
  la simulation n'anime pas les câbles. L'inventaire édite les références
  existantes et l'export Stikbay cible une baie à la fois.
- Prochaine étape : revue ergonomique utilisateur du canvas, puis recette
  intégrée, import Stikbay si disponible et profilage sur Atom/eCafé réel.
