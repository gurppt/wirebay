use crate::app::Menu;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub const SHIFT: u8 = 1;
pub const CTRL: u8 = 2;
pub const ALT: u8 = 4;
pub const SUPER: u8 = 8;
pub const ESC: u32 = 0xff1b;
pub const F10: u32 = 0xffc7;
pub const ENTER: u32 = 0xff0d;

pub fn config_directory() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|path| PathBuf::from(path).join(".config")))
        .map(|path| path.join("wirebay"))
}

pub fn character(sym: u32) -> Option<char> {
    let value = match sym {
        0x20..=0xff => sym,
        0x13bc => 0x152, // Œ des claviers X11 historiques
        0x13bd => 0x153,
        0xffb0..=0xffb9 => sym - 0xffb0 + u32::from(b'0'),
        0x01000000..=0x0110ffff => sym & 0x00ffffff,
        _ => return None,
    };
    char::from_u32(value).filter(|ch| !ch.is_control())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    key: u32,
    modifiers: u8,
}

impl Chord {
    pub const fn new(key: u32, modifiers: u8) -> Self {
        Self { key, modifiers }
    }

    pub fn from_event(base: u32, shifted: u32, modifiers: u8) -> Self {
        if modifiers == SHIFT && (b'1' as u32..=b'9' as u32).contains(&shifted) && base != shifted {
            return Self::new(shifted, 0);
        }
        let key = match base {
            0xff8d => ENTER,
            0xffb0..=0xffb9 => base - 0xffb0 + b'0' as u32,
            0x41..=0x5a => base + 32,
            _ => base,
        };
        Self::new(key, modifiers)
    }

    pub fn key(self) -> u32 {
        self.key
    }

    pub fn modifiers(self) -> u8 {
        self.modifiers
    }

    fn assignable(self) -> bool {
        self.modifiers <= 15
            && !matches!(self.key, ESC | F10)
            && (character(self.key).is_some()
                || matches!(self.key,
                0xff08 | 0xff09 | ENTER | 0xffff | 0xff50..=0xff57 | 0xff63 | 0xffbe..=0xffe0))
    }

    pub fn label(self) -> String {
        let mut label = String::new();
        for (mask, prefix) in [
            (CTRL, "Ctrl+"),
            (ALT, "Alt+"),
            (SHIFT, "Maj+"),
            (SUPER, "Super+"),
        ] {
            if self.modifiers & mask != 0 {
                label.push_str(prefix);
            }
        }
        let key = match self.key {
            ESC => "Echap",
            ENTER => "Entree",
            0xff08 => "Retour",
            0xff09 => "Tab",
            0xffff => "Suppr",
            0xff50 => "Debut",
            0xff57 => "Fin",
            0xff63 => "Inser",
            0xff51 => "Gauche",
            0xff52 => "Haut",
            0xff53 => "Droite",
            0xff54 => "Bas",
            0xff55 => "Page prec.",
            0xff56 => "Page suiv.",
            32 => "Espace",
            0xffbe..=0xffe0 => return format!("{label}F{}", self.key - 0xffbd),
            key => {
                if let Some(ch) = character(key) {
                    label.extend(ch.to_uppercase());
                    return label;
                }
                "?"
            }
        };
        label.push_str(key);
        label
    }
}

macro_rules! commands {
    ($( $name:ident => ($section:literal, $label:literal, $binding:expr); )*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum Command { $( $name, )* }

        impl Command {
            pub const ALL: &'static [Self] = &[$(Self::$name,)*];
            pub(crate) fn message_id(self) -> &'static str { match self { $(Self::$name => concat!("command.", stringify!($name)),)* } }
            pub fn label(self) -> std::borrow::Cow<'static, str> {
                crate::locale::text(self.message_id(), match self { $(Self::$name => $label,)* })
            }
            pub fn section(self) -> &'static str { match self { $(Self::$name => $section,)* } }
            pub fn default_chord(self) -> Option<Chord> { match self { $(Self::$name => $binding,)* } }
        }
    };
}
commands! {
    Catalog => ("Fichier", "Bibliotheque", Some(Chord::new(0xff63, 0)));
    Preferences => ("Fichier", "Préférences", None);
    Shortcuts => ("Fichier", "Raccourcis clavier", Some(Chord::new(b'k' as u32, CTRL)));
    Updates => ("Fichier", "Mises à jour…", None);
    About => ("Fichier", "À propos de Wirebay", None);
    NewProject => ("Fichier", "Nouveau", None);
    OpenProject => ("Fichier", "Ouvrir une installation…", Some(Chord::new(b'o' as u32, CTRL)));
    SaveProject => ("Fichier", "Enregistrer", Some(Chord::new(b's' as u32, CTRL)));
    SaveProjectAs => ("Fichier", "Enregistrer sous…", Some(Chord::new(b's' as u32, CTRL | SHIFT)));
    Quit => ("Fichier", "Quitter", Some(Chord::new(b'q' as u32, CTRL)));
    Undo => ("Edition", "Annuler", Some(Chord::new(b'z' as u32, CTRL)));
    Redo => ("Edition", "Retablir", Some(Chord::new(b'z' as u32, CTRL | SHIFT)));
    Delete => ("Edition", "Supprimer la selection", Some(Chord::new(0xffff, 0)));
    CreateFrame => ("Edition","Créer un conteneur",Some(Chord::new(b'g' as u32,CTRL)));
    RenameFrame => ("Edition","Renommer le conteneur",None);
    ColorFrame => ("Edition","Couleur du conteneur",None);
    FoldFrame => ("Edition","Replier / déployer le cadre",None);
    LockFrame => ("Edition","Verrouiller / libérer",None);
    AddFrameMembers => ("Edition","Ajouter les modules au cadre",None);
    RemoveFrameMembers => ("Edition","Retirer les modules du cadre",None);
    DissolveFrame => ("Edition","Dissoudre le conteneur",None);
    AlignLeft => ("Edition","Aligner à gauche",None);
    AlignRight => ("Edition","Aligner à droite",None);
    AlignCenter => ("Edition","Centrer horizontalement",None);
    DistributeX => ("Edition","Répartir sur X",None);
    DistributeY => ("Edition","Répartir sur Y",None);
    NewModule => ("Module", "Nouveau module", None);
    NewPatchbay => ("Module", "Ajouter une patchbay TRS", None);
    EditModule => ("Module", "Editer le module", Some(Chord::new(0xffbf, 0)));
    EditRouting => ("Module", "Routage interne", None);
    RenameModule => ("Module", "Renommer le module", None);
    Duplicate => ("Module", "Dupliquer le module", Some(Chord::new(b'd' as u32, CTRL)));
    SaveModel => ("Module", "Enregistrer comme modele", None);
    ModuleMenu => ("Module", "Ouvrir le menu Module", Some(Chord::new(b'm' as u32, ALT)));
    CycleColor => ("Module", "Couleur suivante de la sélection", Some(Chord::new(b'c' as u32, 0)));
    AddCableGuide => ("Cablage", "Ajouter une poignée", None);
    RemoveCableGuide => ("Cablage", "Retirer la poignée", None);
    ResetCableDrawing => ("Cablage", "Réinitialiser tracé et label", None);
    CableAutoColor => ("Cablage", "Couleur de l’appareil", None);
    GoCableSource => ("Cablage", "Aller au départ", None);
    GoCableDestination => ("Cablage", "Aller à l’arrivée", None);
    FoldLinks => ("Vue", "Déployer / replier les liens", Some(Chord::new(b'f' as u32, SHIFT)));
    CableProps => ("Cablage", "Proprietes des cordons", Some(Chord::new(0xffc0, 0)));
    Inventory => ("Inventaire", "Inventaire et stock", None);
    EditPatchLabel => ("Inventaire", "Éditer l’étiquette visée", None);
    ExportStikbay => ("Inventaire", "Exporter les patchbays vers Stikbay…", None);
    ExportSingleStikbay => ("Module", "Exporter cette patchbay vers Stikbay…", None);
    ExportPurchases => ("Inventaire","Exporter la liste d’achats CSV",None);
    ExportCsv => ("Inventaire", "Exporter le câblage CSV", None);
    AssembleMultipair => ("Cablage", "Assembler un multipaire", Some(Chord::new(b'm' as u32, CTRL)));
    EditMultipair => ("Cablage", "Propriétés du multipaire", None);
    DissolveMultipair => ("Cablage", "Dissocier le multipaire", Some(Chord::new(b'm' as u32, CTRL|SHIFT)));
    ListMultipairs => ("Inventaire", "Multipaires physiques", None);
    PatchPresets => ("Cablage", "Presets de façade", None);
    InsertY => ("Cablage", "Creer un insert en Y", Some(Chord::new(b'y' as u32, 0)));
    DistributionY => ("Cablage", "Y de distribution symétrique mono", None);
    UnknownDistributionY => ("Cablage", "Y de distribution à brochage inconnu", None);
    ConnectTo => ("Cablage", "Connecter a une adresse", Some(Chord::new(b'j' as u32, 0)));
    RangePolicy => ("Cablage", "Plage libre / contigue", Some(Chord::new(b'g' as u32, 0)));
    CommitRange => ("Cablage", "Valider la plage", Some(Chord::new(ENTER, 0)));
    CableColor1 => ("Cablage", "Couleur turquoise", None);
    CableColor2 => ("Cablage", "Couleur violette", None);
    CableColor3 => ("Cablage", "Couleur bleue", None);
    CableColor4 => ("Cablage", "Couleur ambre", None);
    Overview => ("Vue", "Vue globale", Some(Chord::new(b'f' as u32, 0)));
    ToggleLinks => ("Vue", "Liens agrégés", None);
    ToggleDock => ("Vue", "Panneau latéral", Some(Chord::new(b'n' as u32,0)));
    ToggleParc => ("Vue","Parc du studio", Some(Chord::new(b't' as u32,0)));
    ToggleFrontFocus => ("Vue","Atténuer les cordons Front",None);
    ToggleGrid => ("Vue","Grille",None);
    ToggleBridges => ("Vue","Ponts aux croisements",None);
    ToggleIds => ("Vue","Identifiants virtuels",None);
    ToggleConnectorIcons => ("Vue", "Icônes de connectique", None);
    Matrix => ("Vue", "Matrice de câblage", None);
    MatrixDenser => ("Vue", "Matrice plus compacte", Some(Chord::new(0xffad, 0)));
    MatrixLarger => ("Vue", "Matrice plus espacée", Some(Chord::new(0xffab, 0)));
    MatrixFit => ("Vue", "Ajuster la matrice à la largeur", None);
    Rear => ("Vue", "Arriere", None);
    Front => ("Vue", "Facades de patchbay", None);
    Rotate => ("Vue", "Pivoter le module", Some(Chord::new(b'r' as u32, 0)));
    Split => ("Vue", "Basculer le split", None);
    SplitSide => ("Vue", "Split cote a cote", None);
    SplitStack => ("Vue", "Split haut / bas", None);
    AddSignalSource => ("Simulation", "Ajouter une source…", None);
    AddMonoSource => ("Simulation", "Ajouter une source mono", None);
    AddStereoSource => ("Simulation", "Ajouter une source stéréo", None);
    AddQuadSource => ("Simulation", "Ajouter une source 4 voies", None);
    ToggleSignalSource => ("Simulation", "Activer / retirer la sortie visee", Some(Chord::new(b's' as u32, 0)));
    ToggleSignal => ("Simulation", "Demarrer / arreter la simulation", Some(Chord::new(b's' as u32, SHIFT)));
    AnimateSignal => ("Simulation", "Animer la circulation", None);
    ClearSignalSources => ("Simulation", "Effacer les sources", None);
    PathTests => ("Simulation", "Tests de trajet", None);
}

use Command::*;

pub fn menu_entries(menu: Menu) -> &'static [Command] {
    match menu {
        Menu::File => &[
            NewProject,
            Catalog,
            Shortcuts,
            Preferences,
            OpenProject,
            SaveProject,
            SaveProjectAs,
            About,
            Updates,
            Quit,
        ],
        Menu::Edit => &[
            Undo,
            Redo,
            Delete,
            CreateFrame,
            RenameFrame,
            ColorFrame,
            LockFrame,
            FoldFrame,
            AddFrameMembers,
            RemoveFrameMembers,
            DissolveFrame,
            AlignLeft,
            AlignRight,
            AlignCenter,
            DistributeX,
            DistributeY,
        ],
        Menu::Module => &[
            Catalog,
            NewModule,
            EditModule,
            RenameModule,
            Duplicate,
            SaveModel,
            CycleColor,
            NewPatchbay,
        ],
        Menu::Cable => &[
            CableProps,
            InsertY,
            DistributionY,
            UnknownDistributionY,
            ConnectTo,
            RangePolicy,
            CommitRange,
            PatchPresets,
            AssembleMultipair,
            EditMultipair,
            DissolveMultipair,
        ],
        Menu::View => &[
            Overview,
            Matrix,
            MatrixDenser,
            MatrixLarger,
            MatrixFit,
            Rear,
            Front,
            SplitSide,
            SplitStack,
            FoldLinks,
            ToggleConnectorIcons,
            ToggleFrontFocus,
            ToggleDock,
            ToggleParc,
        ],
        Menu::Simulation => &[
            AddSignalSource,
            AddMonoSource,
            AddStereoSource,
            ToggleSignalSource,
            ToggleSignal,
            ClearSignalSources,
            PathTests,
            AnimateSignal,
            AddQuadSource,
        ],
        Menu::Inventory => &[
            Inventory,
            CableProps,
            ExportCsv,
            ExportPurchases,
            ExportStikbay,
            EditPatchLabel,
            ListMultipairs,
        ],
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Keymap(BTreeMap<Command, Option<Chord>>);

#[derive(Serialize, Deserialize)]
struct Profile {
    version: u8,
    bindings: BTreeMap<Command, Option<Chord>>,
}

impl Command {
    pub(crate) fn retired(self) -> bool {
        matches!(
            self,
            Self::CableAutoColor
                | Self::CableColor1
                | Self::CableColor2
                | Self::CableColor3
                | Self::CableColor4
                | Self::AddCableGuide
                | Self::RemoveCableGuide
                | Self::ResetCableDrawing
                | Self::ToggleBridges
                | Self::ToggleLinks
                | Self::Rotate
        )
    }

    fn overlaps(self, other: Self) -> bool {
        fn scope(command: Command) -> u8 {
            use Command::*;
            match command {
                MatrixDenser | MatrixLarger | MatrixFit => 1,
                InsertY | DistributionY | UnknownDistributionY => 2,
                _ => 3,
            }
        }
        scope(self) & scope(other) != 0
    }
}

impl Keymap {
    pub fn chord(&self, command: Command) -> Option<Chord> {
        self.0
            .get(&command)
            .copied()
            .unwrap_or_else(|| command.default_chord())
    }

    pub fn lookup(&self, chord: Chord, accepts: impl Fn(Command) -> bool) -> Option<Command> {
        Command::ALL
            .iter()
            .copied()
            .find(|&command| accepts(command) && self.chord(command) == Some(chord))
    }

    pub fn set(&mut self, command: Command, chord: Option<Chord>) {
        if command.default_chord() == chord {
            self.0.remove(&command);
        } else {
            self.0.insert(command, chord);
        }
    }

    pub fn stage(&self, command: Command, chord: Chord) -> Result<Option<Command>, &'static str> {
        if !chord.assignable() {
            return Err("Touche reservee ou non prise en charge");
        }
        let mut conflicts = Command::ALL.iter().copied().filter(|&other| {
            other != command && self.chord(other) == Some(chord) && command.overlaps(other)
        });
        let first = conflicts.next();
        if conflicts.next().is_some() {
            return Err("Raccourci utilisé dans plusieurs vues. Libérer les affectations d’abord.");
        }
        Ok(first)
    }

    pub fn config_path() -> Option<PathBuf> {
        config_directory().map(|path| path.join("shortcuts.json"))
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        use std::io::Read;
        let file = match fs::File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default())
            }
            Err(error) => return Err(error.to_string()),
        };
        let mut bytes = Vec::new();
        file.take(32_769)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 32_768 {
            return Err("Fichier de raccourcis trop volumineux".into());
        }
        let p: Profile = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if p.version != 1 {
            return Err("Version de raccourcis inconnue".into());
        }
        let mut map = Self(p.bindings);
        map.0.retain(|command, _| !command.retired());
        let mut seen = Vec::new();
        // Keep explicit assignments when a release introduces a new default.
        for (&command, &chord) in &map.0 {
            let Some(chord) = chord else { continue };
            if !chord.assignable()
                || seen
                    .iter()
                    .any(|&(other, key)| key == chord && command.overlaps(other))
            {
                return Err("Raccourci réservé ou conflit dans les préférences".into());
            }
            seen.push((command, chord));
        }
        for &command in Command::ALL {
            if let std::collections::btree_map::Entry::Vacant(entry) = map.0.entry(command) {
                if let Some(chord) = command.default_chord() {
                    if seen
                        .iter()
                        .any(|&(other, key)| key == chord && command.overlaps(other))
                    {
                        entry.insert(None);
                    } else {
                        seen.push((command, chord));
                    }
                }
            }
        }
        Ok(map)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let dir = path.parent().ok_or("Dossier des preferences inconnu")?;
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
        let data = serde_json::to_vec_pretty(&Profile {
            version: 1,
            bindings: self.0.clone(),
        })
        .map_err(|e| e.to_string())?;
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        let result = file.write_all(&data).and_then(|_| file.sync_all());
        drop(file);
        let result = result.and_then(|_| fs::rename(&tmp, path));
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result.map_err(|e| e.to_string())
    }
}

#[test]
fn shortcut_conflicts_only_when_contexts_overlap() {
    let mut map = Keymap::default();
    let chord = Command::InsertY.default_chord().unwrap();
    assert_eq!(map.stage(Command::MatrixFit, chord), Ok(None));
    map.set(Command::MatrixFit, Some(chord));
    assert_eq!(
        map.lookup(chord, |command| command == Command::MatrixFit),
        Some(Command::MatrixFit)
    );
    assert_eq!(
        map.lookup(chord, |command| command == Command::InsertY),
        Some(Command::InsertY)
    );
    assert!(map.stage(Command::Catalog, chord).is_err());
}
