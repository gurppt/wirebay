# Wirebay prototype — intégration en cours

Base avant recadrage : `231a10a`. Le mandat utilisateur de refonte bitmap
et d'intégration de Wirebay prime sur les anciennes démonstrations P0/P1.
Référence : `../brief/wirebay_mockup/` et fixture Lab. Aucune acceptation
ergonomique ou recette Atom/eCafé à ce stade.

## Présent
- `main.rs` est un point d'entrée de 11 lignes ; état, historique, exécution
  X11, géométrie des racks, dessin des câbles et tests sont dans des modules
  distincts. `Project` reste la source documentaire ; aucun changement hors
  `rust_proto/` ni nouvelle dépendance.
- Canvas commun : six racks de la fixture avec ordre physique et largeurs
  plein/demi/tiers/quart d'après les règles de Wirebay 1 ; appareils libres
  depuis leurs placements. Test fixture : 33 appareils et 125 câbles. Les
  patchbays réelles ont toutes leurs paires simultanément, dont 24 sur
  Samson ; mêmes labels, groupes contigus, modes et numéros physiques que la
  vue détaillée. Aucune donnée inventée pour la page inconnue de la référence.
  La hauteur des baies est contrainte à leur carte ; dessin et pointage
  partagent les mêmes positions de prises.
- Toutes les connexions physiques **dont les deux extrémités sont visibles
  sur la face courante** sont dessinées derrière les appareils ; câble
  sélectionné distingué. Rear et Front montrent la même géométrie de racks
  avec leurs propres prises. Clic sur cellule de mode dans le canvas ; glisser
  de prise à prise et débranchement du câble simple sur fond vide utilisent
  le métier Rust. Historique local borné et copie atomique non écrasante
  hérités du lot précédent.
- Atlas Aseprite utilisateur inchangé. Captures Xvfb 800×600 Rear/Front
  (`/tmp/opencode/wb-canvas-*-800.png`) et 1024×600 Rear
  (`/tmp/opencode/wb-integration-1024.png`). `cargo fmt --check`,
  `cargo check --locked --offline`, Clippy strict, 20 tests et release réussis
  sur la station de développement après ces changements.

## Manques explicites et suite
- Les cartes génériques restent sommaires ; les prises sont masquées sous
  le seuil de zoom de travail et les groupes/labels de baie trop petits à
  800×600. Les couleurs automatiques des câbles, les relations ×N, le repli,
  les multipaires, les Y et les liens entre faces ne sont pas encore
  représentés fidèlement. Front n'est pas encore Split.
- Déplacement/transfert d'appareils et de racks, sélection multiple et
  rectangulaire, branchement par plages, menus contextuels, suppression
  groupée et historique transactionnel complet restent absents. Sauvegardes
  successives, Nouveau/Ouvrir/Enregistrer, bibliothèque, Matrix, éditeur,
  préférences, simulation et inventaire non réintégrés. Ne pas présenter ces
  fonctions comme réalisées.
- Continuer par composition/gestes sur le canvas, regroupement des câbles,
  faces/Split, puis extraction minimale de l'historique métier de Wirebay 1
  dans un commit dédié si nécessaire. Regrouper les recettes sous Xvfb ;
  vérifier à 800×600 et 1024×600. Ne pas bloquer l'intégration sur le zoom
  fractionnaire, mais conserver le défaut comme limite graphique.
