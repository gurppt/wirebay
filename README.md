# Wirebay

Atelier de câblage de studio natif Linux/X11. Rear affiche des relations agrégées et révèle les cordons à la demande. Front permet de brasser les baies avec des cordons droits. La matrice raccorde les ports des appareils aux prises arrière des patchbays. Toutes les vues partagent la même installation.

## Lancer

Il faut Rust/Cargo, un éditeur de liens système et une session X11 TrueColor. Wirebay utilise Terminus ou les fontes bitmap X11 si elles sont disponibles. Des glyphes intégrés couvrent le fonctionnement autonome sans paquet de fontes.

```sh
cargo run --release --locked
cargo run --release --locked -- --empty
cargo run --release --locked -- --studio
cargo run --release --locked -- --dense-console
cargo run --release --locked -- --open studio.wirebay.json
```

La démo démarre avec 102 cordons arrière, dont 20 exemples raccordés à PB-01. `--studio` charge les 82 affectations historiques. `--dense-console` ajoute 14 connexions d’essai, pour un total de 116 cordons arrière.

**+ PB** ajoute une patchbay TRS de 1 à 256 paires, avec 24 proposées par défaut. **+ Module** ouvre la bibliothèque, y compris dans un document vide. **Suppr** retire l’appareil sélectionné et ses cordons en une opération. **Ctrl+Z** les restaure avec leurs identifiants, leurs modes et leur placement. Sélectionner la baie et presser **F2** pour modifier son nom, son alias technique, son fabricant et son modèle, sa couleur ou son orientation Rear. Les onglets **Normalisation** et **Étiquettes** éditent les paires et les rangées. **Maj+clic** étend une plage de paires, **Ctrl+clic** inverse une paire. **Sauver modèle…** ajoute un modèle réutilisable à la bibliothèque.

## Câbler et brasser

| Action | Geste |
|---|---|
| Passer d’une face à l’autre | Boutons **REAR** et **FRONT**. Chaque face conserve son propre cadrage |
| Voir les deux faces | **SPLIT**. Le menu Vue choisit côte à côte ou haut/bas. Glisser la séparation. **REAR** ou **FRONT** maximise la face, **SPLIT** rétablit la disposition |
| Régler une paire | Cliquer sa case centrale en Front pour parcourir **?**, **T**, **HN**, **N**. La barre d’état indique la continuité normale |
| Naviguer | Molette pour zoomer autour du pointeur, bouton du milieu pour déplacer la vue, **F** pour recadrer |
| Identifier un cordon arrière | Survoler une prise câblée pour afficher le même identifiant aux extrémités. Sélectionner un module affiche les identifiants de ses cordons, regroupés quand les prises sont serrées |
| Déplier une relation | Cliquer son compteur **×N** dans Rear. **Maj+clic** sélectionne ses cordons. **L** masque ou réaffiche les liens agrégés |
| Câbler dans la matrice | **MATRICE**. Choisir la baie et la rangée, puis cliquer une cellule libre. **Maj+flèches** sélectionne plusieurs ports, **Entrée** connecte la plage de gauche à droite et **Suppr** retire la connexion simple visée |
| Créer un cordon | Cliquer deux prises libres de la même face, ou glisser de l’une à l’autre |
| Repatcher | Glisser une fiche occupée vers une prise libre compatible. Relâcher sur le fond de la même vue débranche. Ctrl+Z rebranche. Échap ou une cible invalide annule |
| Connecter ou repatcher par adresse | Clic droit sur une prise ou **J** depuis la prise. Saisir par exemple `FX01_T04` puis **Entrée** |
| Sélectionner les cordons | Cliquer une prise câblée ou un trait déplié. Un rectangle prend les modules entièrement englobés, à défaut les prises, puis les traits traversés et les compteurs inclus. **Maj** ajoute ou retire les éléments |
| Éditer les propriétés | **C** parcourt les couleurs. **F3** ou le menu contextuel ouvre les propriétés de la sélection. **Suppr** retire les cordons |
| Ajuster un tracé Rear | Déplier la relation et faire un clic droit sur le câble. Ajouter une poignée et la glisser. Glisser le label le long de la voie. Le menu permet de réinitialiser le dessin |
| Panneaux | **N** ouvre ou ferme le panneau droit. **T** replie ou rouvre le parc. Glisser le bord du panneau droit pour le redimensionner |
| Conteneurs | Sélectionner des modules puis **Ctrl+G**. Glisser le titre ou cliquer sur son signe pour replier. Les commandes de cadre sont dans **Édition** et **Objet** |
| Historique | **Ctrl+Z** annule et **Ctrl+Maj+Z** rétablit. Les deux faces partagent l’historique |
| Manipuler un module arrière | Glisser le corps pour le déplacer et **R** pour le pivoter. Le clic droit ouvre les actions et la palette. **C** parcourt les couleurs |
| Déplacer plusieurs modules arrière | **Ctrl+clic** sur les modules ou dans le parc, puis glisser un module sélectionné. **Ctrl+Z** annule le déplacement groupé |
| Câbler une plage arrière | Sélectionner les prises, puis glisser depuis cette sélection vers une prise de départ de la baie ou utiliser **J**. **G** alterne libres et contigu |
| Créer un insert en Y arrière | **Y**, puis choisir l’insert TRS et les prises Send et Return. Les jacks passifs TRS acceptent les branches mono TS. Un identifiant couvre les trois fiches |

Les étiquettes Front reprennent celles des jacks arrière correspondants. Les prises restent distinctes et un cordon appartient à une seule face. Les modes réels du rack démarrent à **?** et peuvent être saisis par paire.

**Vue → Icônes de connectique** bascule entre les sprites à taille native et les points dans Rear, Front et le split. Le sprite éclairé suit le pointeur. Les points restent utilisés au zoom d’ensemble si les prises sont trop rapprochées pour les sprites.

Les alias sont uniques. Les nouvelles baies prennent `PB01`, `PB02` et les suivants. `FX01_T01-08` parcourt la rangée haute dans l’ordre croissant et `FX01_T08-01` dans l’ordre décroissant. `PB03_T01-06,PB02_B23-24` résout huit prises dans cet ordre. `T01-T08` et les anciennes adresses comme `PB01T04` restent acceptées. `R:` ou `F:` précise la face. Une erreur laisse tout le lot intact et **Ctrl+Z** annule un lot validé.

## Matrice

Choisir une baie et sa rangée **Top** ou **Bottom**. Cliquer sur un titre d’appareil replie ses prises. **Maj+clic** sur les noms de prises étend une plage et **Ctrl+clic** compose une sélection non contiguë. Glisser les noms vers une colonne prévisualise un câblage dans l’ordre physique. **J** ouvre la saisie par adresse pour la sélection.

Glisser un rectangle dans les cellules ou utiliser **Ctrl+clic** pour sélectionner des câbles. **Ctrl+A** prend les câbles des appareils affichés sur la rangée active. **Ctrl+flèches** déplace le groupe, **Suppr** le retire et **Ctrl+Z** annule le lot. Un déplacement bloqué indique le cordon qui occupe la destination.

## Raccourcis

**F10** et les flèches parcourent les menus. **Alt+M** ouvre Module. Dans **Ctrl+K**, **Entrée** capture le nouveau raccourci et une seconde pression confirme le choix, avec désaffectation explicite en cas de conflit. **Ctrl+Entrée** applique le brouillon. **Échap** quitte sans appliquer. Le profil est stocké dans `$XDG_CONFIG_HOME/wirebay/shortcuts.json` ou `~/.config/wirebay/shortcuts.json`.

**Fichier → Préférences** règle la palette commune de dix couleurs, quatre longueurs favorites en mètres et les effets visuels. **C** avance chaque module sélectionné d’une couleur. Le panneau **Couleurs** et la palette du menu contextuel appliquent une teinte à toute la sélection. **Ctrl+Z** annule le changement collectif. Les câbles et étiquettes automatiques suivent leur module de référence. Les réglages sont dans `$XDG_CONFIG_HOME/wirebay/preferences.json` ou `~/.config/wirebay/preferences.json`.

## Bibliothèque

**+ Module** ouvre les modèles intégrés et les variantes JSON locales. Taper **/** pour chercher par nom ou fabricant. La catégorie **Mes modèles** affiche les variantes locales. L’éditeur comporte trois onglets pour la définition, la connectique et les relations internes. **+ Série** crée des prises numérotées. **Appliquer au studio** vérifie les prises câblées avant de modifier l’instance. **Installer un exemplaire** crée une instance distincte. La bibliothèque est enregistrée dans `$XDG_DATA_HOME/wirebay/devices/` ou `~/.local/share/wirebay/devices/`.

## Enregistrer une installation

Dans **Fichier**, **Enregistrer** demande un chemin la première fois. **Enregistrer sous…** crée une autre copie et confirme le remplacement si le fichier existe. L’extension proposée est `.wirebay.json`. **Ouvrir une installation…** valide le fichier avant de remplacer le document courant. Wirebay demande confirmation si l’ouverture ou la fermeture abandonne des modifications. **Ctrl+O** ouvre, **Ctrl+S** enregistre et **Ctrl+Maj+S** enregistre sous. **Parcourir** ou **Tab** ouvre le navigateur. Les flèches et **Entrée** choisissent un fichier ou un dossier. **Ctrl+A** sélectionne le chemin entier. Les derniers dossiers sont mémorisés par usage entre les sessions.

Le fichier conserve les appareils et leurs définitions installées, les cordons des deux faces, les normalisations, les étiquettes, la disposition et les tests de trajet. Wirebay écrit en version 6 pour les multipaires à fiches mixtes, leur stock ou les nouvelles sources stéréo. Les autres projets restent en version 5. À la réouverture, les sources sont disponibles et la simulation est en pause. L’historique repart de l’état enregistré.

## Presets de façade

Dans **Câblage → Presets de façade**, **Capturer** nomme le brassage courant. **Rappeler** (ou **Entrée** sur une ligne) remplace les cordons Front et les modes de paire, puis rétablit les états des routes internes capturées. **Ctrl+Z** annule l’ensemble. **Actualiser** remplace le preset sélectionné avec le brassage courant. Les presets sont enregistrés avec l’installation. Une prise manquante ou une route modifiée rend le rappel indisponible et le panneau indique la cause.

## Inventaire et étiquettes

Dans la matrice, **Ctrl+molette** ajuste la densité et **Ctrl+Maj+molette** la largeur des noms. **Vue → Ajuster la matrice à la largeur** privilégie l’affichage des 24 points. **G** bascule le saut des prises occupées pour le câblage groupé.

**Inventaire → Inventaire et stock** compare les câbles requis et possédés. Cliquer la cellule **Possédé** pour modifier la quantité. **Tab** et **Maj+Tab** valident et passent à la cellule suivante ou précédente. Utiliser **Ajouter** pour saisir une autre référence, avec ses fiches et sa longueur. La quantité saisie inclut les câbles installés. **Inclure les presets** calcule le maximum Front par référence sur les presets utilisables et le brassage courant. Les onglets **Tous**, **Arrière** et **Façade** filtrent les références. **Exporter achats** produit la liste globale des quantités manquantes. Les longueurs manquantes sont indiquées « À mesurer ». **Cordons** présente les identifiants et extrémités, et **Exporter CSV** enregistre une ligne par câble physique.

Cliquer une prise de patchbay puis **Inventaire → Éditer l’étiquette visée** pour personnaliser son texte, son groupe et sa couleur. **Automatique** retire la personnalisation. **Inventaire → Exporter les patchbays vers Stikbay…** liste les baies installées. Cocher les baies à exporter puis choisir un dossier. Pour une seule baie, la commande existe aussi dans son menu contextuel. Les étiquettes suivent l’ordre physique des prises et proviennent du câblage arrière ou de leur personnalisation. L’import Stikbay reste à valider.

## Multipaires physiques

Sélectionner des cordons arrière simples, éventuellement répartis sur plusieurs appareils, puis **Ctrl+M**. **F3** montre l’ordre, les fiches de chaque voie, la capacité et la longueur communes. Les fiches peuvent être mixtes et doivent être renseignées. Dans la liste, **R** inverse A/B pour la voie sélectionnée. Les voies supplémentaires apparaissent comme libres. **Ctrl+Maj+M** dissocie l’assemblage en conservant les cordons. Les relations déployées montrent les rubans des multipaires. Si un ruban traverserait un appareil, Wirebay affiche les trajets de ses voies.

**Inventaire → Multipaires physiques** permet de revoir, modifier ou dissocier un assemblage. **Voir la nappe** le développe temporairement dans Rear. Chaque assemblage compte pour une unité dans l’inventaire et ses voies gardent leurs IDs dans le CSV. Le CSV donne une quantité de zéro aux lignes de détail des voies. **Ctrl+Z** annule une création, une modification ou une dissociation.

## À propos

**Fichier → À propos de Wirebay** affiche le logo en ×3 et le texte du profil. Le texte de base est dans `gfx/about.json`. Pour le personnaliser dans une installation compilée, copier ce fichier dans `$XDG_CONFIG_HOME/wirebay/about.json` ou `~/.config/wirebay/about.json` et modifier le champ `text`. Utiliser `\n` pour séparer les lignes. Le fichier est relu à chaque ouverture du panneau.

## Suivre un signal

Dans **Simulation → Ajouter source ou destination**, choisir un instrument. La source apparaît dans la vue active. MPC et boîte à rythmes offrent quatre sorties. En Front, une sortie se branche directement à la façade. **S** sur une sortie active ou retire sa source. Câbler la sortie et presser **Maj+S** pour lancer le calcul. La simulation colore les prises et les connexions traversées dans les deux vues. Au survol, la barre d’état indique le nombre de signaux, un passage indéterminé ou un conflit. Un mode de baie non renseigné produit un passage possible. Une relation interne doit être déclarée et activée dans le modèle pour transmettre un signal.

Sur Unix, **Simulation → Animer les signaux Front** active les marqueurs sur les cordons dont le sens est confirmé. Les trajets ambigus gardent leur surlignage statique. L’option démarre désactivée.

Dans **Simulation → Tests de trajet**, choisir **Nouveau**. Cliquer la sortie source, ajouter les passages dans l’ordre avec **Maj+clic**, puis cliquer la prise de destination. Saisir le nom et valider avec **Entrée**. Un clic sur le diagnostic centre la vue sur la prise concernée. Les tests sont enregistrés avec l’installation.

Sur la CR1604 originale, **Y** raccorde un Channel Access ou un Bus Insert à un Send et un Return. Un test attendu peut signaler **Retour d’insert interrompu** et centrer la vue sur la prise. Son survol présente séparément les signaux Send et Return. Les cordons simples à profondeur d’enfichage inconnue donnent un résultat indéterminé.

## Vérifier

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo test --no-default-features --lib --locked
cargo build --release --locked
target/release/wirebay --dense-console --bench-view
```

[État et reprise](docs/STATUS.md) · [Architecture](docs/ARCHITECTURE.md) · [Mesures](docs/PERFORMANCE.md) · [Provenance du matériel](docs/AUDIT.md)

### Traversées et câbles en Y

La bibliothèque propose dix patchbays de référence. L’ART P16 est une traversée passive XLR à une rangée. Ses prises femelles en Front correspondent une à une aux prises mâles en Rear. Les modes proposés dépendent du modèle.

En Rear, **Câblage → Y de distribution symétrique mono** demande la fiche commune puis les deux branches. Choisir la variante à brochage inconnu si le câble n’a pas été vérifié. Chaque Y possède un seul identifiant physique et compte une fois dans l’inventaire. Le simulateur distingue les branches d’un insert et signale les sorties actives en conflit sur une distribution passive.

L’onglet **Studio** garde les modifications en changeant de champ ou en sauvegardant. **Entrée** ajoute une ligne dans Notes. Les derniers dossiers de Fichier sont mémorisés par usage.

### Langues et paquets Linux

Les packs UTF-8 sont dans `locales/`. Le pack EN décrit les clés et variables attendues. Un pack utilisateur version 1 peut compléter les messages dans `$XDG_DATA_HOME/wirebay/locales/` ou `~/.local/share/wirebay/locales/`. Choisir son code dans **Préférences**. Les clés absentes utilisent l’anglais. Garder les mêmes variables `{nom}` et les mêmes champs `one` et `other`. Valider avec `wirebay --validate-locale chemin.json`. Les identifiants, adresses et noms saisis sont exempts de traduction. La couverture des anciennes modales et des diagnostics est encore partielle.

`tools/package-linux.sh x86_64-unknown-linux-gnu dist` prépare l’archive GNU 64 bits. Utiliser la cible `i686-unknown-linux-musl` pour l’archive 32 bits. Le workflow Linux teste les deux cibles de packaging et signe leurs fichiers SHA-256 sur tag avec le secret Ed25519 `WIREBAY_RELEASE_SIGNING_KEY` lorsqu’il est configuré. Il conserve les archives comme artefacts de CI.

Dans **Fichier → Mises à jour**, la recherche est asynchrone. La vérification au démarrage est facultative. Pour autoriser l’installation, placer la clé publique Ed25519 de confiance dans `$XDG_CONFIG_HOME/wirebay/release-key.pem` ou `~/.config/wirebay/release-key.pem`. L’installation vérifie la signature et la somme avant le remplacement. Une installation gérée par le système suit les mises à jour du gestionnaire de paquets. Pour restaurer le binaire précédent d’une installation locale, utiliser `tools/update-linux.sh rollback chemin/vers/wirebay`.
