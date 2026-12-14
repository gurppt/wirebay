# Wirebay prototype — intégration en cours

Base avant recadrage : `231a10a`. Le mandat utilisateur de refonte bitmap
et d'intégration de Wirebay prime sur les anciennes démonstrations P0/P1.
Référence : `../brief/wirebay_mockup/` et fixture Lab. Aucune acceptation
ergonomique ou recette Atom/eCafé à ce stade.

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
  La hauteur des baies est contrainte à leur carte ; dessin et pointage
  partagent les mêmes positions de prises.
- Toutes les connexions physiques **dont les deux extrémités sont visibles
  sur la face courante** sont dessinées derrière les appareils ; les câbles
  simples entre mêmes appareils sont groupés en relation ×N par défaut.
  Les assemblages Y/multipaires restent individuels. Sélection d'un câble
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
  débranchement du câble simple sur fond vide utilisent le métier Rust.
- Glisser l'en-tête d'un rack déplace le rack ; glisser un module le réordonne,
  le transfère vers un autre rack ou le place sur le canvas libre. Les
  modules sélectionnés se déplacent ensemble. Le fond permet une sélection
  rectangulaire (Maj ajoute, Ctrl bascule) ; bouton milieu pour le pan.
  Racks, cartes, câbles et relations utilisent la géométrie provisoire pendant
  le glissé. Au transfert, les autres cartes se réorganisent et l'emplacement
  proposé est marqué ; les nouveaux chevauchements, cadres verrouillés et
  dépôts hors canvas sont signalés et refusés. Échap revient à l'état initial ;
  au dépôt, une seule édition de placement alimente undo/redo. Un repatch
  affiche le câble depuis son autre extrémité et signale la prise cible.
  Historique local borné ; les sauvegardes suivantes
  mettent à jour atomiquement uniquement la copie créée, si elle n'a pas
  changé à l'extérieur. Le fichier ouvert reste intact. Déplacement du rack
  vérifié sous Xvfb à 800×600 et 1024×600, bouton maintenu, puis Échap,
  dépôt, undo et redo contrôlés par comparaison des pixels du canvas.
- Un projet sans patchbay s'ouvre dans le studio sans créer de baie fictive ;
  les contrôles de détail sans cible ne sont pas affichés. Les placements
  libres existants sont composés depuis `ProjectLayout.rear`.
- Atlas Aseprite utilisateur inchangé. Captures Xvfb 800×600 Rear/Front
  (`/tmp/opencode/wb-relations-rack-800.png`) et 1024×600 Rear
  (`/tmp/opencode/wb-relations-1024.png`), déplacement
  `/tmp/opencode/wb-move-ui-800.png`, palette complète sur dernier release
  (`/tmp/opencode/wb-colored-canvas-{800,1024}.png`), zoom de travail
  (`/tmp/opencode/wb-24pairs-workzoom.png`). `cargo fmt --check`,
  `cargo check --locked --offline`, Clippy strict, `cargo test --locked
  --offline` (28 tests) et release réussis sur la station de développement.

## Manques explicites et suite
- Les cartes génériques restent sommaires. Prises masquées sous
  le seuil de zoom de travail et les groupes/labels de baie trop petits à
  800×600. Les règles de couleur des câbles de cas particuliers, badges ×N, les
  multipaires et les Y demandent encore une représentation fidèle.
- Branchement par plages, menus contextuels, suppression
  groupée et historique transactionnel complet restent absents.
  Nouveau/Ouvrir/Enregistrer dans le fichier d'origine, bibliothèque, Matrix, éditeur,
  préférences, simulation et inventaire non réintégrés. Ne pas présenter ces
  fonctions comme réalisées.
- Continuer par qualité des cartes, gestes sur les assemblages, puis extraction
  minimale de l'historique métier de Wirebay 1
  dans un commit dédié si nécessaire. Regrouper les recettes sous Xvfb ;
  vérifier à 800×600 et 1024×600. Ne pas bloquer l'intégration sur le zoom
  fractionnaire, mais conserver le défaut comme limite graphique.
