//! The key a running app claims so a second launch hands over to it (`rune::single_instance`).

use std::path::{Path, PathBuf};

/// App `id`'s single-instance key: its data folder's name ([`orcflow_settings::app_dir_name`]:
/// `<id>-dev` in a `debug` build, so `cargo run` runs beside the installed app), and with
/// `data_root` (`$ORCFLOW_DATA_DIR`) "-" and the FNV-1a hash of where that folder is, as 8 hex
/// digits: a run on its own data folder (a test's, a second profile) never hands over to the
/// user's app, nor to one on another folder. The path is resolved (its nearest existing folder
/// canonicalized, the rest appended), so a relative path, a symlink or `..` to one folder gives
/// one key, before the folder is made and after.
pub fn key(id: &str, debug: bool, data_root: Option<&Path>) -> String {
    let name = orcflow_settings::app_dir_name(id, debug);
    match data_root {
        None => name,
        Some(root) => format!("{name}-{:08x}", fnv1a32(resolved(root).as_os_str().as_encoded_bytes())),
    }
}

/// Where `path` is: its nearest folder that exists, canonicalized (absolute, links followed),
/// and the rest of it after that, so a folder has one answer before it is made and after. As
/// given when nothing of it resolves.
fn resolved(path: &Path) -> PathBuf {
    let Ok(abs) = std::path::absolute(path) else { return path.to_owned() };
    let mut rest = Vec::new();
    let mut at = abs.as_path();
    loop {
        if let Ok(real) = std::fs::canonicalize(at) {
            return rest.iter().rev().fold(real, |p, part| p.join(part));
        }
        match (at.parent(), at.file_name()) {
            (Some(parent), Some(part)) => {
                rest.push(part.to_owned());
                at = parent;
            }
            // `..` or `.` in what doesn't exist yet: the path as written, made absolute.
            _ => return abs,
        }
    }
}

/// This process's key: [`key`] with `$ORCFLOW_DATA_DIR` when it is set and not empty.
pub fn current(id: &str) -> String {
    let root = std::env::var_os(orcflow_settings::DATA_DIR_ENV).filter(|v| !v.is_empty());
    key(id, cfg!(debug_assertions), root.as_deref().map(Path::new))
}

/// FNV-1a, 32 bits: small, and the same on every OS and build.
pub fn fnv1a32(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |h, b| (h ^ u32::from(*b)).wrapping_mul(0x0100_0193))
}
