# Wirebay Graphic Prototype — P0 présenté, validation utilisateur attendue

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
