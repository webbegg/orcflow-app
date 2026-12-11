//! Sleipnir plugins, the parts that need no VM: a plugin's `plugin.json` manifest, reading plugin
//! folders by [`Tier`] (only script, manifest and locale files, never through a symlink), and the
//! [`Life`] machine the host steps as it boots, reloads and disables them.
//!
//! A plugin is a folder:
//!
//! ```text
//! hello/
//!   plugin.json        {"id": "hello", "name": "Hello", "version": "1.0.0"}
//!   init.js            the entry: init.js, else init.ts (or the manifest's "entry")
//!   lib/*.js, lib/*.ts modules it requires
//!   locales/en.json    its strings
//! ```

mod files;
mod life;
mod manifest;

pub use files::{Discovery, LoadError, MAX_ENTRIES, MAX_FILE_BYTES, MAX_FILES, Plugin, discover, discover_with, fingerprint, kept, read_dir};
pub use life::{Effect, Event, Life, RESTARTS};
pub use manifest::{API, DEFAULT_ENTRY, DEFAULT_ENTRY_TS, Manifest, ManifestError, Permission, is_script, parse_manifest};

/// Where a plugin came from. A higher tier replaces a lower one with the same id: a plugin
/// being developed (`--plugin-dir`) over one the user installed, over one built in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    Bundled,
    User,
    Dev,
}
