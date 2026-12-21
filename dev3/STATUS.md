# DEV3 — placements Front/Rear indépendants, en attente de validation

Base `2d13eac`. Lancer `cargo run --release --manifest-path dev3/Cargo.toml`
sans argument. La scène DEV3 fixe les proportions et les interactions.
Le travail sur l’import expérimental est suspendu. L’ancien Lab sert
uniquement à identifier les appareils et leurs connectiques physiques.

- **Devices** : volet gauche de 200 px ouvert au démarrage. Racks et appareils
  libres en groupes repliables, avec compteurs et défilement à la molette.
  La sélection est partagée avec le canvas. `<<` replie le volet, l’onglet vertical
  `devices` du bord gauche le rouvre. Seules les vues en cadrage automatique
  sont réajustées. Alignement de la petite police corrigé pour les racks longs.
- **+ Library** : modale de taille fixe (744 × 458), déplaçable par le titre.
  Filtrer par catégorie ou par nom, sélectionner un modèle pour voir sa façade
  et ses prises, puis `Add to canvas` ou Entrée. La modale reste ouverte pour
  les ajouts successifs. La flèche, `Close` ou Échap la ferment sans annuler les ajouts.
  L’ajout cherche une place libre dans la vue active, privilégie les rangées
  de même hauteur et montre le nouvel exemplaire sans déplacer les autres.
- **Nom technique** : double-clic ou clic droit sur la ligne dans Devices, ou
  clic sur le nom en haut à droite de l’appareil. Saisie dans la barre de statut
  (8 caractères sur une pédale, 15 ailleurs), Entrée valide, Échap annule.
  Nom propre à l’exemplaire du canvas, partagé entre les vues, avec Ctrl+Z/Ctrl+Y.
  Sur la Samson, `N`, `HN`, `T` sont empilés entre les repères T et B.
- **Vues** : `SPLIT` sépare verticalement au clic gauche. Le clic droit ouvre
  le choix vertical/horizontal avec surbrillance au survol. Chaque vue indique
  sa face ; un cadre signale la vue active, ciblée par `FRONT`, `REAR` et `TIDY`.
  Un second clic sur `SPLIT` conserve la vue active et sa caméra. Son zoom
  s’affiche à droite de la barre supérieure. L’aide contextuelle est en bas de fenêtre.
- **UNLINK VIEW / LINK VIEW** : vues liées au démarrage (icône turquoise).
  `UNLINK VIEW` permet de déplacer et de ranger les appareils et les racks
  indépendamment sur chaque face (icône jaune). Les exemplaires, leurs noms,
  prises et câbles restent communs. Un ajout cherche une place libre sur chaque
  face ; une suppression retire l’exemplaire des deux. `LINK VIEW` recale Front
  en miroir du dernier placement Rear, même depuis Front. Ctrl+Z restitue le
  rangement Front indépendant ; Ctrl+Y rétablit la liaison.
- Glisser le corps pour déplacer ou insérer dans un rack.
  Un clic sur le corps ou la ligne sélectionne l’exemplaire (contour jaune) ; Suppr ou
  Retour arrière le retire avec ses connexions. Ctrl+Z restaure le tout,
  Ctrl+Y rétablit la suppression. Modifications en mémoire pour la session.
- `src/catalog.rs` : Drawmer DL241, Alesis 3630, Behringer UMC1820,
  Samson S-Patch Plus, Delay, Reverb, Fuzz et Distortion. Les quatre pédales
  partagent un gabarit 184 × 86, OUT TS à gauche et IN TS à droite en façade,
  dos sans prise. Seules Delay et Reverb sont présentes au démarrage.
- 50 tests release réussis : entre autres, choix de l’axe et focus en Split,
  ajouts successifs et trois gestes de renommage, filtres et isolation de la modale,
  cadrage simple et Split, transferts et pointage après défilement, insertion
  sans chevauchement sur les deux faces, câblage après déplacement, resynchronisation
  et historique des deux placements après ajout et suppression.
  Formatage, check, Clippy strict toutes cibles et build release vérifiés dans `dev3/`.
- Xvfb 800 × 600 et 1024 × 600 : zoom initial volet ouvert à 75 % et 100 %
  respectivement. Rack `prout tagadastoin ts`, onglet, deux axes de Split, focus
  et TIDY vérifiés. Deux ajouts Samson sans fermer Library, fermeture par flèche,
  renommages `pb1`/`pb2`/`pb3`, undo/redo comparés pixel par pixel après
  resélection. Pas de mesure Atom. Captures : `/tmp/opencode/wirebay-chrome-NzHp2y/{800,1024}/`.
- Xvfb aux deux résolutions, Split vertical : déplacement du rack Dynamics
  en mode lié puis séparément sur chaque face. Comparaison pixel par pixel
  du panneau opposé, du résultat de `LINK VIEW` depuis Front avec le déplacement
  lié de référence, puis de Ctrl+Z/Ctrl+Y. Captures : `/tmp/opencode/wirebay-link-zCI50l/{800,1024}/`.

**Prochain jalon :** validation graphique des placements, de Devices, Library, Split et des noms
avant Mackie, DI, générateur et extension progressive du Lab.

## Utiliser le canvas

### Rear : déployer et regrouper

| Geste | Effet dans le panneau visé |
| --- | --- |
| Clic gauche sur TIDY | Basculer Physical ↔ TIDY et effacer les exceptions locales. |
| Clic droit sur le corps d’un appareil | En TIDY, le déployer ; en Physical, le replier. Répéter pour revenir au global. |
| Maj + clic droit sur l’appareil | Forcer le détail, même en face d’un appareil replié. Répéter pour retirer cette exception. |
| Clic droit sur TIDY | Effacer toutes les exceptions sans changer le mode global. |

Un coin jaune signale le détail, un coin turquoise le repli ; un point sur
TIDY signale les exceptions. On peut en cumuler plusieurs. Le détail explicite
d’une extrémité l’emporte sur le repli de l’autre. Front reste physique, avec
TIDY grisé ; le retour Rear restitue le global et les exceptions du panneau.
Ces choix de vue ne consomment ni transaction électrique ni redo.

Une relation regroupe les liaisons repliées du même couple d’appareils,
dans les deux sens, y compris les sections disjointes et les deux rangées
d’une même baie. Survoler pour repérer les prises réelles et lire les effectifs
par couleur (`R/B/Y/G` si mélange). Le badge tient compte des couleurs héritées
et des surcharges ; chaque couleur présente garde une largeur minimale. Cliquer
sélectionne les membres réels, une seule fois par cible.

- Une branche de Y compte pour une liaison ; la sélection vise le Y entier.
  Une voie réservée déconnectée ne compte pas.
- En vue mixte, seules les voies détaillées alimentent le compteur du tronc
  physique. Les jonctions restent calculées à partir des connexions de
  l’assemblage, même quand certaines sont repliées. Les autres voies ou
  branches alimentent les relations synthétiques.
- Les attaches se répartissent au centre des portions libres des bords,
  indépendamment des prises. Le rail du rack porteur peut être franchi.
  Deux voisins alignés peuvent se joindre dans leur interstice. En diagonale,
  une zone de préférence verticale stabilise le choix, sans mémoriser le bord
  précédent. Les détours contournent les façades lorsque le tracé direct est
  obstrué. En cas d’encerclement complet, la sortie latérale de secours ne
  garantit pas un chemin dégagé. Un badge déporté est relié au tracé.

### Déformer un câble physique

Cliquer sur un tracé le sélectionne. Glisser d’au moins trois pixels tire
localement le câble, le tronc, un éclaté ou une branche de Y à l’endroit
saisi. Les prises et jonctions restent fixées. Tirer une poignée déplace
plutôt la jonction. Les déformations sont des écarts en coordonnées logiques
à la courbe automatique : elles suivent le déplacement des appareils. Si un
geste extrême produit un croisement du segment avec lui-même, le dessin
atténue la déformation puis revient au tracé automatique si nécessaire.

- **Échap** annule l’aperçu ; relâcher valide une transaction. **Ctrl+Z**
  annule, **Ctrl+Y** ou **Ctrl+Maj+Z** rétablit. **A** sur un segment
  directement sélectionné le remet en automatique ; sur une poignée, la
  commande réinitialise la position de cette jonction.
- Priorité : geste en cours, prise, poignée, tracé physique, synthèse, fond.
  Passer ou relâcher sur une prise pendant une déformation ou un déplacement
  de jonction ne déclenche aucun branchement. Si un tracé couvre un sélecteur
  de mode, utiliser le sélecteur correspondant sur l’autre face.
- **Split** : une traversée se tire par sa moitié visible, dans le panneau
  où le geste commence. La couture reste fixe pendant le geste ; l’autre
  moitié a sa propre déformation. Le câble reste unique. La couture est
  indépendante des caméras : pan et zoom d’un côté ne déplacent pas l’autre.

### Y de distribution et sécurité des contacts

**Y**, puis trois prises Rear libres et distinctes : le commun (sortie
d’appareil ou contact passif), puis les deux branches. Il s’agit d’un
répartiteur passif TRS. Un Y d’insert sépare départ et retour sur des
conducteurs distincts ; ce geste ne crée pas d’insert.

`OUT` sur la bande de la Samson est une légende prévue, pas une source.
Un commun de baie ainsi étiqueté peut recevoir une sortie d’appareil sur
une branche si aucune autre sortie ne pilote le réseau. Les ports d’appareil
`Out` et `Phones` comptent comme sources même sans signal ; `In` et `Line`
sont des entrées. Le contrôle suit les cordons, les Y et les contacts passifs
de la baie. Front et Rear d’une rangée partagent le même contact.

| Mode Samson | Liaison interne Top ↔ Bottom |
| --- | --- |
| Normal | Fermée sauf si Top **ou** Bottom Front est occupé. |
| Half | Fermée sauf si Bottom Front est occupé. |
| Thru | Toujours ouverte ; un cordon peut néanmoins relier les contacts. |

Le contrôle examine l’état **après** l’opération, y compris pour un repatch,
un retrait ou un changement de mode. Retirer un cordon Front peut rétablir
une normale dangereuse. Deux sorties sur une composante contenant un Y
bloquent l’opération (`Y blocked: two active outputs`). Modes et câblage
partagent l’ordre d’annulation.

Chaque Samson a ses propres légendes, modes et contacts pour 24 paires.
Deux baies ne partagent un réseau que par le câblage. Un contact
hors plage bloque le contrôle (`Y blocked: unknown contact`). Aucun mode
inconnu n’est représentable dans cette scène. Ce contrôle ne modélise ni impédances, niveaux, phantom
ou brochages réels, ni la propagation interne d’un appareil actif.

## Vérifications de l’étape 6

Sur la base fonctionnelle `f163f47` : formatage, check et Clippy strict
toutes cibles, 35 tests et build release. Recette Xvfb à 800 × 600 et
1024 × 600 sur la scène DEV3, sans mesure Atom. Captures locales hors Git :
`/tmp/opencode/wirebay-step6/{800,1024}/`.

- `multi-physical`, `multi-tidy`, `badge`, `detail` : neuf liaisons.
  Behringer ×5 (Bottom 2, 4, 15, 19 et Top 11 ; trois bleues, deux jaunes),
  Drawmer ×2, Alesis ×2 avant déploiement. `bay-free`, `sandwich`, `bay-loop` :
  baie libre, coincée et liaison interne.
- `simple` / `simple-bent`, `fan-moved`, `trunk-moved`, `branch-moved` :
  gestes, annulation, undo/redo et retour automatique. `split-independent`,
  `split-mixed` : sept comparaisons par résolution, zéro pixel modifié dans
  le panneau opposé.
- `y-blocked`, `y-half-front`, `half-bottom-restore-blocked` : sortie unique
  autorisée, conflit, interruptions Front et refus de restauration dangereuse.

<details>
<summary>Archive étape 6 — étude de l’import, chantier arrêté</summary>

### Ce que contient le fichier

Relevé de [`wirebay-lab-base.wirebay.json`](../fixtures/wirebay-lab-base.wirebay.json)
(schéma 12, 202 407 octets). Les collections indexées sont des tableaux de
couples clé/valeur. Une extrémité `End` associe l’ID d’instance `unit` à
l’ID texte local `socket`, par exemple `11/OUT01` ↔ `1/rear-top-1`.

| Données | Référence à conserver |
| --- | --- |
| Instances | IDs 1–33 : trois Samson 24 paires (1–3), 29 appareils et un panneau XLR traversant à huit voies (33), Top uniquement, sans normale. |
| Prises | 489 : 195 Front, 294 Rear ; 316 passives, 88 entrées, 85 sorties. TRS, TS, Combo, XLR/XLRM/XLRF, ADAT et RCA. |
| Câbles | IDs 1–125, tous Rear, 250 extrémités distinctes et résolues, 26 couples physiques. Cinq câbles sans baie, dont ADAT 119–120. Groupe `Lab — permanent`, origine `Demo`, longueurs et couleurs non renseignées. |
| Routage | 117 relations internes activées (66 `Mix`, 51 `Through`) ; 72 modes explicites (50 `Thru`, 22 `HalfNormal`). |
| Présentation | Rear sans Split, 33 placements, six racks ouverts et non verrouillés. Chaque instance figure dans un seul ordre de rack. |
| Compteurs | `last_instance=33`, `last_patchbay=3`, `last_cable=125`. Ne pas déduire les prochains IDs du nombre d’objets. |

Ce fichier ne couvre ni Normal, ni Y, multipaires, presets, sources, tests,
stock renseigné ou labels personnalisés. Leur compatibilité nécessite des
cas séparés.

### Réutilisation et écarts

1. **Conserver le projet métier.** Réutiliser la bibliothèque `wirebay`
   sans fonctionnalité `desktop`, notamment [`Project::load` / `save`](../src/document/project.rs),
   [`Document`](../src/document.rs) et la validation des clés dans
   [`rows`](../src/document/rows.rs). La lecture est bornée à 32 Mio,
   accepte les schémas 1 à 13, refuse les clés d’index en double et les
   champs inconnus de `Stored`, migre puis valide. Garder le projet chargé
   comme référence, y compris les données sans éditeur DEV3. Reconstruire
   le JSON depuis les seuls objets dessinés perdrait des informations.
2. **Identifier les instances, pas les modèles.** Remplacer les hypothèses
   `Device` unique par modèle, `Jack` spécialisé et baie unique par des
   correspondances réversibles avec `UnitId` et `End`. Utiliser
   `End::is_front()`, définitions, rôles, connecteurs et ordre physique ;
   ne pas analyser les légendes. Conserver alias, clés de bibliothèque,
   définitions embarquées, relations et éventuels inserts en série.
3. **Garder la géométrie DEV3.** Généraliser les deux racks fixes de
   `Placement` et les titres de `Pane`. Partir de `frames`, `rack.origin`,
   `rack.order`, membres et hauteurs en U : les positions `rear` répétées
   ne sont pas des positions indépendantes à superposer. Projeter les deux
   faces depuis le même placement, y compris les faces vides. Prévoir une
   façade générique pour les définitions sans dessin spécialisé. Réutiliser
   caméras, clipping, pointage et tracés DEV3.
4. **Préserver les réseaux.** Indexer les contacts par baie, rangée et paire.
   Réutiliser `BayWiring::rear_contact` avec les occupations Front projetées,
   `Option<NormalMode>`, `Parallel`, `RearSplit` et `XlrFeedthrough`.
   Compléter les contrôles de prises et de fiches par la détection prospective
   des sources. Distinguer `distribution_y` et `insert_y`, conserver brochage,
   terminaisons et preuves, y compris `Unknown` et `Inferred`.
5. **Ne pas confondre les identités d’assemblage.** Les
   [multipaires Wirebay 1](../src/document/multipair.rs) ont leur propre
   espace d’IDs `u32`, des voies `Option<Lane>`, une référence de câble,
   une orientation et des fiches éventuelles. DEV3 partage un espace `u64`
   et garde l’ID et la surcharge d’une voie déconnectée. Distinguer les types
   d’ID et l’index de voie ; ne pas créer un câble pour une réservation vide.
6. **Préserver la présentation importée.** Le schéma 12 utilise des indices
   historiques (`legacy_device_palette`), sans `device_palette` embarquée
   avant le schéma 13. Ne pas substituer les couleurs de la scène DEV3.
   `ProjectLayout` porte notamment `unfolded`, Split, faces, caméras et
   guides de routes. Les écarts paramétriques, jonctions manuelles et
   exceptions Rear par panneau n’ont pas d’équivalent direct. Garder ces
   ajouts en session tant qu’une persistance versionnée n’est pas définie ;
   conserver les routes d’origine sans les remplacer par une approximation.

### Référence exécutée et critères de sortie

Le [vérificateur existant](../tools/check_wirebay_lab_fixture.rs) a chargé
le Lab avec Wirebay 1 sans desktop, enregistré une copie temporaire exclusive
et rechargé celle-ci avec la même `Project::revision()`. Empreinte SHA-256
de l’original inchangée. La copie reste en version 12. Comparaison JSON :
câbles, modes et racks identiques ; apparition de valeurs par défaut
(`last_socket_serial`, `last_multipair`, options de vue), omission du stock
vide. Comparer les projets **après chargement** : les migrations peuvent
aussi compléter des déclarations d’insert sur un modèle compatible.

Anciens critères envisagés pour DEV3 (abandonnés) :

1. Charger et valider dans un état temporaire, résoudre chaque référence,
   préparer la projection complète, puis seulement remplacer la scène.
   Une version refusée, un doublon ou une prise absente doit laisser le
   projet courant et son historique intacts.
2. Vérifier les chiffres ci-dessus, les trois Samson distinctes, le panneau
   XLR, les cinq liaisons directes et l’ordre des six racks. Contrôler
   Front, Rear, Split, TIDY et détail aux deux résolutions.
3. Enregistrer vers un **nouveau chemin** avec `Project::save(path, false)` :
   temporaire voisin exclusif, synchronisation et publication sans remplacement
   par lien physique. Tester le refus si la destination existe ; contrôler
   l’intégrité de l’original et de la destination préexistante.
4. Rouvrir la copie. Comparer révision **et** IDs, compteurs, extrémités
   orientées, propriétés, définitions, routage, modes, racks et présentation.
   Vérifier séparément les caméras, exclues de la révision. Tout écart
    inexpliqué bloque la validation de l’aller-retour.

</details>
