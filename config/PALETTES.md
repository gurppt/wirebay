# Wirebay — collection de palettes

À déposer à la racine du projet en extrayant cette archive. Les fichiers se rangent dans `config/themes/` et `config/cables/`. Aucun code, aucun fichier de préférences, aucune activation automatique.

- Thèmes UI : `roles` (24 rôles du schéma lot C) et `devices` (10 couleurs automatiques des appareils, conservées pour compatibilité). `devices` ne doit pas servir de palette de câbles une fois les sélecteurs séparés.
- Palettes de câbles : `cables` (10 RGB). Chargeur séparé à implémenter ou à vérifier lors du prochain chantier ; aucun changement de code ici.
- Conserver les couleurs physiques explicites des documents. Prévoir un contour contrasté pour les câbles noirs sur fond sombre.
- TR-808 : rouge #DD1201, orange #F47900, jaune #E3E007, crème #EDEACB, anthracite #2A2720 prélevés dans la référence. Rouge d'erreur éclairci #FF5035, attente #F5B968, sélection de surface orange brun. Pas de glow.
- Les cinq premiers aperçus non distribués (retro, amber, terminal, industrial, paper) sont reconstitués d'après les palettes de la conversation ; les rôles manquants de la série 2 sont complétés par des couleurs cohérentes. Les fichiers existants sont conservés sauf 808 et compléments de rôles.
- Les quatre palettes de câbles d'accessibilité sont dérivées des couleurs des appareils des thèmes correspondants. Elles ne constituent pas une certification d'accessibilité ; compléter les états par des symboles et labels.
- Les couleurs sont des interprétations des références, pas des mesures de fabricants. JSON vérifiés, pas de test dans le binaire.

Extension Harmonies : 8 thèmes UI et 8 palettes de câbles supplémentaires. Total : 27 thèmes et 19 palettes.
