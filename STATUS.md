# Wirebay — état courant

**Lot D accepté techniquement ; recette ergonomique utilisateur encore réservée.** Ce fichier remplace le journal historique comme point d'entrée actif ; ne pas confondre cible SPEC et fonctionnalités vérifiées.

## Base vérifiée
Dépôt `gurppt/wirebay`, branche `main`. Base du lot D : `1f76ee93048d068608bf94c338a0c4013eec580f` (lot C). Commit produit D : `a6e9ebc`.

- A (`c42e5c6`) : repli Rear par appareil, Maj+F, persistance, synthèses par défaut.
- B (`5e5fb9f`) : expérience X11 isolée, backend conservé, aucun prototype dans le produit.
- C (`1f76ee9`) : scène bitmap à métriques logiques fixes, texte agrandi avec caméra, Miami seul thème intégré, JSON externe rechargeable, palette explicite persistée v13, cache Rear par panneau. 139 tests et release annoncés réussis. Revue statique acceptée ; validation esthétique utilisateur distincte.
- Acquis antérieurs : racks physiques, faces et géométries partagées, Split indépendant, brassage inter-panneaux, modèle métier Rust, historique et fixture native.

Référence de test : `fixtures/wirebay-lab-base.wirebay.json` (33 appareils, 489 prises, 125 câbles Rear, 6 racks, 72 modes). Lancer `cargo run --release --locked -- --open fixtures/wirebay-lab-base.wirebay.json`. Prototype `py_proto/` à préserver. Preuves A–C : `docs/validation/lot-a/`, `lot-b/`, `lot-c/` (ouvrir seulement si nécessaire).

## Lot D — bilan de livraison
- Résultat : câbles à contour sombre, embouts et corps colorés communs aux vues et aux routes de l'éditeur ; mou visuel local 0–100 %, épaisseur centralisée (corps 2 px à 1×, non figé) ; relations synthétiques Front et inter-faces ; sélection multiple et atténuation ; multipaires physiques à tronc/éclatés, conversion et dissociation immédiates pour le document, transition de 300 ms uniquement avec effets ON. Les IDs, voies, stock et connexions sont préservés.
- Vérification sur contenu **isolé du commit** : `cargo fmt --check`, `cargo check --locked`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (44 + 99), `cargo test --no-default-features --lib --locked` (44), `cargo build --release --locked` : exit 0. Recette X11 à 1024 × 600 sur Ryzen : conversion/dissociation, phases de transition, effets OFF par menu, sauvegarde puis réouverture d'un MP quatre voies, Front et inter-faces, Split, curseur de mou manipulé puis appliqué à 100 % ; captures locales sous `docs/validation/lot-d/` (exclues de Git localement). Le crash du caret sur le curseur a été corrigé et rejoué.
- Trois séries release alternées contre le vrai lot C reconstruit, fixture Lab : Rear replié p50 1,633 → 1,646 ms et p95 1,909 → 2,050 ms ; Rear déployé p50 2,226 → 2,508 ms ; Split p50 2,412 → 2,691 ms. Deux fenêtres de trois secondes après stabilisation : 0 tick CPU et 0 changement de contexte pour les deux binaires ; RSS client C 6 752–6 788 Kio, D 6 804–6 836 Kio, stable dans chaque fenêtre. Binaire C 4 188 680 octets, D 4 226 744 octets. Données brutes de bench : `/tmp/opencode/wirebay-d.DFOyKf/index-*.txt`, mesures de repos : `/tmp/opencode/wirebay-d-idle-final.tsv`.
- Limites : surcoût de dessin Rear/Split explicitement accepté pour D ; Atom/eCafé, VRAM serveur X11 et recette intégrée exhaustive à mesurer au lot F, sans prétendre à leur vérification. La configuration portable de SPEC et le rollover Matrix appartiennent aux prochaines tâches, pas à ce commit. Les modifications préexistantes personnelles restent hors du commit D. Acceptation technique confirmée ; ergonomie encore à valider par l'utilisateur.

## Prochaine tâche après D
1. Configuration portable : vérifier si D l'a déjà livrée. Sinon centraliser les fichiers dans le dossier du projet et fournir `config/theme.json` complet, conformément à SPEC. Test depuis un autre cwd, rechargement du thème, absence d'écritures XDG et préservation des préférences antérieures. Aucun nouveau gestionnaire complexe.
2. Lot E — Matrix View : rollover immédiat possible/impossible/existant avec couleurs du thème et règles métier existantes. Vérifier les trois états, départ de cellule, ports occupés, repatch et scrolling. Test ciblé + vérification graphique ; ne pas refaire l'audit général.
3. Lot F — recette intégrée, nettoyage ciblé et profilage Potato. Vérifier les gestes, vues, thèmes, câbles/multipaires, matrice, persistance, fixture complète et résolutions 800×600/1024×600. Mesurer Atom si disponible ; sinon déclarer non validé. Ne pas clôturer le produit avec les chantiers métier encore ouverts.

## Backlog après E/F
Prioriser avec l'utilisateur : Module Editor unifié ; contrôles directs des sources ; DI/traversées, pédales et inserts/premier cran ; routages conditionnels et monitoring ; DAW minimale et ADAT ; presets Lab et états sources ; inventaire/exports Stikbay ; métadonnées électriques/phantom. Vérifier l'existant localement avant de modifier : certaines fonctions sont déjà partiellement implémentées. Distribution et installation ensuite.

## Référence de performance
Lot C sur Ryzen 7 2700X : RSS client au repos 6 760 Kio, pic médian 7 876 Kio, binaire 4 188 680 octets, Split p50 2,565 ms, Rear replié p95 6,373 ms (5,121 ms pour A remesuré). Aucun tick CPU supplémentaire observé sur les fenêtres de repos de trois secondes. Pas de nouvelle dépendance. RSS exclut serveur X11/VRAM. Surveiller les pointes Rear et les câbles lors du lot F ; Atom/eCafé non mesuré. Ne pas répéter cette campagne pour une modification sans impact plausible.
