# Wirebay — prototype bitmap Rust/X11

Depuis `rust_proto/` :

```sh
cargo run --release --locked -- --open ../fixtures/wirebay-lab-base.wirebay.json
```

`--width 800 --height 600` change la taille de fenêtre ; `--theme` et
`--cables` chargent un JSON existant ; `R` recharge l'atlas Aseprite.
Le studio affiche les racks, appareils et câbles du document ; les onglets
REAR/FRONT projettent la même géométrie. Cliquer sur un rack dans la barre
latérale le cadre. Molette : zoom ; glisser le fond : pan. À zoom de travail,
glisser une prise vers une autre pour connecter/repatcher ; déposer un câble
simple sur le fond vide pour le débrancher. Cliquer sur une cellule de mode
pour parcourir les modes permis ; Ctrl+Z/Ctrl+Y annule/refait.

Ctrl+S crée une copie **uniquement si** `--save-as /chemin/nouveau.wirebay.json`
est fourni : le fichier existant, y compris le document ouvert, n'est jamais
remplacé. Une copie déjà créée ne peut pas être enregistrée une deuxième fois
dans la même session ; ce fonctionnement est provisoire. Q/fermeture avertit
avant de perdre des modifications. Ne pas traiter ce prototype comme un
éditeur complet ; voir `STATUS.md` pour les limites réelles.
