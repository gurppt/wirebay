# Wirebay Graphic Prototype — P0

Lancer depuis `rust_proto/` :

```sh
cargo run --release --locked -- --width 1024 --height 600
cargo run --release --locked -- --width 800 --height 600
```

X11 TrueColor 24 bits / stockage 32 bits requis. Molette : zoom sous pointeur ;
glisser gauche/milieu : pan ; `1` : cadrage initial ; `+`/`-` : zoom central ;
`Q`/Échap : fermer. Menus et planche de widgets **statiques**.
`--theme ../config/themes/NOM.json` et `--cables ../config/cables/NOM.json`
permettent de visualiser les palettes existantes. Aucun fichier utilisateur
n'est écrit. `WIREBAY_PROTO_TIMING=1` journalise chaque redraw sur stderr.

Les captures réelles X11 de la scène et du détail sont dans `shots/`.
Le zoom 1×/entier privilégie la grille bitmap nette ; le cadrage global 800 px
requiert ≈73 % et les glyphes fractionnaires y sont irréguliers : **limite
ouverte, non validée esthétiquement**. Ce programme est une maquette statique
sans métier, sauvegarde ni éditeur.
