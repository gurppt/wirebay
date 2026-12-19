//! Bounded portable file browsing and on-disk change detection.
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    size: u64,
    modified: Option<SystemTime>,
}

impl Stamp {
    pub fn read(path: &Path) -> Option<Self> {
        let metadata = fs::metadata(path).ok()?;
        Some(Self {
            size: metadata.len(),
            modified: metadata.modified().ok(),
        })
    }
}

pub struct Browser {
    pub directory: PathBuf,
    pub entries: Vec<(PathBuf, bool)>,
    pub selected: usize,
    pub offset: usize,
    pub truncated: bool,
}

impl Browser {
    pub const ROW: i32 = 19;
    pub const ROWS: usize = 11;

    pub fn open(path: &Path) -> Result<Self, String> {
        let directory = fs::canonicalize(path).map_err(|error| error.to_string())?;
        let mut entries = Vec::new();
        let mut files = fs::read_dir(&directory).map_err(|error| error.to_string())?;
        for entry in files.by_ref().take(4096) {
            let path = entry.map_err(|error| error.to_string())?.path();
            let directory = path.is_dir();
            entries.push((path, directory));
        }
        entries.sort_by(|(a, ad), (b, bd)| bd.cmp(ad).then(a.cmp(b)));
        if let Some(parent) = directory.parent() {
            entries.insert(0, (parent.to_path_buf(), true));
        }
        Ok(Self {
            directory,
            entries,
            selected: 0,
            offset: 0,
            truncated: files.next().is_some(),
        })
    }

    pub fn label(&self, index: usize) -> String {
        let (path, directory) = &self.entries[index];
        if self.directory.parent() == Some(path.as_path()) {
            return "↑  Dossier parent".into();
        }
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy();
        if *directory {
            format!("[+] {name}")
        } else {
            name.into_owned()
        }
    }

    pub fn select(&mut self, delta: isize) {
        self.selected = self
            .selected
            .saturating_add_signed(delta)
            .min(self.entries.len().saturating_sub(1));
        self.offset = self
            .offset
            .clamp(self.selected.saturating_sub(Self::ROWS - 1), self.selected);
    }
}
