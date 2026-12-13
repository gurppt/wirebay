# État et passage de relais — archive

Archive de l'ancien `docs/STATUS.md` conservée pour l'historique.
Les liens relatifs ci-dessous ont été rédigés depuis `docs/` avant
déplacement. L'état actif est désormais [STATUS.md](../../STATUS.md).

## Lot D — En cours · 12 décembre 2026

Base `1f76ee93048d068608bf94c338a0c4013eec580f` : lot C
accepté. **Non livré, non commité, non poussé.** Les changements
personnels préexistants dans `src/render.rs`, `src/commands.rs`,
`src/app/command_dispatch.rs`, `src/app/dock.rs`,
`src/app/signal.rs`, `src/render/dock.rs`, `src/render/files.rs`,
`src/text_input.rs`, `gfx/about.json` et `locales/` doivent être
préservés et séparés du commit produit.

Travail en cours : contours/embouts des câbles et accentuation de
sélection, mou visuel local 0–100 %, synthèses Front et inter-faces,
sélection multiple depuis le canvas, conversion/dissociation physiques
via le moteur existant, tronc et éclatés, glyphes mini-labels 6×12 de
la banque embarquée. La sélection des relations synthétiques n'ajoute
aucune identité métier. La fixture Lab et les originaux ne sont pas
modifiés ; les scènes de recette sont dans
[validation/lot-d/](validation/lot-d/).

**Gate ouvert** : après séparation des GC de contour/embout et retour
à l'épaisseur Front de référence (corps 2 px à 1×), trois séries
alternées des binaires release (`lot-c` reconstruit et `lot-d-editor`)
sur Ryzen 7 2700X donnent Rear déployé p50 2,243 → 2,549 ms et
Split p50 2,433 → 2,700 ms ; Rear replié p50 1,644 → 1,635 ms,
p95 14,987 → 8,927 ms (fortement dispersé).
Sorties brutes : `/tmp/opencode/wirebay-d.DFOyKf/editor-*.txt`.
La régression du contour persiste ; aucune mesure Atom n'existe.
Ne pas déclarer
le lot conforme aux performances sans arbitrage ou amélioration
mesurée. Terminer l'inspection X11 Front/Rear, les essais de Split,
la validation du thème externe, du save/reopen, de la préférence et
les mesures RSS/idle ; consolider les captures et la recette.
La convergence et la séparation visuelles de 300 ms sont rétablies
avec transaction métier immédiate et fin instantanée si effets OFF ;
six captures X11 des phases sur la scène 4 voies sont sous
`docs/validation/lot-d/d-final-*.png` (répertoire exclu localement de
Git). La recette effets OFF reste à produire. L'audit indépendant a
identifié deux écarts corrigés : style des routes de l'éditeur et
label de tronçon inter-faces placé au deuxième échantillon. Une
capture X11 supplémentaire a échoué (`BadWindow` après disparition
de la fenêtre) ; ne pas la compter comme preuve de geste. Puis
vérifier le lot, séparer les modifications de l'utilisateur, commit
et push seulement après les gates. **Lot E Matrix rollover après D.**

## Lot C — Scène bitmap et thème Miami · 12 décembre 2026

Base `5e5fb9f`, lot B accepté avec X11 conservé. Dans la scène, le
zoom transforme les panneaux, les prises et chaque pixel des glyphes.
Une seule police bitmap embarquée sert à la scène, avec une métrique
logique fixe pour chaque rôle de texte. Sous le seuil lisible, le
détail est masqué. Le chrome reste à taille écran.

Miami est le seul thème intégré. Le rechargement explicite de
`theme.json` ne rouvre pas l’installation. Les couleurs explicitement
attribuées gardent leur palette de projet ; le format v13 la rend
portable. Le cache Rear est borné à deux projections indépendantes
pour Split Rear/Rear.

[Recette, captures et mesures](validation/lot-c/). La prochaine
tâche est le **lot D** : épaisseurs, mou visuel et multipaires ; le
repli Front et inter-faces reste prévu.

## Lot B — Évaluation du rendu · 12 décembre 2026

Base : lot A `c42e5c6`, accepté après revue statique. **On conserve le
backend X11** : l’essai sur Lab utilise la même pixmap opaque, avec
des ancrages sur une grille logique entière, une projection unique
des bords et une police de titre bitmap de métrique fixe. La variante
d’essai n’entre pas dans le code livré.

Sur le Ryzen 7 2700X, cinq passages alternés par binaire : Split à
2,553 ms p50 contre 2,591 ms sur la base remesurée. Le binaire d’essai
ajoute 1 200 octets ; aucune activité supplémentaire sur les trois
fenêtres de trois secondes au repos après stabilisation. La [recette
du lot B](validation/lot-b/) conserve la comparaison complète, les
captures et le patch reproductible. L’eCafé reste à mesurer.

Accepté par l’utilisateur. La police à taille écran était un témoin
expérimental ; le lot C la remplace dans la scène par une mise à
l’échelle de pixels logiques.

## Lot A — Repli des connexions Rear · 12 décembre 2026

Sur base `449dab9`, Lab démarre avec 26 relations synthétiques pour
125 cordons. **Maj+F** ou le menu contextuel bascule les appareils
sélectionnés ; **F** conserve la vue globale. La désélection ne replie rien.
Le JSON v12 enregistre les appareils déployés dans `layout.unfolded`.
L’ancienne bascule globale **L** est retirée.

[Exigences, captures X11 et mesures release](validation/lot-a/).
Le formatage, la compilation, Clippy strict et 130 tests ont passé sur le
contenu du lot isolé. Recette sur Ryzen 7 2700X à 1024 × 600 et 800 × 600.
Accepté après revue statique par l’utilisateur.

Les sections ci-dessous décrivent les livraisons précédentes.

## Split à faces indépendantes · 12 décembre 2026

Sur base `88c0bff`, les deux panneaux du Split portent chacun leur face et
leur caméra. REAR/FRONT change la face du panneau actif sans fermer le Split ;
les combinaisons Rear/Rear et Front/Front sont permises et un glisser de
fiche traverse les deux panneaux. Le format v11 sauvegarde `pane_faces` et
`active_pane` ; un projet v10 garde son ancienne affectation. La fixture Lab
v11 ouvre ses 26 relations et son empreinte devient
`f691b74f7b115ec37057300a46755ce328de4ba5a269825d8699b8ecc72f257f`.
Livré dans `695c2a7759208ac736d65ad6c790076e9fe6eca1`, poussé sur
`origin/main`. Sur copie Git isolée : `cargo fmt --check`, `cargo check
--locked`, `cargo clippy --all-targets --locked -- -D warnings`, 43 tests
métier, 84 tests binaires, tests métier sans desktop et `cargo build
--release --locked` réussis. `python3 tools/build_wirebay_lab_fixture.py
--check` réussit dans l'arbre de travail (la copie isolée n'embarque pas
`py_proto/`). Captures X11 dans `/tmp/opencode/wirebay-panels-v6/`.

## Studio physique · 12 décembre 2026

Base `4a823f8` acceptée. Depuis cette base, les racks et les étages
fractionnaires projettent leurs membres sur les deux faces, les cordons
Rear déployés sont souples et le dépôt entre panneaux crée un vrai cordon
du document. Les guides orthogonaux restent des données de compatibilité.
[Recette de reprise](REPRISE_2026-12.md) · [Studio Lab natif](../fixtures/WIREBAY_LAB.md).
Checkpoint `03c9a0d` poussé sur `origin/main`. [Captures X11 locales](requirements/physical-x11/).
Sur copie Git isolée : formatage, check, Clippy strict et release réussis ;
120 tests Rust réussis, dont 43 métier également réussis sans desktop.

La fixture de 33 appareils et 125 cordons a été ouverte en release X11
1024 × 600 sur Ryzen 2700X. Prochaine action : découpler panneau, caméra et
face dans Split pour autoriser deux faces choisies indépendamment ; étendre
ensuite la géométrie partagée hors rack en respectant les fichiers existants.
Le placement libre historique n'est plus un préalable à la refonte.

## Reprise fonctionnelle · 12 décembre 2026

Base `16d88b47e78d10a899cbae72dd350ae08bdf8382` sur `main`. Les correctifs
historiques B0 de Nouveau, d'ajout direct et de suppression collective sont
présents ; les recettes B0 complètes restent ouvertes. [Diagnostic, lot et
plan](REPRISE_2026-12.md).

- Point de reprise livré : `4a823f805a85eef8dc9c842c60fab77f64902a6d`,
  poussé sur `origin/main`. Le diff local préexistant est hors de ce commit.
- `src/catalog.rs` conserve les références intégrées et les copies locales
  valides lorsqu'une copie ne peut pas être lue ; `src/render/editor.rs` porte
  le diagnostic en pied. Recette X11 1024 × 600 sur Ryzen 7 2700X, profil
  isolé : modèle local prioritaire, repli intégré, ajout et annulation,
  sauvegarde/réouverture, empreintes des modèles inchangées.
  [Captures](requirements/b0/reprise-catalogue/).
- Lab : 33 modules, 489 ports, 125 câbles permanents et six presets dans
  le banc de référence. Aucun changement dans `py_proto/`. Rust : 127 tests
  réussis et 3 bancs historiques ignorés ; 41 tests core. Lab : 8 tests
  réussis ; Qt indisponible ici. Pas de nouvelle mesure à extrapoler à l'eCafé.
- Prochaine action : placement de secours (`WB-UX-026`) sur canvas saturé,
  sans déplacer la caméra, puis recette continue `WB-SOC-088`. Les courbes
  Rear sont demandées ; le sort des guides sauvegardés doit être réglé avant
  retrait du moteur actif.

## Reprise documentaire · 6 décembre 2026

Le 08 prévaut sur les décisions qu'il modifie. La session `e2038ab` reste non acceptée. Le HEAD local de cette passe est `40fec58`, une révision devant `origin/main`. Les changements Rust et locales ouverts à l'arrivée restent à recetter. [Registre canonique](requirements/README.md) · [Addendum 08](../brief/Wirebay_Addendum_08/WIREBAY_CODEX_ADDENDUM_08.md)

- Charte fusionnée à la racine, cinq rôles de projet installés et fonctionnement vérifié en session neuve. La configuration globale est celle de l'utilisateur. [Installation et preuves](requirements/PHASE_A.md#installation-de-la-charte)
- Les treize captures de la release isolée à 1024 × 600 et le contre-audit documentent la baseline. Les suites de produit, l'eCafé physique et les preuves Stikbay restent à traiter selon les cas. [Baseline](requirements/PHASE_A.md) · [Contre-audit](requirements/CONTRE_AUDIT.md)
- Le développement Manhattan automatique est arrêté. Les liens ×N restent le mode de relation repliée. La représentation Rear de remplacement et le traitement des guides sauvegardés attendent leur décision avant retrait du moteur actif. [Décisions de routage](requirements/ROUTAGE.md)
- Le premier lot de correction proposé est B0, centré sur Nouveau, l'ajout direct, la sélection, le focus et les contrôles communs. La phase B attend son autorisation. [Lots](requirements/LOTS.md)

Les sections suivantes sont les relevés historiques des passes précédentes.

## Dernière passe Manhattan

- Le routeur garde le noyau local, ses deux caches et les guides. Les fins de câble se déploient selon l’ordre physique des prises. Le déplacement par sous-groupes garde les pistes contraintes en place. Une modification de câblage réutilise les chemins propres.
- Sur la fixture native de 116 cordons et les 224 images, les quatre contrôles physiques passent. À l’arrêt, 212 superpositions exactes deviennent zéro. Quelques superpositions reviennent en mouvement et la longueur située sous 5 px, hors superposition exacte, reste à améliorer. Le p95 de calcul à froid est de 3,269 ms sur la station. [Mesures, limites et rendus](MANHATTAN_FINAL.md)
- Prochaine recette. Priorité au modèle électrique et au câblage. Les écarts d’i18n et les actions manuelles du brief 07 restent listés ci-dessous. La géométrie de sortie Stikbay et la distribution signée publique nécessitent leurs éléments externes.

## Brief 07

- **Simulation → Ajouter source ou destination** regroupe les présélections mono, stéréo, quatre voies et les destinations. La sélection installe directement le modèle choisi. Le brief réserve une modale intermédiaire aux ajouts personnalisés.
- Le contact de baie est résolu dans le métier et partagé avec Front. Le simulateur distingue les Y de distribution et d’insert, les jonctions passives en conflit et les bus de sommation déclarés. Les relations absentes n’injectent aucun signal sur les sorties. Les Y restent limités à Rear avec répartition symétrique mono ou brochage explicitement indéterminé.
- Les multipaires suivent les relations ouvertes après réouverture et utilisent les voies Manhattan en cas d’obstacle au ruban. Le routeur 06 a été conservé.
- Studio valide au changement de champ et à l’enregistrement. La saisie partagée couvre les principaux éditeurs, recherches et propriétés. Les réglettes RGB des préférences sont glissables. La matrice a trois densités, un ajustement à la largeur et la politique G pour sauter les prises occupées. Les mesures utilisateur sont en mètres.
- Dix modèles documentés, dont la traversée XLR ART P16, et export Stikbay multi-baies. Le fichier d’installation v8 est utilisé pour les profils de baie spécialisés et les Notes multilignes. Les Y de distribution utilisent v7. Lecture v1–v8 avec conservation des identifiants.
- La recette de cette passe et les écarts restants sont dans [ACCEPTANCE_07.md](ACCEPTANCE_07.md) et [COMPLIANCE.md](COMPLIANCE.md). La recette garde les écarts visibles. L’import physique Stikbay, la couverture de toutes les traductions et la recette complète X11 et matériel restent à clôturer. Les packs et la distribution Linux ont une base opérationnelle. La vérification matérielle sur eCafé reste distincte des mesures i686 et X11 sur station.

**Brief 05 et Routing 06.** Tester avec cargo run --release --locked -- --dense-console à 1024 × 600. En Rear, le canvas part des relations ×N et les câbles se déploient à la demande. **N** bascule le panneau droit, **T** le parc, **Ctrl+G** encadre une sélection de modules.

| Domaine | État actuel |
|---|---|
| Installation | `--empty` ouvre un document vide. La fixture studio conserve 16 appareils et 82 affectations historiques. La démo en ajoute 20 sur PB-01. `--dense-console` pousse la démo à 116 cordons arrière |
| Rear | Liens agrégés par paire d’instances. Clic sur ×N pour déplier en Manhattan local, Maj+clic pour sélectionner et L pour masquer. Plusieurs relations restent ouvertes indépendamment. Identifiants virtuels au survol ou au focus. Repatch, sélection par rectangle de jacks, câblage par plage et orientation. Ctrl+clic sélectionne plusieurs modules et leur déplacement est annulable |
| Cordons physiques | Terminaisons typées avec leur provenance, couleur, groupe, longueur physique, édition groupée et historique. Repatch par drag ou adresse. Un insert en Y conserve un seul ID et trois fiches, avec branches TS possibles sur les jacks TRS passifs |
| Front | Façades horizontales dans une caméra propre. Les labels sont dérivés de Rear. Les cordons courbes relient des prises Front distinctes et partagent le document et son historique. L’édition d’un cordon se fait par ses prises |
| Baies | Ajout de 1 à 256 paires, **F2** ouvre Définition, Normalisation et Étiquettes. Alias éditable, fabricant/modèle, orientation, couleur, groupes et sauvegarde en bibliothèque. Les baies utilisent les mêmes ancrages dans l’aperçu. Le retrait et son undo déplacent ensemble la baie, ses cordons, les modes et les étiquettes |
| Modes | Clic sur une case Front pour parcourir Inconnu, Thru, Half-normal et Normal. Le mode saisi et sa continuité sont visibles en pied. Ctrl+Z et Ctrl+Maj+Z couvrent modes et cordons |
| Split | Côte à côte ou haut/bas via Vue, séparation redimensionnable, caméra et face propres à chaque panneau. Rear/Rear, Front/Front, Rear/Front et Front/Rear ; Rear ou Front change la face du panneau actif. Split rouvre la disposition choisie |
| Modules | Bibliothèque locale JSON, copie de définition par instance, séries de prises, édition groupée, connecteurs typés et relations internes. Aperçu de la géométrie de l’instance et édition des relations par traits ou liste. La CR1604 originale expose 53 prises physiques et 96 choix de routage interne initialement désactivés |
| Interface | Chrome et parc resserrés, bouton bibliothèque ancré au bas du parc. F10 et flèches dans les menus, Alt+M pour Module, Ctrl+K pour configurer les raccourcis. Terminus sur serveur équipé, repli bitmap embarqué 6 × 12, 6 × 13 gras et 5 × 7 |
| Habillage | Sprites de connectique à taille native (10 × 10 px avec la planche actuelle), deux états selon le pointeur, bascule Vue entre icônes et points. L’import lit la taille du JSON Aseprite. À propos affiche le logo ×3 |
| Métier | Modèles, validation et résolution d’adresse compilables sans X11 avec `--no-default-features` |
| Simulation | Sources factices mono ou 4 voies, activation par sortie, normalisation, mixage déclaré, conflits et boucles. Les inserts de la CR1604 gèrent la continuité à vide, la coupure en Y et la réinjection. Animation Rear et Front optionnelle sur Unix, statique pour les directions ambiguës |
| Tests de trajet | Capture d’une source, de passages ordonnés et d’une destination. Résultat recalculé avec la topologie. La liste centre la vue sur le diagnostic, avec marqueur pour coupure, conflit ou indétermination |
| Persistance M6 | **Fichier → Ouvrir**, **Enregistrer** et **Enregistrer sous**. JSON d’installation v5, lecture v1 à v4, sauvegarde atomique et validation avant remplacement du document |
| Presets | **Câblage → Presets de façade**. Capture des cordons Front, modes et états des relations internes. Rappel validé et annulation groupée. Les presets indisponibles restent consultables |
| Inventaire | **Inventaire → Inventaire et stock**. Références physiques, stock possédé et calcul des achats pour le brassage courant ou le pic par référence des presets exclusifs. Détail et CSV des cordons |
| Multipaires | Assemblage arrière avec ordre des voies, capacité, longueur commune, couleur et historique. Rubans des relations déployées. Une unité dans la BOM et détails de quantité zéro dans le CSV |
| Étiquettes | Texte, groupe et couleur personnalisables par prise, indépendamment du raccordement. Export JSON Stikbay par baie, dans l’ordre physique. Prise en charge du format à vérifier côté import |

## Brief 05 et Routing 06

- Le canvas reprend la main après une capture de trajet interrompue, une perte de focus ou un relâchement raté. Échap restaure les positions et les tracés avant déplacement. La trace d’entrées est bornée et activable en build debug avec `WIREBAY_TRACE_INPUT=1`.
- L’onglet Routage de l’éditeur hardware réutilise la position des jacks de l’onglet Connectique. Glisser une entrée vers une sortie crée un trajet actif par défaut. La barre permanente permet de recharger, enregistrer, enregistrer sous, appliquer et installer depuis chaque onglet. Un test Drawmer vérifie la simulation avant et après sauvegarde, réouverture et annulation.
- `Ctrl+M` assemble et `Ctrl+Maj+M` dissocie un multipaire arrière. F3 ouvre ses propriétés. L’animation de transition dure environ 300 ms. La BOM compte l’assemblage une fois. Les voies arrière simples acceptent des fiches mixtes. Les références de stock conservent les couples de fiches et leurs quantités même après débranchement.
- La matrice montre Top et Bottom, permet de changer de baie et accepte l’ensemble des rôles de prises compatibles. Les groupes d’appareils se replient. Le glisser-déposer de noms de prises câble un lot dans l’ordre physique, avec aperçu et validation. Le rectangle et Ctrl+clic sélectionnent des câbles. Ctrl+flèches déplace le groupe en une transaction. L’inventaire filtre Arrière et Façade et exporte les achats calculés à partir du brassage et du stock complets.
- Front dessine les cordons devant les modules. Les modes ont des couleurs distinctes et un marqueur de continuité. Rear présente les baies horizontales en miroir, en préservant les identifiants. Le split s’ouvre par défaut dans les nouveaux documents. Les relations ouvertes ou suspendues sont conservées dans le JSON. La version 6 est utilisée pour les multipaires à fiches mixtes, leur stock et les sources stéréo.
- Rear continue à ouvrir les câbles à la demande. Les déplacements conservent les trajets valides, réparent localement les extrémités, puis essaient un détour borné en cas de collision. Les segments automatiques recalculés sont espacés par couloir lorsque les contraintes le permettent. Un guide bloqué s’affiche en tirets rouges et retrouve sa position au relâchement. Le zoom, le pan et la simulation réutilisent les trajets en coordonnées du document. [Protocole, mesures et choix du routeur](ROUTING_06.md)
- Validation de ce lot. 96 tests en mode desktop et 32 tests core seul. La suite passe aussi en Linux i686 GNU. À 1024 × 600 sous X11, création et application d’IN 1 → OUT 1 sur le DL241 puis vérification du trajet actif dans le JSON. Débranchement, reprise du canvas, navigateur de fichiers, suppression groupée dans la matrice et annulation contrôlés dans une fenêtre réelle. [Mesures](PERFORMANCE.md), [Matrice](routing-06/matrice-selection.png), [Parcourir](routing-06/parcourir.png)
- Fichier propose le navigateur intégré et conserve ses derniers dossiers par usage pendant la session. Le contexte module et le dock Couleurs appliquent une palette commune avec annulation collective. La bibliothèque propose « Mes modèles ». Simulation propose un accès direct aux sources mono et stéréo à côté des quatre voies. Les nouveaux micros utilisent XLR-M et les nouveaux modèles guitare et basse TS.
- Prochain lot. Reprendre les champs texte partagés et le placement sous curseur, puis la représentation d’une baie XLR de traversée et l’export Stikbay. La séparation collective Rear est intégrée. Garder la recette sur le projet studio réel et le contrôle eCafé après ces lots. L’import Stikbay, l’i18n et la distribution restent à valider. La copie locale identifiée contient 6 appareils et 11 cordons. Le projet de recette à 17 appareils et 125 cordons reste à retrouver.

## Addendum 04

- Glisser une fiche occupée vers le fond de sa vue débranche le cordon. Le pied de fenêtre annonce l’action avant le relâchement. Échap, le dépôt hors du panneau et les prises invalides conservent le cordon. Le code passe par la même transaction que Suppr et l’annulation restaure aussi le dessin.
- Les voies Rear sont calculées uniquement pour les relations dépliées. Sur un câble détaillé, le menu propose les longueurs enregistrées, la palette, le retour à l’héritage, les poignées, la réinitialisation du tracé et le centrage des extrémités. Glisser le label déplace sa position relative le long du trajet. Les obstacles rapprochés peuvent imposer un passage derrière un bloc.
- Front dessine une courbe à flèche verticale bornée avec embouts exacts, partagée par le rendu, la sélection et les marqueurs. Le panneau Vue peut atténuer les autres cordons. Le survol d’une case N/HN/T montre les jacks insérés, l’état du contact et le flux. Le graphe Samson et le trajet Drawmer–Mackie–UMC sont validés par les fixtures. [Manuel Samson](https://storage.googleapis.com/samson-production/uploads/documents/s-patchplus_OM_v1.pdf#page=4)
- Les onglets Vue, Studio, Couleurs et Objet se partagent le panneau droit. Dans le parc, le titre ouvre la recherche. Un clic sur un membre replié révèle son conteneur et centre le membre. **Ctrl+G** crée un cadre. Le signe en tête replie ou déploie, le titre permet le déplacement groupé, le menu Édition et l’onglet Objet gèrent les membres, le verrouillage, la dissolution et l’alignement.
- La bibliothèque filtre par nom, fabricant, alias et catégorie. Elle propose un moniteur, un enregistreur analogique et une entrée d’ampli génériques. L’inventaire peut filtrer les références à acheter. Le brouillon de multipaire montre le faisceau avant validation.
- À poursuivre après les essais de studio. Évaluer une trace virtuelle Front via l’équipement Rear, étendre les destinations au besoin, documenter les prises inconnues sur le matériel réel. L’import de modèles EasySchematic attend une licence de redistribution vérifiée pour les données. SVG, PNG et transitions sont des pistes du brief.

## Handoff Addendum 03

- `src/document/bay.rs` valide les redimensionnements et garde les identifiants de prise. Les câbles actifs, les modes et cordons des presets et les tests de trajet bloquent une réduction qui supprimerait leurs prises. Les étiquettes et modes libres qui disparaissent reviennent lors de l’annulation de l’édition. Le type TRS reste fixe.
- `src/document/address.rs` résout l’alias courant, accepte les noms affichés hérités non ambigus, les plages ascendantes/descendantes et les concaténations. Les alias historiques `PB-01` s’affichent `PB01` dans les adresses. `Document::connect_ordered` applique les lots validés de Connecter, Matrice et câblage par plage.
- `src/app/matrix.rs` et `src/render/matrix.rs` gardent le filtre, la sélection et la fenêtre visible. La BOM, les presets et le graphe métier partagent les mêmes transactions. Clic droit ou J dans la matrice permet un repatch à l’adresse de baie, avec propriétés dédiées pour les assemblages.
- `src/app/rear.rs` calcule des voies orthogonales bornées aux relations ouvertes. Priorité au contexte et aux ancrages sur les prises, sans recherche de parcours globale. Les croisements restent possibles. L’éventuelle ambiguïté d’un badge ouvre un choix.
- `src/app/preferences.rs` stocke les palettes et favoris par utilisateur. Les références de palette résolvent les valeurs locales au dessin et à l’export. Les couleurs explicites antérieures conservent leur valeur.
- Les multipaires analogiques gardent des fiches homogènes par côté. Le tronc est sélectionnable et la nappe apparaît immédiatement. Les instruments utilisent encore une apparence générique. Les flux visibles s’affichent sur les deux faces. Un regroupement de sens divergents reste statique.
- Prochaine validation externe. Tester l’import Stikbay avec des labels manuels et des modèles personnalisés, puis la réactivité sur l’eCafé physique lorsque l’essai sera autorisé. Les tests de parcours et la validation X11 sur station demeurent indépendants de ces deux accès.

## Validation

- Addendum 04. 79 tests desktop et 30 tests core seuls. Formatage, Clippy strict et release passent. La suite passe en Linux i686 GNU et le binaire i686 musl exécute le banc à 500 câbles. Les tests de trajet couvrent les 24 combinaisons de mode, d’insertion et de sens Samson. Des tests d’application couvrent le retrait et le rétablissement du dessin, les cadres, la sauvegarde v5 et le filtrage de la bibliothèque.
- X11 à 1024 × 600. Débranchement, annulation et retour à l’état initial vérifiés en Front et en Rear. Station Ryzen et banc de 116, 250 et 500 câbles. La fixture de 500 atteint 1,23 ms par image en Split et 9 500 Kio de RSS client au maximum. [Mesures](PERFORMANCE.md)

- Addendum 03 et demandes complémentaires. Formatage, Clippy strict, 68 tests desktop et 27 tests core seuls, construction release et essai i686 GNU sur la station. Voir la section Addendum 03 des [mesures](PERFORMANCE.md).
- Cas ajoutés. Plages descendantes et ordre de huit destinations, absence de mutation sur plage invalide, alias et modes de baie réversibles, protections câbles et presets, sources Front persistantes, matrice partageant l’historique, routes graphiques et multipaire vers quatre appareils.
- Contrôles X11 en fenêtre 1024 × 600. Vue globale, détail Rear, split, matrice, modales patchbay et stock, propriétés de cordon et éditeur de routes. Le parcours X11 sauvegarde 116 câbles, l’alias FX01, quatre paires Half-normal, un modèle réutilisable et une valeur de stock saisie en cellule. Les validations de portabilité qui suivent constituent le relevé des itérations précédentes.

### Historique des validations

- Les 56 tests, dont 24 sans X11, le formatage, Clippy strict et le build release passent. La suite passe aussi en Linux i686 sur la station. Les nouveaux cas couvrent la direction et les boucles passives, la persistance et la BOM des multipaires, ainsi que l’annulation du déplacement de plusieurs modules.
- Sous X11 à 1024 × 600, vérification de l’animation et de l’attente au repos après arrêt. Création d’un multipaire de quatre voies raccordées sur six, ordre modifié, annulation et rétablissement, puis sauvegarde v3.
- Banc final à 116, 250 et 500 cordons avec trois multipaires. À 500 cordons, un essai en split donne 1,20 ms/image et 8 436 Kio de pic RSS. Le calcul isolé de toutes les étiquettes Front passe de 1,745 à 0,169 ms. [Mesures](PERFORMANCE.md)
- À 1024 × 600, vérification du diagnostic d’insert, du centrage sur la prise et du trajet valide une fois le retour raccordé. Sur Ryzen 7 2700X, 0,400 ms par calcul release avec 116 cordons et quatre sources. [Mesures](PERFORMANCE.md)
- Sous X11 à 1024 × 600, vérification de la capture d’un preset, du rappel, de son annulation et du rétablissement. Contrôle du stock saisi et ajouté, des deux exports et de la personnalisation d’une prise depuis Front.
- Banc release à 1024 × 600 sur Ryzen 7 2700X, avec 116, 250 et 500 cordons. Les vues d’ensemble masquent les prises trop rapprochées et les cases de mode illisibles. À 500, trois essais donnent 2,38–2,46 ms par image en split et jusqu’à 8 468 Kio de pic RSS client. [Protocole et mesures](PERFORMANCE.md)
- À 1024 × 600 sous X11, contrôle du cycle ajout, sauvegarde, rotation et réouverture. Un JSON tronqué est refusé via le menu et en CLI. L’annulation d’une réouverture conserve l’orientation éditée. Sur Ryzen 7 2700X, 4,05 ms par sauvegarde et 1,40 ms par chargement en moyenne sur la console dense. [Protocole et mesures](PERFORMANCE.md)
- Le contrôle X11 à 1024 × 600 compare le logo 384 × 153 au PNG source agrandi pixel par pixel. Les états XLR-M sont identiques aux images source à l’ancrage et le texte du profil JSON s’affiche.
- À 1024 × 600, vérification pixel par pixel du XLR-M à taille native. L’import accepte une planche d’essai de 15 × 15 dans un dossier temporaire. Test X11 de création et de renommage d’un trajet, des états indéterminé, Normal ouvert et valide en Half-normal, et du centrage sur la prise. [Mesures](PERFORMANCE.md)
- Vérification X11 à 1024 × 600 depuis `--empty`. Ajout d’une baie de 32 paires avec le pavé numérique, connexion à `PB01T32`, signal dans Rear et Front, suppression et restauration de la baie. [Protocole et mesures](PERFORMANCE.md)
- Les modes réels des paires et l’ordre des sorties MicroVerb restent à confirmer sur le rack. L’eCafé physique reste à qualifier. Les sources et limites matérielles sont recensées dans [AUDIT.md](AUDIT.md).

## Validations restantes

- **M7** attend une copie accessible de Stikbay pour tester son import et stabiliser le format commun.
- **M8** couvre localement Linux x86-64 et i686 GNU et musl avec exécution du banc X11. Windows x86-64 est compilé et lié, macOS x86-64 et ARM64 passent la vérification de compilation. L’exécution sur des hôtes Windows et macOS reste à qualifier. Le client graphique utilise X11.
- L’essai sur l’eCafé physique est reporté à la demande du propriétaire. La provenance du câblage de référence et les vérifications sur le rack sont dans [AUDIT.md](AUDIT.md).
