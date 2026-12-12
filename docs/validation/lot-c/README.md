# Lot C — Scène bitmap et Miami

Base `5e5fb9f158a4ac43f1fae01747e9a4ca30339c77`, lot B accepté.
Le mandat du lot C fixe la taille des glyphes dans l’espace **logique**
et prévaut sur la taille écran du témoin B. Référence de couleurs :
[palette Miami](../../color_palette_miami.webp).

| Exigence | Résultat et preuve |
|---|---|
| C1 — Pan et zoom d’une scène bitmap | `Camera::pixel_rect` projette les deux bords ; `src/render/scene_text.rs` envoie des rectangles entiers au pixmap X11, avec découpe, sans bitmap de la scène entière. La fonte embarquée 5 × 7 a une métrique fixe par rôle (un point de fonte vaut 3 unités logiques pour un titre, 1 pour un détail). Le zoom agit sur tous les pixels ; le texte illisible disparaît. [À 1×](hardware-1x.png) · [à 2×](hardware-2x.png). |
| C2 — Grille, zones cliquables et coordonnées X11 | Les limites cumulées des douze subdivisions de rack sont arrondies avant de calculer les largeurs. Les ancrages de prises sont entiers ; le rayon extérieur est de 8 unités logiques. La zone de clic conserve une tolérance d’au moins 8 px pour une petite prise. Les cellules de mode Front partagent leurs limites avec le hit-test, et seuls les modèles normalisables l’exposent. Les très longues polylignes sont découpées en `f64` avant conversion X11 `i16`. |
| C3 — Split Rear/Rear | Le cache conserve à la demande une projection par panneau. Le test vérifie la réutilisation, l’invalidation d’un seul panneau et le glisser de label depuis son panneau de départ. Le [zoom de gauche](rear-rear-zoom.png) laisse le panneau de droite [inchangé](rear-rear.png). |
| C4 — Miami et thème externe | Miami est la seule base intégrée. Les rôles sRGB et les dix couleurs automatiques sont centralisés dans `src/theme.rs`. [Miami](miami-preferences.png) · [rechargement](theme-reloaded.png) · [fallback](theme-fallback.png). |
| C5 — Couleurs explicites | Les index existants restent en place. `layout.device_palette` v13 conserve leurs RGB indépendamment du thème. Pour un projet historique, reprise des préférences locales d’époque, sinon des anciens RGB par défaut. Une palette personnalisée absente des fichiers disponibles ne peut pas être reconstituée. Les codes historiques des étiquettes sont conservés. |

## Thème externe

Créer `$XDG_CONFIG_HOME/wirebay/theme.json` (ou
`~/.config/wirebay/theme.json` si `XDG_CONFIG_HOME` est absent) :

```json
{
  "roles": { "canvas": "#123456", "chrome": "#19394C" }
}
```

Le fichier est lu à l’ouverture de l’application et via **Fichier →
Préférences → Recharger le thème**. Les clés de `roles` sont documentées
dans `src/theme.rs` ; les rôles absents héritent de Miami. Un tableau
optionnel `devices` de dix `#RRGGBB` remplace la palette automatique,
sans changer la palette explicite d’un projet. Un fichier invalide
revient à Miami et affiche le diagnostic dans Préférences. Le fichier
persiste d’une session à l’autre ; aucune surveillance en arrière-plan.

## Recette

- Base et Miami sur Lab replié : [avant à 1024 × 600](lot-a-1024.png),
  [après](lot-c-1024.png) ; [avant à 800 × 600](lot-a-800.png),
  [après](lot-c-800.png).
- À 1024 × 600, ouvrir deux copies de Lab avec `layout.rear_camera`
  réglé sur `{"origin":[784,0],"zoom":1.0,"auto_fit":false}` et
  `zoom: 2.0`. Le masque du titre Drawmer passe de **192 × 18** à
  **384 × 36** pixels d’encre ; le second masque est identique à un
  agrandissement du premier par plus proche voisin. Le menu reste à
  taille écran.
- Sur une copie Front à 1× (`front_camera.origin: [0,0]`), [survoler
  la première cellule](front-mode-hover.png), cliquer en `(195,168)`,
  enregistrer, cliquer dans l’interstice en `(209,168)`, réenregistrer.
  Seul le mode de la cellule cliquée change ; les 125 câbles sont
  identiques dans les JSON.
- Split Rear/Rear : `pane_faces: ["Rear","Rear"]`, `split: "SideBySide"`,
  `unfolded: [1,2,3,5,6,7]`. Pan initial `[0,0]` à `0.55×` à
  gauche et `[690,0]` à `0.45×` à droite. Survoler `(270,183)` et
  monter de deux crans dans le panneau gauche. **0 pixel différent**
  dans la région `417x511+585+58` du panneau droit.
- Sur Lab, recharger le JSON d’exemple, puis remplacer `#123456` par
  `#X00000` et recharger de nouveau. Le pixel de fond `(985,80)` vaut
  successivement `#0A0B1E`, `#123456`, `#0A0B1E`. Après sauvegarde, les
  125 câbles et les 72 modes sont inchangés ; le slot de couleur
  historique 2 contient toujours `#9EBDE3`.

Tests sur copie isolée : `cargo fmt --check`, `cargo check --locked`,
`cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`
(44 tests métier, 95 binaires), `cargo test --locked --no-default-features
--lib`, `cargo build --release --locked` : code 0. Le générateur de fixture
est vérifié dans l’arbre contenant `py_proto/`.

## Mesures release

Ryzen 7 2700X, Linux 7.2.15, Rust 1.99.0, serveur X11 local. Même
fixture Lab, même profil XDG de recette, cinq passages en alternance
avec `/usr/bin/time -v wirebay --bench-view --open
fixtures/wirebay-lab-base.wirebay.json` à 1024 × 600. Chaque mode mesure
120 dessins synchronisés. Voir les [données brutes](render.tsv) et le
[relevé de repos](idle.tsv).

| Mesure | Lot A remesuré | Lot C |
|---|---:|---:|
| Binaire | 4 118 792 o | 4 188 680 o |
| Premier dessin, médiane | 31,589 ms | 20,559 ms |
| Pic RSS client du banc, médiane | 7 800 Kio | 7 876 Kio |
| CPU client cumulé du banc, médiane | 1,53 s | 1,50 s |
| RSS au repos à 800 × 600 | 6 820 Kio | 6 760 Kio |
| Repos CPU / commutations volontaires, 3 × 3 s | 0 / 0 de plus | 0 / 0 de plus |
| Rear replié p50 / p95 | 2,004 / 5,121 ms | 1,728 / 6,373 ms |
| Rear tout déployé p50 / p95 | 2,564 / 3,596 ms | 2,356 / 3,437 ms |
| Split p50 / p95 | 2,556 / 3,919 ms | 2,565 / 4,171 ms |

Le délai p95 Rear replié monte dans cette série ; les relevés bruts
conservent la dispersion. Le binaire ajoute 69 888 octets (~1,7 %)
pour la scène et la validation de thèmes, sans dépendance ajoutée.
L’eCafé est indisponible. Le RSS ne mesure ni la mémoire serveur X11 ni
la VRAM. Les 125 câbles sont la charge du banc de rendu, pas une mesure
de latence d’entrée ni de construction du cache à froid.
