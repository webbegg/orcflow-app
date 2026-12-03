//! Reading plugin folders.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use crate::Tier;
use crate::manifest::{DEFAULT_ENTRY, DEFAULT_ENTRY_TS, Manifest, ManifestError, is_script, parse_manifest};

/// The largest file a plugin may carry.
pub const MAX_FILE_BYTES: usize = 1 << 20;
/// The most files a plugin may carry.
pub const MAX_FILES: usize = 256;
const MAX_DEPTH: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    NoManifest,
    Manifest(ManifestError),
    /// The manifest's entry isn't among the files.
    NoEntry(String),
    /// This file is over [`MAX_FILE_BYTES`].
    TooLarge(String),
    TooMany,
    Io(String),
    /// Another folder of the same tier has this id too, so neither loads.
    Duplicate(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::NoManifest => f.write_str("no plugin.json"),
            LoadError::Manifest(e) => e.fmt(f),
            LoadError::NoEntry(e) => write!(f, "entry {e} is missing"),
            LoadError::TooLarge(p) => write!(f, "{p} is over {} KiB", MAX_FILE_BYTES / 1024),
            LoadError::TooMany => write!(f, "more than {MAX_FILES} files"),
            LoadError::Io(e) => f.write_str(e),
            LoadError::Duplicate(id) => write!(f, "another folder also has id {id}"),
        }
    }
}

/// A plugin read into memory, ready to run.
#[derive(Clone, Debug)]
pub struct Plugin {
    pub manifest: Manifest,
    pub tier: Tier,
    /// Its folder; `None` for one built in.
    pub dir: Option<PathBuf>,
    /// Kept files by `/`-separated path relative to the folder.
    pub files: BTreeMap<String, String>,
    /// BLAKE3 of the kept files, in hex: what the user trusts when they approve a plugin.
    pub digest: String,
}

impl Plugin {
    /// A plugin from files in memory: a built-in one.
    pub fn from_files<'a>(tier: Tier, files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Result<Plugin, LoadError> {
        let files = files.into_iter().filter(|(p, _)| kept(p)).map(|(p, s)| (p.to_owned(), s.to_owned())).collect();
        assemble(tier, None, files)
    }
}

fn assemble(tier: Tier, dir: Option<PathBuf>, files: BTreeMap<String, String>) -> Result<Plugin, LoadError> {
    let mut manifest = parse_manifest(files.get("plugin.json").ok_or(LoadError::NoManifest)?).map_err(LoadError::Manifest)?;
    // A TypeScript plugin may start from `init.ts`, as the script engine does without `init.js`.
    if manifest.entry == DEFAULT_ENTRY && !files.contains_key(DEFAULT_ENTRY) && files.contains_key(DEFAULT_ENTRY_TS) {
        DEFAULT_ENTRY_TS.clone_into(&mut manifest.entry);
    }
    if !files.contains_key(&manifest.entry) {
        return Err(LoadError::NoEntry(manifest.entry));
    }
    let digest = content_digest(&files);
    Ok(Plugin { manifest, tier, dir, files, digest })
}

/// Whether a plugin carries this file: its manifest, JavaScript and TypeScript modules (not
/// `.d.ts` declarations) outside hidden folders and `node_modules`, and `locales/<lang>.json`.
pub fn kept(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    match parts.as_slice() {
        ["plugin.json"] => true,
        ["locales", file] => file.ends_with(".json") && !file.starts_with('.'),
        _ => is_script(rel) && parts.iter().all(|p| !p.is_empty() && !p.starts_with('.') && *p != "node_modules"),
    }
}

/// Reads the plugin in `dir`: its kept files, never following a symlink.
pub fn read_dir(dir: &Path, tier: Tier) -> Result<Plugin, LoadError> {
    // The folder itself too: one swapped for a link after launch would lead elsewhere.
    let io = |e: std::io::Error| LoadError::Io(format!("{}: {e}", dir.display()));
    if !dir.symlink_metadata().map_err(io)?.is_dir() {
        return Err(LoadError::Io(format!("{}: not a folder", dir.display())));
    }
    let mut files = BTreeMap::new();
    walk(dir, "", 0, &mut files)?;
    assemble(tier, Some(dir.to_owned()), files)
}

fn walk(dir: &Path, prefix: &str, depth: usize, out: &mut BTreeMap<String, String>) -> Result<(), LoadError> {
    let io = |e: std::io::Error| LoadError::Io(format!("{}: {e}", dir.display()));
    for entry in fs::read_dir(dir).map_err(io)? {
        let entry = entry.map_err(io)?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
        let rel = format!("{prefix}{name}");
        let meta = entry.path().symlink_metadata().map_err(io)?;
        if meta.is_dir() {
            if depth < MAX_DEPTH && !name.starts_with('.') && name != "node_modules" {
                walk(&entry.path(), &format!("{rel}/"), depth + 1, out)?;
            }
        } else if meta.is_file() && kept(&rel) {
            if meta.len() > MAX_FILE_BYTES as u64 {
                return Err(LoadError::TooLarge(rel));
            }
            if out.len() >= MAX_FILES {
                return Err(LoadError::TooMany);
            }
            let text = read_checked(&entry.path(), &rel, &meta)?;
            out.insert(rel, text);
        }
    }
    Ok(())
}

/// A cheap summary of the kept files in `dir` (paths, sizes, modification times), never
/// following a symlink: what a watcher compares to see that a plugin changed, without reading it.
/// `None` when the folder can't be listed or is a link. It looks at no more than
/// [`MAX_ENTRIES`] entries, so a huge tree costs a bounded amount each time.
pub fn fingerprint(dir: &Path) -> Option<u64> {
    use std::hash::{Hash, Hasher};
    fn walk(dir: &Path, prefix: &str, depth: usize, seen: &mut usize, h: &mut impl Hasher) -> std::io::Result<()> {
        let mut entries: Vec<_> = fs::read_dir(dir)?.flatten().take(MAX_ENTRIES.saturating_sub(*seen)).collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            *seen += 1;
            if *seen > MAX_ENTRIES {
                break;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
            let rel = format!("{prefix}{name}");
            let Ok(meta) = entry.path().symlink_metadata() else { continue };
            if meta.is_dir() {
                if depth < MAX_DEPTH && !name.starts_with('.') && name != "node_modules" {
                    walk(&entry.path(), &format!("{rel}/"), depth + 1, seen, h)?;
                }
            } else if meta.is_file() && kept(&rel) {
                (rel, meta.len(), meta.modified().ok()).hash(h);
            }
        }
        Ok(())
    }
    if !dir.symlink_metadata().ok()?.is_dir() {
        return None;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    walk(dir, "", 0, &mut 0, &mut h).ok()?;
    Some(h.finish())
}

/// The most directory entries [`fingerprint`] looks at in one plugin folder.
pub const MAX_ENTRIES: usize = 4096;

/// Reads the file `checked` described (from `symlink_metadata`, so not a link), refusing it if
/// the path now opens something else (swapped for a link to a file outside the plugin, say), and
/// reading at most [`MAX_FILE_BYTES`] whatever its size is now.
fn read_checked(path: &Path, rel: &str, checked: &fs::Metadata) -> Result<String, LoadError> {
    use std::io::Read as _;
    let io = |e: std::io::Error| LoadError::Io(format!("{rel}: {e}"));
    let file = fs::File::open(path).map_err(io)?;
    let opened = file.metadata().map_err(io)?;
    if !opened.is_file() || !same_file(checked, &opened) {
        return Err(LoadError::Io(format!("{rel}: changed while it was read")));
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES as u64 + 1).read_to_end(&mut bytes).map_err(io)?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err(LoadError::TooLarge(rel.to_owned()));
    }
    String::from_utf8(bytes).map_err(|_| LoadError::Io(format!("{rel}: not UTF-8")))
}

#[cfg(unix)]
fn same_file(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    (a.dev(), a.ino()) == (b.dev(), b.ino())
}

/// Without inode numbers in std, only the type is compared, so a file swapped for a link to
/// another regular file is NOT caught here (open follows links); the read is still bounded.
/// Orcflow ships on unix today.
#[cfg(not(unix))]
fn same_file(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    a.file_type() == b.file_type()
}

/// Each path and body goes in with its length first, so no two sets of files hash alike by
/// moving bytes across a boundary.
fn content_digest(files: &BTreeMap<String, String>) -> String {
    let mut h = blake3::Hasher::new();
    for (path, body) in files {
        for part in [path.as_bytes(), body.as_bytes()] {
            h.update(&(part.len() as u64).to_le_bytes());
            h.update(part);
        }
    }
    h.finalize().to_hex().to_string()
}

/// Plugins found under some roots, one per id, sorted by id; and the folders that failed.
#[derive(Debug, Default)]
pub struct Discovery {
    pub plugins: Vec<Plugin>,
    pub errors: Vec<(PathBuf, LoadError)>,
}

/// Reads every folder in each root. A root that doesn't exist has nothing in it. Where two
/// plugins share an id, the higher tier wins; within a tier, the first folder by name, and the
/// other is an error.
pub fn discover(roots: &[(Tier, PathBuf)]) -> Discovery {
    discover_with(Vec::new(), roots)
}

/// [`discover`], with plugins already in memory (built-in ones) competing for their ids.
pub fn discover_with(known: Vec<Plugin>, roots: &[(Tier, PathBuf)]) -> Discovery {
    let mut found = Discovery::default();
    let mut candidates: Vec<Plugin> = known;
    for (tier, root) in roots {
        let Ok(entries) = fs::read_dir(root) else { continue };
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .map(|e| e.path())
            .collect();
        dirs.sort();
        for dir in dirs {
            match read_dir(&dir, *tier) {
                Ok(p) => candidates.push(p),
                Err(e) => found.errors.push((dir, e)),
            }
        }
    }
    // Each id goes to its highest tier. Two folders sharing an id in that tier both fail:
    // picking one by folder name would let a folder named to sort first take the other's data.
    let mut by_id: HashMap<String, Vec<Plugin>> = HashMap::new();
    for p in candidates {
        by_id.entry(p.manifest.id.clone()).or_default().push(p);
    }
    for (id, mut group) in by_id {
        let Some(top) = group.iter().map(|p| p.tier).max() else { continue };
        group.retain(|p| p.tier == top);
        if group.len() == 1 {
            found.plugins.extend(group);
        } else {
            for p in group {
                found.errors.push((p.dir.unwrap_or_default(), LoadError::Duplicate(id.clone())));
            }
        }
    }
    found.errors.sort_by(|a, b| a.0.cmp(&b.0));
    found.plugins.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    found
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::io::Write as _;

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("orcflow-read-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    #[test]
    fn a_file_swapped_for_a_symlink_after_the_check_is_refused() {
        let dir = scratch("swap");
        let (file, secret) = (dir.join("init.js"), dir.join("secret"));
        fs::write(&file, "module.exports = {};").unwrap();
        fs::write(&secret, "private key").unwrap();
        let checked = file.symlink_metadata().unwrap();
        // Between the check and the read, something swaps the file for a link.
        fs::remove_file(&file).unwrap();
        std::os::unix::fs::symlink(&secret, &file).unwrap();
        let err = read_checked(&file, "init.js", &checked).unwrap_err();
        assert!(matches!(err, LoadError::Io(ref m) if m.contains("changed")), "{err:?}");
    }

    #[test]
    fn a_file_that_grew_after_the_check_is_cut_off_at_the_limit() {
        let dir = scratch("grow");
        let file = dir.join("init.js");
        fs::write(&file, "module.exports = {};").unwrap();
        let checked = file.symlink_metadata().unwrap();
        let big = "-".repeat(MAX_FILE_BYTES + 10);
        fs::OpenOptions::new().append(true).open(&file).unwrap().write_all(big.as_bytes()).unwrap();
        assert_eq!(read_checked(&file, "init.js", &checked).unwrap_err(), LoadError::TooLarge("init.js".into()));
    }

    #[test]
    fn an_unchanged_file_reads_whole() {
        let dir = scratch("same");
        let file = dir.join("init.js");
        fs::write(&file, "module.exports = {};").unwrap();
        let checked = file.symlink_metadata().unwrap();
        assert_eq!(read_checked(&file, "init.js", &checked).unwrap(), "module.exports = {};");
    }
}
