# Wirebay Lab — base native v12

[`wirebay-lab-base.wirebay.json`](wirebay-lab-base.wirebay.json) contient **33 modules, 489 prises, 125 câbles physiques permanents Rear et six racks**. L’ouvrir depuis **Fichier → Ouvrir**, ou avec `wirebay --open fixtures/wirebay-lab-base.wirebay.json`, dans une version de Wirebay qui accepte les racks v9 et les prises Front des modules `Hardware`. La vue initiale est Rear, en cadrage automatique, avec les relations synthétiques repliées ; Maj+F déploie les connexions des appareils sélectionnés, ou un clic sur ×N déploie les deux appareils de la relation.

Source unique : [`00_Studio_base.json`](../py_proto/wirebay_studio_presets/00_Studio_base.json), Wirebay Lab 0.5.1. Le générateur est propre à cette fixture.

| SHA-256 | Empreinte |
|---|---|
| Source Lab | `bf97f985214dc9a4de81703e195bca0290ea7556bb116cb7a06c32a06c6bdee9` |
| Fixture native | `fe3c2353ad6e5c84a9bb6393e654012168cd8e6ea0156d43b1dabad49d3ee7ab` |

## Correspondance

| Donnée Lab | Représentation native |
|---|---|
| ID, nom du module | ID numérique = rang dans `modules` à partir de 1 ; ID Lab gardé comme `alias`, nom inchangé |
| ID, label de prise | ID Lab conservé, préfixé `front-` pour la face Front ; les labels sont copiés à l’identique |
| `RTnn`, `RBnn`, `FTnn`, `FBnn` des trois Samson | `rear-top-n`, `rear-bottom-n`, `front-top-n`, `front-bottom-n`, sans zéros initiaux ; 24 paires par baie |
| `Fnn` et `Rnn` du panneau XLR | `front-top-n` et `rear-top-n` ; baie traversante de 8 positions, avec continuité native |
| Port `both` | Rear s’il est câblé en permanence (`mini:MAIN01`, `mini:MAIN02`), Front sinon (sources, pédales et entrées de la petite Mackie). Chaque prise garde une seule identité physique. |
| Câble permanent | ID = rang dans `cables` à partir de 1 ; extrémités dans l’ordre Lab, 125 cordons ordinaires, groupe `Lab — permanent`, provenance `Demo` |
| Normalisation | 22 `HN` → `HalfNormal` (PB1 paires 1–4 et PB2 paires 1–18) ; 50 `TH` → `Thru`. La continuité est calculée selon le profil natif de la baie. |

Les prises portent les types du Lab ; seules les graphies `XLR-F` et `XLR-M` deviennent `XLRF` et `XLRM`. `Combo`, `ADAT` et `XLR` sans genre restent des libellés sans fiche native déduite. Les fiches renseignées sont déduites du modèle Lab ou marquées à vérifier. Les 125 longueurs restent inconnues (`length_mm: null`) : le mètre et la flèche de `45` du Lab sont des paramètres génériques. La fixture documente le banc, sans qualification constructeur ni inventaire d’achat.

## Racks

ID du cadre = indice Lab + 1. Chaque rack est déplié, déverrouillé et garde ses modules dans l’ordre de la source. Les étages sont calculés par Wirebay. Les cotes `u` du Lab sont reprises dans `panel_units` ; la hauteur augmente si nécessaire pour accueillir les prises. Les couleurs sont choisies dans la palette native. Le PRE-73 est en demi-largeur, MicroVerb, moniteurs, DI et petites sources en tiers, pédales en quarts ; la source DAW à huit prises conserve sa pleine largeur.

| Rack | Modules | Origine | Encombrement calculé |
|---|---:|---|---|
| Patch / conversion | 7 | `[0, 0]` | 744 × 916 |
| Dynamics | 8 | `[784, 0]` | 744 × 700 |
| Tape / FX | 2 | `[784, 740]` | 744 × 270 |
| Desktop | 9 | `[1568, 0]` | 744 × 678 |
| Hidden DI | 2 | `[1568, 718]` | 744 × 122 |
| Pedalboard | 5 | `[1568, 880]` | 744 × 208 |

## Simulation et états non convertis

La base Lab ne démarre avec aucune source active. Les 117 routes dirigées natives incluent les routes agrégées de l’OctoPre avec `ad_da: true` ; les bus Main et Phones Mackie sont déclarés comme des sommations. L’ADAT reste agrégé, sans détail par canal ni émulation du DAW. Les Channel Access de la CR1604 suivent le rôle de sortie et les routes du Lab, sans modélisation d’insert. Les liaisons internes réciproques des DI et du panneau de pédales ne sont pas représentables par les routes natives entrée → sortie : leurs prises passives et leur câblage permanent sont conservés.

Les six états Lab restent décrits et disponibles dans les [fichiers du prototype](../py_proto/wirebay_studio_presets/README.txt). Leurs cordons supplémentaires, injections de signal et réglages ne sont pas rappelables dans cette base.

| État Lab | Cordons supplémentaires |
|---|---:|
| 01 Tracking | 9 |
| 02 Mixing - 16 stems + print | 6 |
| 03 Mixing - tape | 6 |
| 04 Hybrid - 8 live + 8 returns | 17 |
| 05 Vocal pedal chain | 6 |
| 06 Tape playback | 2 |

## Reproduction et contrôle sans X11

Depuis la racine du dépôt :

```sh
python3 tools/build_wirebay_lab_fixture.py           # régénère
python3 tools/build_wirebay_lab_fixture.py --check   # compare octet pour octet
cargo build --locked --no-default-features --lib
scratch=$(mktemp -d)
rustc --edition=2021 -L dependency=target/debug/deps \
  --extern wirebay=target/debug/libwirebay.rlib \
  tools/check_wirebay_lab_fixture.rs -o "$scratch/check"
"$scratch/check" "$scratch/roundtrip.wirebay.json"
```

Le contrôle natif vérifie le chargement, les décomptes des deux faces et des normalisations, puis compare les révisions après sauvegarde et relecture.
