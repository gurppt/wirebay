# Lot A — Repli des connexions Rear

Base `449dab99590cfd2ab1c3b5450c34abf9fadb0735`. Le mandat de refonte
remplace le repli par paire par un repli par appareil. L’addendum 08
reste applicable pour NAV-01, le lien synthétique droit (CAB-02/03,
ROUTE-01) et l’exclusivité des rubans et voies individuelles (MP-01).

| Exigence du lot | Contrôle |
|---|---|
| A1 — Démarrage replié, une synthèse ×N par paire | Fixture Lab, [vue initiale](01-folded.png), [survol](02-hover-relation.png) ; `L` laisse la vue identique. Sur [un fichier v11 qui masquait les synthèses](07-legacy-badge.png), un clic sur ×N a déployé les appareils 1 et 15. |
| A2 — Appareil seul, sélection mixte, raccourci et menu contextuel | [Maj+F](03-one-unfolded.png), [menu](04-context.png), tests `connection_fold_*`. Dans une sélection mixte, tout se déploie ; si tous sont déjà déployés, tout se replie. |
| A3 — Pas de double dessin | Une paire dont au moins un appareil est déployé quitte l’index de badges visible. `rear_geometry` émet chaque branche par ID de câble et indice de branche ; le ruban remplace ses voies. Le test `two_deployed_multipairs_keep_their_own_ribbons_after_selection_and_reopen` exerce le cache chaud, l’assemblage, l’annulation et le rétablissement. |
| A4 — Désélection, sauvegarde et réouverture | [Après désélection](05-several-unfolded.png), [après réouverture](06-800x600.png). Les 125 câbles, les 72 modes, le stock, les sources et les tests sont identiques dans les JSON avant et après. Test de lecture v11 et d’écriture v12. |

`src/app/rear.rs` et `src/app/rear_geometry.rs` partagent l’index de
connexions Rear. `src/document/project.rs` conserve l’état dans
`ProjectLayout`. À la lecture v11 ou antérieure, une paire ouverte
déploie ses deux appareils : d’autres connexions de ces appareils
peuvent donc devenir visibles. Une relation suspendue reste repliée.
L’ancien champ `show_rear_links` n’influe plus sur l’affichage.
Le `Document` et son historique métier ne sont pas modifiés par le geste.

## Reproduction X11

Ouvrir une copie de `fixtures/wirebay-lab-base.wirebay.json` avec
`wirebay --open`, à 1024 × 600, profil XDG neuf, vue Rear globale.
Dans la fenêtre native de la capture :

1. Survoler le badge en `(582, 165)` ; les deux panneaux correspondants
   sont signalés. Appuyer sur `L` et constater l’absence d’effet.
2. Cliquer sur le fond du BSS DPR-404 en `(670, 176)`, puis `Maj+F`.
3. Ajouter le BSS DPR-504 à la sélection avec `Ctrl+clic` en `(686, 211)`.
   Ouvrir le menu contextuel au premier point. `Échap` le ferme ; le
   rouvrir, puis choisir « Déployer / replier les liens » en `(695, 325)`.
4. Cliquer dans le vide en `(913, 532)`, enregistrer avec `Ctrl+S`.
   Vérifier `layout.unfolded: [6, 7]`. Fermer puis rouvrir à 800 × 600.

## Vérification et mesures

Copie isolée du lot : `cargo fmt --check`, `cargo check --locked`,
`cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`
(43 tests métier et 87 binaires), `cargo test --locked --no-default-features --lib`
(43 tests) et `cargo build --release --locked` :
code 0. `python3 tools/build_wirebay_lab_fixture.py --check` : code 0
dans l’arbre de travail, où la référence `py_proto/` est disponible.
La revue indépendante a relevé l’ancien masquage global et un cache
non invalidé aux changements de multipaire ; ces deux points ont été
corrigés avant la dernière compilation.

Banc : `/usr/bin/time -v wirebay --bench-view --open fixtures/wirebay-lab-base.wirebay.json`.
Release X11 sur AMD Ryzen 7 2700X, 1024 × 600, 120 images synchronisées
par mode. Un passage avec démarrage au premier dessin synchronisé à
42,5 ms et pic RSS de 8 052 Kio. Le banc de déplacement mesure un bloc, pas le déplacement d’un
rack complet.

| Mode | p50 (ms) | p95 (ms) |
|---|---:|---:|
| Rear replié | 1,950 | 4,412 |
| Rear un appareil déployé | 2,008 | 14,104 |
| Rear tout déployé | 2,504 | 2,998 |
| Front | 1,354 | 1,949 |
| Split | 2,542 | 3,638 |
| Matrice, défilement | 1,027 | 1,257 |
| Déplacement d’un bloc | 2,133 | 2,449 |

Client au repos à 800 × 600 : 6 868 Kio RSS, pic 8 072 Kio ; aucun
changement dans les 2 ticks CPU et 45 commutations volontaires sur
3 s sans entrée. Binaire de 4 118 792 octets ; `ldd` relève `libc`,
`libm` et `libgcc_s`. Les pointes X11 varient.
eCafé indisponible ; VRAM, allocations, latence d’entrée, brassage,
déplacement de rack, zoom et changement de thème ne sont pas mesurés ici.
L’épaisseur commune des câbles et rubans (CAB-02/03) relève du lot D ;
Miami et la grille logique relèvent des lots B–C.
