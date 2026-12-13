# Wirebay Graphic Prototype — direction P0

Prototype graphique Rust/X11 autonome ; Wirebay 1 est gelé à `5db6c72`.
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
- Patchbay : 24 paires, groupes Top/Bottom indépendants et contigus par
  appareil/famille, numéros physiques et canaux distants individuels,
  rôles et normalisation, témoins de prise/signal. La hauteur suit ce contenu.
- Primitives communes : surface, rectangles, lignes, courbes, glyphes Unicode,
  blits, sprites, 9-slice à bord répétitif et centre indépendant, clipping.
  Composition en `scene.rs`, rasterisation en `paint.rs`/`atlas.rs`/`font.rs`,
  présentation X11 en `main.rs`. Invalidation P0 par viewport complet et
  événement ; régions partielles uniquement si mesure utile. Couleurs
  sémantiques de `../config/theme.json` et palette câbles JSON distincte.
- Widgets et cadres génériques provisoires du thème sombre officiel Aseprite
  (CC BY 4.0, attribution dans `gfx/aseprite/LICENSE.txt`), sans logos. PNG et
  XML sources conservés ; 14 définitions utiles extraites hors exécution,
  RGBA native, pas de décodeur PNG/XML ni de moteur de styles au runtime.
  Principes de surface/clipping consultés dans Aseprite UI MIT et LAF MIT ;
  algorithmes réécrits en Rust, aucune reprise de code sous EULA.
- Cozette MIT (`gfx/glyphs/source/COZETTE-LICENSE`), Unscii public domain
  (`gfx/glyphs/source/UNSCII-README`). **Exclure unscii-16-full** (GPL).
  Génération hors exécution via `gfx/glyphs/compile.py` : tables complètes et
  accès par recherche Unicode, sans cache ni chargement différé.
- P0 est une maquette statique, sans moteur métier, interactions d'édition,
  simulation ou persistance. Ne pas engager P5 avant validation graphique.
