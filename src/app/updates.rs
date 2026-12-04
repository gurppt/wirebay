//! Optional network actions. Signature verification and file replacement live in the Linux installer.
use super::App;
use crate::{
    commands::{config_directory, Chord, ENTER, ESC},
    layout::Viewport,
};
use serde::Deserialize;
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicU8, Ordering},
        mpsc::{self, Receiver},
        Arc,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const API: &str = "https://api.github.com/repos/gurppt/wirebay/releases/latest";
const DOWNLOADS: &str = "https://github.com/gurppt/wirebay/releases/download/";
const DOWNLOADING: u8 = 0;
const CANCELLED: u8 = 1;
const INSTALLING: u8 = 2;

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    body: Option<String>,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
}

struct Release {
    version: String,
    notes: String,
    bytes: u64,
    urls: [String; 3],
}

#[derive(Default)]
pub(crate) struct Updates {
    pub open: bool,
    pub message: String,
    release: Option<Release>,
    task: Option<Receiver<Result<Option<Release>, String>>>,
    installing: bool,
    transfer: Option<Arc<AtomicU8>>,
}

fn version(text: &str) -> Option<[u32; 3]> {
    let chunks: Vec<_> = text.split('.').collect();
    let [a, b, c] = chunks.as_slice() else {
        return None;
    };
    let parse = |s: &str| {
        if s.is_empty()
            || !s.bytes().all(|v| v.is_ascii_digit())
            || s.starts_with('0') && s.len() > 1
        {
            return None;
        }
        s.parse().ok()
    };
    Some([parse(a)?, parse(b)?, parse(c)?])
}

fn platform() -> Option<&'static str> {
    match (
        std::env::consts::OS,
        std::env::consts::ARCH,
        cfg!(target_env = "musl"),
    ) {
        ("linux", "x86_64", false) => Some("x86_64-unknown-linux-gnu"),
        ("linux", "x86", true) => Some("i686-unknown-linux-musl"),
        _ => None,
    }
}

fn available(data: &[u8], target: &str, installed: &str) -> Result<Option<Release>, String> {
    let release: GitHubRelease = serde_json::from_slice(data).map_err(|error| error.to_string())?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let tag = release
        .tag_name
        .strip_prefix('v')
        .unwrap_or(&release.tag_name);
    let next = version(tag).ok_or("Tag stable requis")?;
    if version(installed).is_none_or(|current| current >= next) {
        return Ok(None);
    }
    let archive = format!("wirebay-{tag}-{target}.tar.gz");
    let prefix = format!("{DOWNLOADS}{}/", release.tag_name);
    let names = [
        archive.clone(),
        format!("{archive}.sha256"),
        format!("{archive}.sig"),
    ];
    let mut urls = [String::new(), String::new(), String::new()];
    let mut bytes = 0;
    for (i, name) in names.into_iter().enumerate() {
        let expected = format!("{prefix}{name}");
        let limit = if i == 0 { 32 * 1024 * 1024 } else { 8192 };
        let asset = release
            .assets
            .iter()
            .find(|asset| {
                asset.name == name
                    && asset.browser_download_url == expected
                    && (1..=limit).contains(&asset.size)
            })
            .ok_or("Artefacts signés absents pour cette plateforme")?;
        urls[i] = expected;
        if i == 0 {
            bytes = asset.size;
        }
    }
    let notes = release
        .body
        .unwrap_or_default()
        .chars()
        .filter(|&ch| !ch.is_control() || ch == '\n')
        .take(1500)
        .collect();
    Ok(Some(Release {
        version: tag.into(),
        notes,
        bytes,
        urls,
    }))
}

fn curl(url: &str, limit: u64) -> Command {
    let mut process = Command::new("curl");
    process.args([
        "--disable",
        "--location",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--connect-timeout",
        "6",
        "--max-time",
        "24",
        "--max-filesize",
        &limit.to_string(),
        "--fail",
        "--silent",
        "--show-error",
        url,
    ]);
    process
}

fn check() -> Result<Option<Release>, String> {
    let target = platform().ok_or("Plateforme non prise en charge par les mises à jour")?;
    let output = curl(API, 512 * 1024)
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err("GitHub Releases inaccessible".into());
    }
    available(&output.stdout, target, env!("CARGO_PKG_VERSION"))
}

fn install(release: Release, key: &Path, transfer: &AtomicU8) -> Result<Option<Release>, String> {
    let root = std::env::temp_dir();
    let staging = Command::new("mktemp")
        .arg("-d")
        .arg(root.join("wirebay-update.XXXXXX"))
        .output()
        .map_err(|error| error.to_string())?;
    if !staging.status.success() {
        return Err("Dossier temporaire de mise à jour indisponible".into());
    }
    let directory = std::path::PathBuf::from(String::from_utf8_lossy(&staging.stdout).trim());
    let result = (|| {
        let mut files = Vec::new();
        for (i, url) in release.urls.iter().enumerate() {
            if transfer.load(Ordering::Acquire) == CANCELLED {
                return Err("Téléchargement annulé".into());
            }
            let path = directory.join(url.rsplit('/').next().unwrap());
            let status = curl(url, if i == 0 { 32 * 1024 * 1024 } else { 8192 })
                .arg("--output")
                .arg(&path)
                .status()
                .map_err(|error| error.to_string())?;
            if !status.success() {
                return Err("Téléchargement de la mise à jour interrompu".into());
            }
            files.push(path);
        }
        if transfer
            .compare_exchange(DOWNLOADING, INSTALLING, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err("Téléchargement annulé".into());
        }
        let current = std::env::current_exe().map_err(|error| error.to_string())?;
        let mut child = Command::new("sh")
            .args(["-s", "--", "install"])
            .arg(key)
            .args(&files)
            .arg(current)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| error.to_string())?;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(include_bytes!("../../tools/update-linux.sh"))
            .map_err(|error| error.to_string())?;
        let output = child
            .wait_with_output()
            .map_err(|error| error.to_string())?;
        if output.status.success() {
            Ok(None)
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
        }
    })();
    let _ = std::fs::remove_dir_all(directory);
    result
}

impl Updates {
    pub(crate) fn bounds(width: i32, height: i32) -> Viewport {
        let w = (width - 24).clamp(1, 620);
        Viewport {
            x: (width - w) / 2,
            y: (height - 262) / 2,
            width: w,
            height: 262,
        }
    }

    pub(crate) fn pending(&self) -> bool {
        self.task.is_some()
    }

    pub(crate) fn description(&self) -> Option<String> {
        let release = self.release.as_ref()?;
        Some(format!(
            "Wirebay {} / {} Kio\n{}",
            release.version,
            release.bytes.div_ceil(1024),
            release.notes
        ))
    }

    pub(crate) fn can_install(&self) -> bool {
        self.release.is_some() && trusted_key().is_some()
    }

    fn launch(&mut self, work: impl FnOnce() -> Result<Option<Release>, String> + Send + 'static) {
        let (sender, receiver) = mpsc::channel();
        match std::thread::Builder::new()
            .name("wirebay-updates".into())
            .spawn(move || {
                let _ = sender.send(work());
            }) {
            Ok(_) => self.task = Some(receiver),
            Err(error) => self.message = error.to_string(),
        }
    }

    fn start_check(&mut self) {
        if self.pending() {
            return;
        }
        self.release = None;
        self.installing = false;
        self.message = "Recherche d’une version stable…".into();
        self.launch(check);
    }
}

fn trusted_key() -> Option<std::path::PathBuf> {
    config_directory()
        .map(|directory| directory.join("release-key.pem"))
        .filter(|path| path.is_file())
}

impl App {
    pub(super) fn open_updates(&mut self) {
        self.updates.open = true;
        if self.updates.message.is_empty() {
            self.updates.message = "Vérifier sur GitHub Releases".into();
        }
    }

    pub(crate) fn maybe_check_updates(&mut self) {
        if !self.preferences.check_updates || trusted_key().is_none() || platform().is_none() {
            return;
        }
        let Some(config) = config_directory() else {
            return;
        };
        let path = config.join("last-update-check");
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let last = std::fs::read_to_string(&path)
            .ok()
            .and_then(|value| value.parse::<u64>().ok());
        if last
            .is_some_and(|last| now.saturating_sub(last) < Duration::from_secs(7 * 86400).as_secs())
        {
            return;
        }
        let saved = std::fs::create_dir_all(config).and_then(|()| {
            wirebay::document::project::atomic_write(&path, now.to_string().as_bytes(), true)
        });
        if saved.is_ok() {
            self.updates.start_check();
        }
    }

    pub(crate) fn poll_updates(&mut self) -> bool {
        let Some(task) = &self.updates.task else {
            return false;
        };
        let result = match task.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Disconnected) => Err("Mise à jour interrompue".into()),
            Err(mpsc::TryRecvError::Empty) => return false,
        };
        self.updates.task = None;
        self.updates.transfer = None;
        self.updates.message = match result {
            Ok(Some(release)) => {
                self.updates.release = Some(release);
                if self.updates.can_install() {
                    "Version disponible / Installer après sauvegarde".into()
                } else {
                    "Version disponible / Clé release-key.pem nécessaire".into()
                }
            }
            Ok(None) if self.updates.installing => "Version installée / Relancer Wirebay".into(),
            Ok(None) => "Aucune mise à jour stable disponible".into(),
            Err(error) => error,
        };
        if !self.updates.open {
            self.status.clone_from(&self.updates.message);
        }
        true
    }

    pub(super) fn update_key(&mut self, chord: Chord) {
        match chord.key() {
            ESC => {
                if let Some(transfer) = &self.updates.transfer {
                    if transfer
                        .compare_exchange(
                            DOWNLOADING,
                            CANCELLED,
                            Ordering::AcqRel,
                            Ordering::Acquire,
                        )
                        .is_ok()
                    {
                        self.updates.message = "Annulation du téléchargement…".into();
                    }
                }
                self.updates.open = false;
            }
            ENTER if !self.updates.pending() => {
                if self.updates.can_install() {
                    if self.project_changed() {
                        self.updates.message =
                            "Enregistrer l’installation avant la mise à jour".into();
                        return;
                    }
                    if let Some((release, key)) = self.updates.release.take().zip(trusted_key()) {
                        self.updates.installing = true;
                        self.updates.message =
                            "Téléchargement et vérification de la signature…".into();
                        let transfer = Arc::new(AtomicU8::new(DOWNLOADING));
                        self.updates.transfer = Some(Arc::clone(&transfer));
                        self.updates
                            .launch(move || install(release, &key, &transfer));
                    }
                } else {
                    self.updates.start_check();
                }
            }
            _ => {}
        }
    }
}

#[test]
fn latest_asset_must_be_stable_signed_for_the_current_platform() {
    let tag = "v1.2.3";
    let target = "x86_64-unknown-linux-gnu";
    let archive = format!("wirebay-1.2.3-{target}.tar.gz");
    let names = [
        archive.clone(),
        format!("{archive}.sha256"),
        format!("{archive}.sig"),
    ];
    let assets: Vec<_> = names.into_iter().map(|name| serde_json::json!({
        "name": name, "size": 24, "browser_download_url": format!("{DOWNLOADS}{tag}/{name}"),
    })).collect();
    let mut data = serde_json::json!({ "tag_name": tag, "body": "Release notes", "draft": false, "prerelease": false, "assets": assets });
    let parsed =
        |data: &serde_json::Value, current| available(data.to_string().as_bytes(), target, current);
    assert_eq!(parsed(&data, "1.1.0").unwrap().unwrap().version, "1.2.3");
    assert!(parsed(&data, "1.2.3").unwrap().is_none());
    data["assets"][2]["browser_download_url"] = "https://example.com/package.sig".into();
    assert!(parsed(&data, "1.0.0").is_err());
    data["prerelease"] = true.into();
    assert!(parsed(&data, "1.0.0").unwrap().is_none());
}
