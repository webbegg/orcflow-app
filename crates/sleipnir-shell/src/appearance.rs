//! The desktop's light or dark, and its reduced motion, as the app's last run saw them
//! (`rune::last_appearance`), so a window's first frame draws in them at once.
//!
//! Linux asks the desktop portal for the appearance over D-Bus. Without what the last run saw,
//! the first frame waits for that answer (up to a tenth of a second when the portal is
//! starting); with it, the first frame draws at once and the portal's answer redraws only when
//! it differs. Windows and macOS report the appearance without a wait: there Rune ignores it,
//! and [`keep`] asks nothing of it.
//!
//! It lives in the app's data folder beside `settings.json`, as `appearance.json`: launch state
//! the app writes, not a preference the user sets.

use std::path::{Path, PathBuf};

use rune::Appearance;
use serde_json::{Value, json};

const FILE: &str = "appearance.json";

/// Hands Rune what the last run saw, and keeps each new answer in `data_dir`, before the first
/// window opens. Only on Linux, and never in a headless run (which touches no user data).
pub fn keep(data_dir: Option<PathBuf>, headless: bool) {
    if !cfg!(target_os = "linux") || headless {
        return;
    }
    if let Some(dir) = data_dir {
        rune::last_appearance(load(&dir), move |seen| save(&dir, seen));
    }
}

/// What [`save`] last kept in `dir`; `None` on a first run or when the file can't be read.
pub fn load(dir: &Path) -> Option<Appearance> {
    let bytes = std::fs::read(dir.join(FILE)).ok()?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    let dark = match v.get("dark")? {
        Value::Null => None,
        d => Some(d.as_bool()?),
    };
    Some(Appearance { dark, reduced_motion: v.get("reducedMotion")?.as_bool()? })
}

/// Keeps `seen` in `dir` for the next launch. Rune calls it on a worker thread; a failed write
/// only costs the next launch's first frame its head start, so it is logged and dropped.
pub fn save(dir: &Path, seen: Appearance) {
    let body = json!({ "dark": seen.dark, "reducedMotion": seen.reduced_motion });
    let path = dir.join(FILE);
    if let Err(e) = std::fs::create_dir_all(dir).and_then(|()| sleipnir_settings::durable::write(&path, body.to_string().as_bytes())) {
        crate::log::warn(format_args!("appearance not kept in {}: {e}", path.display()));
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sleipnir-appearance-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_appearance_a_run_saw_is_what_the_next_launch_loads() {
        let dir = temp_dir("round-trip");
        assert_eq!(load(&dir), None, "a first run has none");
        for seen in [
            Appearance { dark: Some(true), reduced_motion: false },
            Appearance { dark: Some(false), reduced_motion: true },
            Appearance { dark: None, reduced_motion: false },
        ] {
            save(&dir, seen);
            assert_eq!(load(&dir), Some(seen));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_unreadable_appearance_file_is_no_appearance() {
        let dir = temp_dir("unreadable");
        std::fs::create_dir_all(&dir).unwrap();
        for body in ["not json", "{}", r#"{"dark": "yes", "reducedMotion": false}"#, r#"{"dark": true}"#] {
            std::fs::write(dir.join(FILE), body).unwrap();
            assert_eq!(load(&dir), None, "{body}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
