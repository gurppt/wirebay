# Lot B — Choix du backend et preuve de projection

**Décision : conserver X11.** À partir du lot A accepté
`c42e5c6aed73620f7652946eb241b911e321b33e`, une variante isolée de
Wirebay a dessiné le studio Lab avec une grille logique entière, des
titres bitmap de métrique constante et un rayon de prise défini en
unités logiques. La pixmap, les primitives X11, la boucle d’événements
et les dépendances sont les mêmes. Le [patch d’essai](probe-x11.patch)
est conservé ici pour la recette ; il ne fait pas partie du produit.

Sources : mandat de refonte et cadrage du lot B, brief initial
« Rendu » (lignes 76–80 : zoom fractionnaire, rasterisation directe,
bitmap natif, visibilité des détails), brief 05 pour les gestes
conservés, addendum 08 pour le câblage et les vues.

## Les quatre décisions

| Exigence | Niveau | Évaluation et décision |
|---|---|---|
| B1 — Garder une surface légère et opaque | Backend | `Surface::new`, `Surface::draw` et `present` (`src/render.rs`) utilisent une pixmap TrueColor, un clip par panneau, puis `CopyArea`. `src/main.rs` attend les événements en dehors des échéances actives. X11 sait présenter la scène recherchée ; aucun second backend à maintenir. |
| B2 — Pixels nets et métriques constantes | Rasterisation | `src/render/text.rs` et `styled_text` savent afficher une fonte X11 bitmap ou les pixels du bitmap embarqué ; `src/render/bitmap.rs` copie les sprites à 1:1. L’essai utilise le même corps 5 × 7 pour le titre, avec choix titre/alias selon la place, et garde une icône native seulement si elle tient dans la prise et son pas. La planche et la police du produit relèvent du lot C. |
| B3 — Panneaux et prises sur une grille commune | Géométrie | `Block::panel` et `App::shelves` font déjà le travail hors zoom. L’essai quantifie les limites cumulées des douze subdivisions de rack, puis en déduit les largeurs ; les deux faces réutilisent les mêmes dimensions. Le pas d’une baie répartit ses centres sur la grille logique sans accumuler l’erreur. Le rayon d’essai de 8 unités et le corps de texte d’essai ne fixent pas la charte du lot C. |
| B4 — Zoom indépendant et arrondi cohérent | Caméra | `Camera::screen` / `world` gardent leur transformée continue et le zoom ancré sous le pointeur. Dans l’essai, panneau, cadre de sélection et centres de prises passent par les mêmes projections entières. Les rectangles sont arrondis par leurs deux bords, plutôt que par une origine et une largeur séparées. La projection d’un panneau Split n’altère pas l’autre. |

La revue indépendante confirme que les écarts viennent de la scène,
du niveau de détail et des zones cliquables. Points à vérifier dans
le lot C : réunir les limites dessinées et cliquables, y compris les
interstices des cellules de mode Front ; distinguer la tolérance de
pointage du diamètre visuel ; tester les deux panneaux montrant la
même face à des zooms différents ; couper les courbes hors champ avant
conversion vers les coordonnées X11 entières bornées. L’entrée unique
du cache Rear inclut la caméra : deux panneaux Rear distincts peuvent
s’évincer. Mesurer ce cas avant toute refonte du cache. Les géométries
logiques, les IDs et la représentation sauvegardée des anciens projets
doivent rester distincts des arrondis à l’écran.

## Comparaison release

Référence acceptée, non remplacée par cette remesure : **6 868 Kio** au
repos, pic d’environ **8 Mio**, **4 118 792 octets**, premier dessin
**42,5 ms**, Split **2,542 ms** p50 et aucun tick CPU supplémentaire
pendant trois secondes.

Ryzen 7 2700X, Linux 7.2.15, Rust 1.99.0, serveur X11 local. Même
fixture Lab (33 modules, 489 prises, 125 câbles), même `Cargo.lock` et
mêmes dépendances dynamiques (`libc`, `libm`, `libgcc_s`). Cinq
exécutions par binaire, ordre inversé un essai sur deux, à 1024 × 600.
Les temps de rendu sont des médianes de cinq percentiles, calculés
chacun sur 120 dessins synchronisés avec le serveur X11. Les
[valeurs brutes](render.tsv) incluent CPU client et I/O du banc.

| Métrique | Lot A remesuré | Essai X11 |
|---|---:|---:|
| Binaire | 4 118 792 o | 4 119 992 o (+0,029 %) |
| Premier dessin, médiane (min–max) | 25,447 ms (20,072–39,749) | 28,879 ms (22,907–48,885) |
| Pic RSS client du banc, médiane | 7 740 Kio | 7 760 Kio |
| CPU client cumulé du banc, médiane | 1,57 s | 1,47 s |
| RSS au repos à 800 × 600 après stabilisation | 6 796 Kio | 6 768 Kio |
| Repos CPU / commutations volontaires, 3 × 3 s | 0 / 0 de plus | 0 / 0 de plus |
| Rear replié p50 / p95 | 2,093 / 3,840 ms | 1,706 / 3,177 ms |
| Rear partiel p50 / p95 | 1,957 / 3,032 ms | 1,731 / 2,428 ms |
| Rear entièrement déployé p50 / p95 | 2,620 / 3,677 ms | 2,388 / 3,398 ms |
| Split p50 / p95 | 2,591 / 4,314 ms | 2,553 / 3,824 ms |
| Matrice, défilement p50 / p95 | 1,076 / 1,421 ms | 1,027 / 1,447 ms |
| Déplacement d’un bloc p50 / p95 | 2,152 / 2,880 ms | 2,102 / 3,025 ms |

Le premier dessin est **3,4 ms plus lent en médiane dans cette série**,
avec des plages qui se recouvrent. La série mesure aussi les variations
de charge du serveur X11. Les vues de l’essai masquent certains sprites
plus tôt et emploient des glyphes plus compacts ; le gain Rear ne doit
pas être extrapolé au thème final. Un premier relevé tout de suite
après capture a donné +1 tick et +45 commutations pour la base ; le
[relevé après stabilisation](idle.tsv) sépare le repos réel de cette
séquence. La pixmap a les mêmes dimensions et profondeur dans les
deux variantes. Le RSS ci-dessus concerne le client seulement.
eCafé, VRAM, allocations et latence d’entrée ne sont pas mesurés ;
le brassage, le déplacement de rack et le changement de thème ne
font pas partie de cette comparaison.

## Recette visuelle et reproduction

| Scène | Captures réelles |
|---|---|
| Lab global, 1024 × 600 | [Lot A](lot-a-1024.png) · [essai](probe-x11-1024.png) |
| Lab global, 800 × 600 | [Lot A](lot-a-800.png) · [essai](probe-x11-800.png) |
| Split Rear/Front | [Cadrage global](probe-x11-split.png) · [zoom du seul panneau gauche](probe-x11-split-zoom.png) |
| Baie et hardware aux deux zooms | [61 %](probe-detail-a.png) · [106 %](probe-detail-b.png) |

1. Extraire `git archive c42e5c6` dans une copie temporaire. Compiler
   avec `cargo build --release --locked` et copier le binaire de base.
   Appliquer `git apply --unidiff-zero /chemin/vers/probe-x11.patch`
   dans cette copie, recompiler et copier le binaire d’essai.
2. Alterner les deux binaires : `/usr/bin/time -v ./wirebay --bench-view
   --open fixtures/wirebay-lab-base.wirebay.json`. Garder les sorties
   séparées et utiliser le même profil XDG de recette.
3. En vue normale, dimensionner la fenêtre X11 via `xdotool windowsize`
   puis capturer la fenêtre avec `import -window`. À 1024 × 600, activer
   **Split**, puis six crans vers le haut en `(231, 175)` dans le
   panneau gauche. Comparer les deux captures, région `417x510+585+59` :
   **0 pixel différent** (`compare -metric AE`).
4. En Rear seul, trois crans puis trois autres en `(460, 180)`. Dans
   les deux captures de détail, isoler les pixels d’encre `#EFF1DF`
   du titre « BSS DPR-404 » dans les rectangles respectifs
   `[453,158–514,170[` et `[449,147–512,159[`. Le masque est identique
   pixel par pixel, **54 × 6 pixels d’encre**, malgré le zoom.

Variante compilée en release ; `cargo fmt --check`, `cargo check
--locked`, `cargo clippy --all-targets --locked -- -D warnings` et
`cargo test --locked` (43 tests métier et 87 binaires) : code 0.
L’archive d’essai s’applique sur la base acceptée. Prochaine tâche :
mettre en œuvre la scène et Miami dans le lot C sur le backend actuel ;
mesurer de nouveau avec les vrais actifs et les mêmes scénarios.
