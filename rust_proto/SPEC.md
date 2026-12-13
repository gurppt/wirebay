# Wirebay Graphic Prototype — direction active

Prototype graphique Rust/X11 utilisant le document et les règles de Wirebay 1.
La refonte porte sur la présentation ; le métier partagé et le format Project
restent les sources de vérité. `../brief/wirebay_mockup/` fixe la composition.
Référence esthétique : `../brief/wirebay_mockup/`, non prescription de
dimensions. Pixel art workstation 1990 : bandeaux francs, cadres à relief
bitmap discret, titres gras, fond sobre, câbles souples et colorés.

- Deux espaces : interface fixe en pixels fenêtre ; scène locale en entiers,
  projetée par une caméra (pan et zoom ancré sous le pointeur). Pas de
  recomposition locale ni de changement de fonte au zoom.
- Rendu logiciel sur la seule fenêtre visible, X11 PutImage par bandes ;
  dessin événementiel, clipping au viewport et culling des objets.
  Agrandissements entiers par nearest-neighbor ; au zoom fractionnaire,
  l'échantillonnage donne inévitablement des pixels irréguliers. Détails
  masqués à des seuils fixes croissants (jamais réintroduits en dézoom).
- Fonte principale Cozette native 6×13 (ascension 10, descente 3), BDF
  **complète** avec métriques, avance et correspondance Unicode. Unscii-16
  pour les grands titres, Unscii-8 pour les numéros, Unscii-8-alt en comparaison
  sur la planche fixe ; versions HEX **complètes**. Glyphes Cozette Nerd
  utilisables directement (ex. liste U+F03A). Troncature par avance native ;
  pas d'agrandissement d'une microfonte pour les titres. Affectations encore
  provisoires à valider visuellement. Seuils monotones : micro < 0,65×,
  corps < 0,55×, titres < 0,40×.
- Patchbay : **une cellule graphique par paire physique**. Ordre vertical :
  titre, groupes Top, numéro Txx, prise, désignation Top, vraie cellule de
  mode TH/HN/N/etc., numéro Bxx, prise, désignation Bottom, groupes Bottom.
  Bandeaux contigus et indépendants par face/ligne, pair et famille ; couleurs
  indépendantes des câbles et aucune fusion par seule couleur. La hauteur suit
  ce contenu, avec séparateurs de cellules. Pas de direction universelle
  « source/destination » ; Front et Rear gardent les mêmes données physiques
  avec leur ordre propre. État de connexion distinct d'un signal actif.
  La référence utilisateur documente **seulement** T24–T13 de PB2 :
  Top UMC1820 L/R, TAPE L/R, FOCUSRITE OCTOPRE OUT 1–8 ;
  modes TH ×4 puis HN ×8 ; Bottom UMC1820 IN 1–4 et
  MACKIE CR1604 IN 5–12. T12–T01 restent sans données inventées
   dans la démonstration ; les documents réels restent l'autorité. Une baie
   réelle de 24 paires montre ses 24 paires simultanément dans le canvas ;
   clipping et zoom remplacent toute pagination artificielle.
- Primitives communes : surface, rectangles, lignes, courbes, glyphes Unicode,
  blits, sprites, 9-slice à bord répétitif et centre indépendant, clipping.
  Composition en `scene.rs`/`patchbay.rs`, rasterisation en
  `paint.rs`/`atlas.rs`/`font.rs`, présentation X11 en `main.rs`.
  Invalidation initiale par viewport complet et
  événement ; régions partielles uniquement si mesure utile. Couleurs
  sémantiques de `../config/theme.json` et palette câbles JSON distincte.
- **Atlas Wirebay central 512×512** dans `gfx/wirebay/` : source
  `wirebay.aseprite` avec slices nommées (pivots et centre 9-slice), PNG
  natif, manifeste JSON aux IDs sémantiques stables. Il couvre widgets,
  cadres, champs, onglets, scrollbars, icônes, connectiques et embouts.
  Un export hors exécution produit RGBA et manifeste ; rechargement manuel
  (`R`) sans recompilation ni surveillance des fichiers. Les fontes,
  thèmes et palettes restent indépendants. Assets neutres/recolorables
  pour les états fonctionnels ; pas de texture packer ni de skin engine.
- Widgets et cadres génériques provisoires du thème sombre officiel Aseprite
  (CC BY 4.0, attribution dans `gfx/aseprite/LICENSE.txt`), sans logos. PNG et
  XML sources conservés ; 14 définitions utiles reprises dans l'atlas
  Wirebay, RGBA native, pas de décodeur PNG/XML ni de moteur de styles au runtime.
  Principes de surface/clipping consultés dans Aseprite UI MIT et LAF MIT ;
  algorithmes réécrits en Rust, aucune reprise de code sous EULA.
- Cozette MIT (`gfx/glyphs/source/COZETTE-LICENSE`), Unscii public domain
  (`gfx/glyphs/source/UNSCII-README`). **Exclure unscii-16-full** (GPL).
  Génération hors exécution via `gfx/glyphs/compile.py` : tables complètes et
  accès par recherche Unicode, sans cache ni chargement différé.
- Chrome fixe compact inspiré des dimensions du thème Aseprite : marges
  2–3 px, espacements 1–2 px, zones de clic non rapetissées ; sidebar
  repliable/redimensionnable, viewport agrandi à 800×600. Pas de contrôles
  décoratifs qui suggèrent une action inexistante.
- Le document Rust existant est référencé en dépendance locale. `--open`
  charge et valide un projet réel. Le canvas commun doit composer tous les
  appareils (racks et libres), patchbays complètes, connexions et relations
  depuis ce document. Front, Rear et Split sont des projections, pas des
  documents concurrents. Historique transactionnel, sauvegardes répétées
  atomiques et validation métier couvrent les gestes d'édition ; les
  opérations non raccordées ne doivent pas apparaître fonctionnelles.
