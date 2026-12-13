# Wirebay — règles de travail

## Sources actives
Lire ce fichier, `SPEC.md` et `STATUS.md` à la reprise. Le mandat utilisateur courant prévaut sur ces fichiers. SPEC décrit le produit ; STATUS décrit les acquis, limites et le prochain lot. Le code et les tests établissent l'implémentation réelle, pas la conformité à eux seuls.

Les anciens briefs, addendums, registres d'exigences, audits et rapports sont historiques. Ne les ouvrir que pour résoudre une question précise non couverte par les sources actives. Ne pas réintroduire une exigence abandonnée. Le prototype `py_proto/` est une référence fonctionnelle et ergonomique, pas une architecture à porter ligne à ligne.

## Méthode et budget
- Pour une tâche locale : identifier le chemin d'exécution pertinent, lire les fichiers nécessaires, modifier, tester, livrer. Pas de balayage général ni de plan détaillé systématique.
- Réutiliser les mécanismes métier et graphiques existants. Pas de refactorisation spéculative, de couche parallèle, de dépendance superflue ni de réécriture sans bénéfice concret.
- Une seule passe de revue ciblée du diff ; approfondir uniquement si un risque concret ou un échec le justifie. Ne pas lancer plusieurs agents d'audit par défaut.
- Ne pas relire les mêmes fichiers sans raison ; rechercher un symbole puis lire sa définition et ses appelants pertinents. Limiter les sorties de commandes au résultat utile ; consulter le détail en cas d'échec.
- Ne pas répéter les tests, builds, captures ou benchmarks qui viennent de réussir sur le même état du code. Ne pas répéter l'intégralité du contexte dans les réponses.
- Ne pas demander d'arbitrage pour une décision locale réversible couverte par SPEC. Signaler les vrais conflits de périmètre, risques de perte de données ou régressions significatives.

## Qualité et Potato First
Rust natif, architecture claire, noms précis, fonctions et modules proportionnés. Préserver IDs, transactions, undo/redo, validation, persistance atomique et moteur métier. Séparer document, présentation et simulation. Éviter les états redondants et supprimer les chemins devenus inutiles après vérification de leurs usages.

Cible : eCafé/Atom et machines très modestes, interface confortable à 800 × 600 et 1024 × 600. Préserver X11 léger, rendu événementiel, RAM/CPU/VRAM/I/O bornés, démarrage rapide et absence de travail inutile au repos. Pas de polling, effets décoratifs coûteux, gros frameworks ou caches non bornés. Toute augmentation notable du coût doit avoir un bénéfice fonctionnel. Pas d'optimisation spéculative : mesurer avant de complexifier.

## Validation proportionnée
- Correction locale : formatage, compilation ciblée si possible, tests directement concernés et une vérification manuelle/graphique si nécessaire. Ajouter un test de régression si pertinent.
- Changement transversal ou frontière de lot significative : `cargo fmt --check`, `cargo check --locked`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, release si nécessaire. Tests core sans desktop si le métier est touché.
- Recette graphique complète, campagnes de benchmarks et profilage matériel : regrouper au lot F, sauf risque de performance ou de rendu concret nécessitant une mesure ciblée immédiate. Une capture utile vaut mieux qu'une série redondante.
- Ne jamais déclarer une vérification non exécutée comme réussie. Distinguer station Ryzen, serveur X11 et matériel Atom réel.

## Git et données
Vérifier l'état du dépôt avant modification. Préserver les modifications préexistantes, données utilisateur et `py_proto/`. Ne pas supprimer de fichier inconnu, écraser de préférences ni faire de force push. Commits cohérents ; push sur la branche convenue lorsque demandé. Ne pas inclure de fichiers personnels ou caches dans Git.

À la livraison, mettre à jour uniquement STATUS (état, prochain lot, limites, hash si disponible), sans réécrire SPEC sauf décision produit. Rapport bref : changements, tests réellement exécutés, limites, commit/push. Ne pas créer de registre d'exigences ni de rapport parallèle par défaut.
