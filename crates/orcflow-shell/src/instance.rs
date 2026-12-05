//! The key a running app claims so a second launch hands over to it (`rune::single_instance`).

use std::path::Path;

/// App `id`'s single-instance key: its data folder's name ([`orcflow_settings::app_dir_name`]:
/// `<id>-dev` in a `debug` build, so `cargo run` runs beside the installed app), and with
/// `data_root` (`$ORCFLOW_DATA_DIR`) "-" and the FNV-1a hash of where that folder is, as 8 hex
/// digits: a run on its own data folder (a test's, a second profile) never hands over to the
/// user's app, nor to one on another folder. The path is canonicalized, so a relative path, a
/// symlink or `..` to one folder gives one key; one that can't be (not there yet) is hashed as
/// given.
pub fn key(id: &str, debug: bool, data_root: Option<&Path>) -> String {
    let name = orcflow_settings::app_dir_name(id, debug);
    match data_root {
        None => name,
        Some(root) => {
            let at = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_owned());
            format!("{name}-{:08x}", fnv1a32(at.as_os_str().as_encoded_bytes()))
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
