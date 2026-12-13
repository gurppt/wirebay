# Atlas Wirebay

`wirebay.aseprite` est la **source éditable** 512 × 512 px ; `wirebay.png`
est son export RGBA, `wirebay.json` le manifeste des slices nommées,
`wirebay.rgba` la copie native lue par le prototype. Les trois derniers
fichiers sont versionnés avec la source pour un démarrage sans Aseprite ni
décodeur PNG au runtime.

Dans Aseprite :

1. Modifier les pixels, dimensions, couches et **slices nommées** dans
   `wirebay.aseprite`. Le nom de la slice est l'identifiant du widget
   (`button.normal`, `port.trs`, etc.) ; garder les identifiants utilisés par
   l'interface. Placer un pivot sur les prises/embouts ; utiliser le **centre
   9-slice** pour les cadres redimensionnables. Les quatre marges viennent
   de la zone entre le rectangle de la slice et son centre. Le manifeste
   conserve aussi les pivots relatifs à la slice.
2. Enregistrer la source et exporter **l'image entière**, sans recadrage ni
   redimensionnement, sous `wirebay.png` en 512 × 512. En ligne de commande,
   si Aseprite est installé : `aseprite -b wirebay.aseprite --save-as wirebay.png`.
3. Depuis `rust_proto/` : `python3 gfx/wirebay/export.py` (Pillow requis
   **uniquement pour cet export**). Ce script lit directement les slices
   du `.aseprite`, valide les dimensions/centres et produit le JSON et le
   RGBA sans retoucher la source ni le PNG.
4. Dans l'application lancée, appuyer sur **R**. Aucun redémarrage, aucune
   recompilation et aucune surveillance des fichiers ; si l'export est
   invalide, l'ancien atlas reste chargé et l'erreur s'affiche en bas.

`--gfx /chemin/vers/dossier` permet de charger un dossier d'atlas distinct.
Les fontes sont sous `gfx/glyphs/`, les thèmes et palettes de câbles sous
`../../../config/` : ne pas leur incorporer de couleurs fonctionnelles dans
les sprites. Les connectiques, états et décorations ajoutés au départ sont
des **placeholders neutres** à remplacer librement.

Les éléments UI initiaux proviennent du thème sombre officiel Aseprite,
CC BY 4.0 : licence, attribution et sources d'origine dans
`../aseprite/`. `build.py` ne sert qu'à **ensemencer** l'atlas : il refuse
de remplacer une source existante sans `--replace-seed` ; ne pas le lancer
sur vos graphismes personnalisés.
