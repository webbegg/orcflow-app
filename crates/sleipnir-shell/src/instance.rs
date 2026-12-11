//! The key a running app claims so a second launch hands over to it (`rune::single_instance`).

use std::path::{Component, Path, PathBuf};

/// App `id`'s single-instance key: its data folder's name ([`sleipnir_settings::app_dir_name`]:
/// `<id>-dev` in a `debug` build, so `cargo run` runs beside the installed app), and with
/// `data_root` (`$SLEIPNIR_DATA_DIR`) "-" and the FNV-1a hash of where that folder is, as 8 hex
/// digits: a run on its own data folder (a test's, a second profile) never hands over to the
/// user's app, nor to one on another folder. The path is resolved (its nearest existing folder
/// canonicalized, the rest appended), so a relative path, a symlink or `..` to one folder gives
/// one key, before the folder is made and after.
pub fn key(id: &str, debug: bool, data_root: Option<&Path>) -> String {
    let name = sleipnir_settings::app_dir_name(id, debug);
    match data_root {
        None => name,
        Some(root) => format!("{name}-{:08x}", fnv1a32(resolved(root).as_os_str().as_encoded_bytes())),
    }
}

/// Where `path` is: the longest start of it that exists, canonicalized (absolute, links
/// followed), and the rest of it after that, its `.` and `..` taken as written (as
/// `create_dir_all` makes them), so a folder has one answer before it is made and after. As
/// given when nothing of it resolves.
fn resolved(path: &Path) -> PathBuf {
    let Ok(abs) = std::path::absolute(path) else { return path.to_owned() };
    let parts: Vec<Component> = abs.components().collect();
    for there in (1..=parts.len()).rev() {
        let Ok(mut real) = std::fs::canonicalize(parts[..there].iter().collect::<PathBuf>()) else { continue };
        for part in &parts[there..] {
            match part {
                Component::ParentDir => {
                    real.pop();
                }
                Component::Normal(name) => real.push(name),
                Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
            }
        }
        return real;
    }
    abs
}

/// This process's key: [`key`] with `$SLEIPNIR_DATA_DIR` when it is set and not empty.
pub fn current(id: &str) -> String {
    let root = std::env::var_os(sleipnir_settings::DATA_DIR_ENV).filter(|v| !v.is_empty());
    key(id, cfg!(debug_assertions), root.as_deref().map(Path::new))
}

/// FNV-1a, 32 bits: small, and the same on every OS and build.
pub fn fnv1a32(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |h, b| (h ^ u32::from(*b)).wrapping_mul(0x0100_0193))
}
