//! Portable paths resolved from the executable, never from the working directory.
use std::path::PathBuf;

pub(crate) fn project_root() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("WIREBAY_HOME").map(PathBuf::from) {
        return path.is_absolute().then_some(path);
    }
    let exe = std::env::current_exe().ok()?;
    exe.ancestors()
        .skip(1)
        .find(|root| {
            (root.join("Cargo.toml").is_file() && root.join("SPEC.md").is_file())
                || (root.join("config").is_dir() && root.join("gfx").is_dir())
        })
        .map(PathBuf::from)
}

pub(crate) fn config_directory() -> Option<PathBuf> {
    project_root().map(|root| root.join("config"))
}

/// Read old preferences once if no portable copy exists; never write into XDG.
pub(crate) fn legacy_preferences() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|path| PathBuf::from(path).join(".config")))
        .map(|path| path.join("wirebay/preferences.json"))
}
