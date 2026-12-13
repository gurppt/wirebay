# Wirebay prototype — règles permanentes

Lire `../AGENTS.md`, `../SPEC.md`, `../STATUS.md`, `SPEC.md` et `STATUS.md`.
Le mandat utilisateur courant prévaut. Les mockups approuvés dans
`../brief/wirebay_mockup/` fixent la hiérarchie et la composition visuelle.

- Ce prototype remplace la **présentation**, pas le métier Rust. `Project` est
  l'unique document ; rechercher d'abord dans Wirebay 1 les géométries, gestes,
  validations, transactions et simulations existants. Une extraction du métier
  hors `rust_proto/` exige un commit séparé et la préservation de Wirebay 1.
- `main.rs` reste un point d'entrée de moins de 100 lignes. Séparer état,
  historique, événements X11, dessin, géométrie et outils selon leur
  responsabilité. Viser 100–300 lignes par module, reconsidérer à 500 et ne
  dépasser 800 qu'exceptionnellement ; données générées et tests exceptés.
  Ne pas déplacer un monolithe intact ni créer des fichiers vides.
- Un canvas commun représente tous les racks, appareils libres, faces,
  patchbays et câbles du document ; le dessin et le pointage partagent les
  mêmes coordonnées. La baie Samson montre ses 24 paires sans pagination
  artificielle. Préserver les IDs physiques, assemblages et propriétés.
- Les manipulations documentaires ont validation, historique cohérent,
  sauvegarde atomique et protection contre la perte de données. Aucune
  écriture implicite dans les préférences ou le projet d'origine.
- X11 événementiel, culling, clipping et mémoire bornée ; interface utilisable
  à 800×600 et 1024×600. Réutiliser l'atlas Aseprite et ses IDs sans écraser
  les assets utilisateur. Aucune nouvelle infrastructure disproportionnée.
- Grouper les modifications et leurs tests ; employer Xvfb si disponible,
  sinon prévenir avant de contrôler l'écran. Avancer de manière autonome vers
  une livraison significative, sans arrêt ou validation à chaque détail.
- Préserver `py_proto/` et les modifications personnelles hors prototype.
  Tenir `STATUS.md` honnête et concis (acquis, limites, prochain ensemble).
