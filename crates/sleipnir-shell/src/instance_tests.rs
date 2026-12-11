//! The single-instance key: the data folder's name, and with `SLEIPNIR_DATA_DIR` set, a hash of
//! where that folder is, so two runs on two data folders never hand over to each other.

use std::path::{Component, Path, PathBuf};

use crate::instance::{fnv1a32, key};

/// A fresh temp folder, removed when dropped (a failing test's too).
struct Temp(PathBuf);

impl std::ops::Deref for Temp {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp_dir(name: &str) -> Temp {
    let dir = std::env::temp_dir().join(format!("sleipnir-instance-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Temp(dir)
}

/// `to` from the current directory: up to the root, then down.
fn relative(to: &Path) -> PathBuf {
    let here = std::env::current_dir().unwrap();
    let ups = here.components().filter(|c| matches!(c, Component::Normal(_))).count();
    let mut path: PathBuf = std::iter::repeat_n("..", ups).collect();
    path.extend(to.components().filter(|c| matches!(c, Component::Normal(_))));
    path
}

#[test]
fn instance_key_hashes_with_fnv1a_32() {
    assert_eq!(fnv1a32(b""), 0x811c_9dc5);
    assert_eq!(fnv1a32(b"a"), 0xe40c_292c);
    assert_eq!(fnv1a32(b"foobar"), 0xbf9c_f968);
}

/// Without `SLEIPNIR_DATA_DIR` the key is the data folder's name, as before: the installed app's
/// handover is unchanged.
#[test]
fn instance_key_without_a_data_root_is_the_folders_name() {
    assert_eq!(key("sleipnir-menubar", true, None), "sleipnir-menubar-dev");
    assert_eq!(key("sleipnir-menubar", false, None), "sleipnir-menubar");
}

/// With one, the name, "-" and 8 hex digits of where it is.
#[test]
fn instance_key_with_a_data_root_adds_where_it_is() {
    let dir = temp_dir("shape");
    let k = key("sleipnir-menubar", true, Some(&dir));
    let (name, hash) = k.rsplit_once('-').unwrap();
    assert_eq!(name, "sleipnir-menubar-dev");
    assert_eq!(hash.len(), 8, "{k}");
    assert!(hash.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "{k}");
}

/// One folder gives one key however it is named: relative, absolute, through a symlink (macOS's
/// temp dir is under `/var`, a link to `/private/var`) or with `..` in it.
#[test]
fn instance_key_one_folder_one_key_relative_or_absolute() {
    let dir = temp_dir("same");
    let abs = key("app", false, Some(&dir));
    assert_eq!(key("app", false, Some(&relative(&dir))), abs, "relative");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    assert_eq!(key("app", false, Some(&dir.join("sub").join(".."))), abs, "through a subfolder");
}

/// Two folders, two keys: a test run never hands over to the user's app, nor to another.
#[test]
fn instance_key_two_folders_two_keys() {
    let (a, b) = (temp_dir("a"), temp_dir("b"));
    assert_ne!(key("app", false, Some(&a)), key("app", false, Some(&b)));
    assert_ne!(key("app", false, Some(&a)), key("app", false, None));
}

/// A folder that doesn't exist yet (the app makes it) has the key it will have once it does:
/// the first launch and the next agree, through a symlink (macOS's temp dir) or a relative path.
#[test]
fn instance_key_a_missing_folder_keeps_its_key_once_made() {
    let parent = temp_dir("later");
    let later = parent.join("data").join("deeper");
    let before = [key("app", false, Some(&later)), key("app", false, Some(&relative(&later)))];
    std::fs::create_dir_all(&later).unwrap();
    let after = key("app", false, Some(&later));
    assert_eq!(before, [after.clone(), after]);
}

/// `..` after a folder that doesn't exist yet: making the data folder makes that one too (as
/// `create_dir_all` does), and the key stays the one of where it ends up.
#[test]
fn instance_key_dotdot_after_a_missing_folder_keeps_its_key() {
    let parent = temp_dir("dotdot");
    let odd = parent.join("missing").join("..").join("x");
    let before = key("app", false, Some(&odd));
    std::fs::create_dir_all(&odd).unwrap();
    assert_eq!(key("app", false, Some(&odd)), before, "after it is made");
    assert_eq!(key("app", false, Some(&parent.join("x"))), before, "where it is");
}

/// A path spelled with `.` or with `..` climbing past the root keys as the plain path (the path
/// and the OS normalize those before `resolved` sees them; the `..` it handles itself is the
/// one after a missing folder, pinned below and above).
#[test]
fn instance_key_spelled_with_dots_keys_as_the_plain_path() {
    let parent = temp_dir("dots");
    let plain = key("app", false, Some(&parent.join("a").join("b")));
    assert_eq!(key("app", false, Some(&parent.join("a").join(".").join("b"))), plain, "`.`");
    let root = std::path::absolute("/").unwrap();
    let deep: PathBuf = root.join("..").join("..").join(parent.strip_prefix(&root).unwrap()).join("a").join("b");
    assert_eq!(key("app", false, Some(&deep)), plain, "`..` stops at the root");
}

/// A link to the data folder's parent, then `..` after a missing folder: the link is followed,
/// the rest taken as written, before and after the folder is made.
#[cfg(unix)]
#[test]
fn instance_key_a_link_then_dotdot_after_a_missing_folder() {
    let parent = temp_dir("link");
    std::fs::create_dir_all(parent.join("real")).unwrap();
    std::os::unix::fs::symlink(parent.join("real"), parent.join("alias")).unwrap();
    let odd = parent.join("alias").join("missing").join("..").join("x");
    let before = key("app", false, Some(&odd));
    assert_eq!(before, key("app", false, Some(&parent.join("real").join("x"))), "through the link");
    std::fs::create_dir_all(&odd).unwrap();
    assert_eq!(key("app", false, Some(&odd)), before, "after it is made");
}

/// The tests leave no folders behind.
#[test]
fn instance_key_temp_folders_go() {
    let path = temp_dir("gone").0.clone();
    assert!(!path.exists());
}
