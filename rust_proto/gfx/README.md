# Assets bitmap

`glyphs/source/` conserve le BDF complet Cozette et les HEX complets
Unscii-8/8-alt/16 avec licences. `glyphs/compile.py` produit les tables `.bin`
complètes, triées par code Unicode, avec métriques natives et 16 rangées
bitmap au plus par glyphe ; chaque entrée occupe 41 octets. Pas de sous-ensemble
artificiel. `unscii-16-full` GPL n'est pas importée.

`aseprite/` conserve les PNG et XML officiels (normal/sombre) avec attribution
CC BY 4.0. `aseprite/compile.py` exporte la planche sombre native RGBA et le
manifeste limité aux 14 pièces utiles. Les sprites simples et les bordures
9-slice partagent la même planche. Le pipeline a besoin de Pillow seulement
pour l'export hors exécution.

`connectors/`, `icons/` et `devices/` accueilleront les sprites Aseprite
exportés en bitmap, facultatifs. Les connectiques P0 sont procédurales.
Pas de dépendance aux miniatures pour composer un appareil.
