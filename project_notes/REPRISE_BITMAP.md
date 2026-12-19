# Reprise bitmap — 19 décembre 2026

- Base `16956c1`. Repris le diff interrompu ; les modifications graphiques et données personnelles hors prototype sont conservées. Pas de nettoyage du working tree.
- Matrix : règles communes et recette Xvfb aux deux tailles consignées dans `rust_proto/STATUS.md` ; aucune nouvelle réécriture.
- État initial vérifié : tests Wirebay 1 (44 + 105), prototype (35), en mode verrouillé hors ligne.
- Éditeur : compatibilité câble partagée (`096c205`) et brouillon repris. Modèle portable distinct de l'instance ; application/undo atomiques, aperçu des routes. Xvfb 800/1024 : nom modifié et appliqué, undo/redo et sauvegarde d'une copie (`/tmp/opencode/wb-reprise/module-*`). Les ports des baies/sources spécialisées restent réservés.
- Préférences : décodage et découverte des collections partagés (`8e035a0`). La boîte bitmap écrit seulement ses quatre réglages lors d'un enregistrement demandé ; test Xvfb 800/1024, thème Paper au redémarrage, épaisseur et préservation de la langue/longueurs dans un dossier portable isolé (`prefs-*.png`).
- Simulation : commandes ON/OFF par prise et pour sources stéréo typées, propagation partagée mise en cache, marqueurs sur Canvas/Split et détail de baie. Xvfb 800/1024 : pixels à la source et à la destination, déconnexion, undo/redo et copie avec source persistée (`signal-*`). Pas d'animation des câbles.
- Suite : inventaire et exports.
