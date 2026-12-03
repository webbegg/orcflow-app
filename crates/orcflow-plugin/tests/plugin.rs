#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use orcflow_plugin::{
    Effect, Event, Life, LoadError, ManifestError, Permission, Tier, discover, kept, parse_manifest, read_dir,
};

fn scratch() -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "orcflow-plugin-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, rel: &str, body: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn plugin(root: &Path, folder: &str, id: &str) -> PathBuf {
    let dir = root.join(folder);
    write(&dir, "plugin.json", &format!(r#"{{"id":"{id}","name":"Hello {folder}","version":"1.0.0"}}"#));
    write(&dir, "init.js", "module.exports = {};");
    dir
}

// --- manifest ---

#[test]
fn a_minimal_manifest_gets_defaults() {
    let m = parse_manifest(r#"{"id":"hello","name":"Hello","version":"0.1.0"}"#).unwrap();
    assert_eq!(m.id, "hello");
    assert_eq!(m.name, "Hello");
    assert_eq!(m.entry, "init.js");
    assert_eq!(m.api, 1);
    assert_eq!(m.description, "");
    assert!(m.permissions.is_empty(), "a plugin reaches nothing outside the app unless it asks");
}

#[test]
fn a_manifest_asks_for_permissions_by_name() {
    let m = parse_manifest(r#"{"id":"a","name":"A","version":"1","permissions":["windows","windows"]}"#).unwrap();
    assert_eq!(m.permissions, vec![Permission::Windows], "each once");
    assert!(m.has(Permission::Windows));
    assert!(parse_manifest(r#"{"id":"a","name":"A","version":"1","permissions":[]}"#).unwrap().permissions.is_empty());
}

#[test]
fn a_permission_this_build_does_not_know_is_refused() {
    // Run without it, the plugin would fail in ways its author never saw.
    assert_eq!(
        parse_manifest(r#"{"id":"a","name":"A","version":"1","permissions":["windows","network"]}"#).unwrap_err(),
        ManifestError::Permission("network".into())
    );
    for bad in [r#""windows""#, r#"[3]"#, r#"{"windows":true}"#] {
        let json = format!(r#"{{"id":"a","name":"A","version":"1","permissions":{bad}}}"#);
        assert!(matches!(parse_manifest(&json).unwrap_err(), ManifestError::Permission(_)), "{bad}");
    }
    let why = ManifestError::Permission("network".into()).to_string();
    assert!(why.contains("network") && why.contains("windows"), "{why}");
}

#[test]
fn ids_are_lowercase_words_without_dots() {
    // No dots: `acme` could otherwise add `acme.vault.x`, a command in plugin `acme.vault`'s space.
    for good in ["hello", "acme-clock", "a1-b-c-2"] {
        let json = format!(r#"{{"id":"{good}","name":"x","version":"1"}}"#);
        assert!(parse_manifest(&json).is_ok(), "{good}");
    }
    for bad in ["", "Hello", "1abc", "acme.clock", "a..b", "a/b", ".a", "a.", "a b", &"x".repeat(65)] {
        let json = format!(r#"{{"id":"{bad}","name":"x","version":"1"}}"#);
        assert_eq!(parse_manifest(&json).unwrap_err(), ManifestError::Id, "{bad:?}");
    }
}

#[test]
fn a_bad_manifest_says_why() {
    assert_eq!(parse_manifest("not json").unwrap_err(), ManifestError::Json);
    assert_eq!(parse_manifest(r#"{"id":"a","version":"1"}"#).unwrap_err(), ManifestError::Name);
    assert_eq!(parse_manifest(r#"{"id":"a","name":" ","version":"1"}"#).unwrap_err(), ManifestError::Name);
    assert_eq!(parse_manifest(r#"{"id":"a","name":"A"}"#).unwrap_err(), ManifestError::Version);
    for entry in ["../x.js", "/abs.js", "init.luau", "types.d.ts", "a\\b.js", "a/../b.ts"] {
        let json = format!(r#"{{"id":"a","name":"A","version":"1","entry":"{}"}}"#, entry.replace('\\', "\\\\"));
        assert_eq!(parse_manifest(&json).unwrap_err(), ManifestError::Entry, "{entry}");
    }
    assert_eq!(
        parse_manifest(r#"{"id":"a","name":"A","version":"1","api":99}"#).unwrap_err(),
        ManifestError::Api(99)
    );
}

// --- files ---

#[test]
fn only_script_and_manifest_files_are_kept() {
    for yes in ["init.js", "init.ts", "lib/util.js", "lib/view.ts", "plugin.json", "locales/en.json"] {
        assert!(kept(yes), "{yes}");
    }
    for no in [
        "README.md",
        "build.sh",
        "locales/x/en.json",
        "lib/data.json",
        ".git/config",
        "node_modules/a.js",
        "init.luau",
        ".luaurc",
        "types.d.ts",
    ] {
        assert!(!kept(no), "{no}");
    }
}

#[test]
fn reading_a_folder_takes_kept_files_and_hashes_them() {
    let root = scratch();
    let dir = plugin(&root, "hello", "hello");
    write(&dir, "lib/util.js", "module.exports = 1;");
    write(&dir, "README.md", "ignored");
    let p = read_dir(&dir, Tier::User).unwrap();
    assert_eq!(p.manifest.id, "hello");
    assert_eq!(p.tier, Tier::User);
    let names: Vec<&str> = p.files.keys().map(String::as_str).collect();
    assert_eq!(names, ["init.js", "lib/util.js", "plugin.json"]);

    let before = p.digest.clone();
    assert_eq!(before.len(), 64, "a BLAKE3 digest in hex: {before}");
    assert!(before.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(read_dir(&dir, Tier::User).unwrap().digest, before, "same files, same digest");
    write(&dir, "README.md", "changed");
    assert_eq!(read_dir(&dir, Tier::User).unwrap().digest, before, "ignored files don't count");
    write(&dir, "lib/util.js", "module.exports = 2;");
    assert_ne!(read_dir(&dir, Tier::User).unwrap().digest, before);
    // Moving bytes between a path and its contents changes the digest too.
    let a = orcflow_plugin::Plugin::from_files(Tier::User, [("plugin.json", MANIFEST), ("init.js", "x"), ("a.js", "b")]).unwrap();
    let b = orcflow_plugin::Plugin::from_files(Tier::User, [("plugin.json", MANIFEST), ("init.js", "x"), ("a.jsb", "")]).unwrap();
    assert_ne!(a.digest, b.digest);
}

const MANIFEST: &str = r#"{"id":"m","name":"M","version":"1"}"#;

#[test]
fn a_folder_without_its_entry_or_manifest_fails() {
    let root = scratch();
    let dir = root.join("empty");
    fs::create_dir_all(&dir).unwrap();
    assert_eq!(read_dir(&dir, Tier::User).unwrap_err(), LoadError::NoManifest);
    write(&dir, "plugin.json", r#"{"id":"a","name":"A","version":"1","entry":"main.js"}"#);
    assert_eq!(read_dir(&dir, Tier::User).unwrap_err(), LoadError::NoEntry("main.js".into()));
    // A Luau plugin from before: its init.luau isn't read, so its default entry is missing.
    write(&dir, "plugin.json", r#"{"id":"a","name":"A","version":"1"}"#);
    write(&dir, "init.luau", "return {}");
    assert_eq!(read_dir(&dir, Tier::User).unwrap_err(), LoadError::NoEntry("init.js".into()));
    write(&dir, "plugin.json", "{");
    assert_eq!(read_dir(&dir, Tier::User).unwrap_err(), LoadError::Manifest(ManifestError::Json));
}

#[test]
fn an_oversized_file_fails_the_plugin() {
    let root = scratch();
    let dir = plugin(&root, "big", "big");
    write(&dir, "huge.js", &"-".repeat(orcflow_plugin::MAX_FILE_BYTES + 1));
    assert_eq!(read_dir(&dir, Tier::User).unwrap_err(), LoadError::TooLarge("huge.js".into()));
}

#[test]
fn a_typescript_plugin_starts_from_init_ts() {
    let root = scratch();
    let dir = root.join("typed");
    write(&dir, "plugin.json", r#"{"id":"typed","name":"Typed","version":"1"}"#);
    write(&dir, "init.ts", "export default {};");
    assert_eq!(read_dir(&dir, Tier::User).unwrap().manifest.entry, "init.ts");
    // With both, init.js comes first, as the script engine picks it.
    write(&dir, "init.js", "module.exports = {};");
    assert_eq!(read_dir(&dir, Tier::User).unwrap().manifest.entry, "init.js");
}

#[test]
fn an_entry_the_manifest_names_is_never_swapped_for_another() {
    let root = scratch();
    let dir = root.join("named");
    write(&dir, "plugin.json", r#"{"id":"named","name":"Named","version":"1","entry":"init.js"}"#);
    write(&dir, "init.ts", "export default {};");
    assert_eq!(read_dir(&dir, Tier::User).unwrap_err(), LoadError::NoEntry("init.js".into()));
}

#[cfg(unix)]
#[test]
fn symlinks_are_not_followed() {
    let root = scratch();
    let outside = root.join("outside.js");
    fs::write(&outside, "module.exports = 'secret';").unwrap();
    let dir = plugin(&root, "linky", "linky");
    std::os::unix::fs::symlink(&outside, dir.join("leak.js")).unwrap();
    let p = read_dir(&dir, Tier::User).unwrap();
    assert!(!p.files.contains_key("leak.js"));
}

// --- discovery ---

#[test]
fn discovery_reads_each_subfolder_and_reports_failures() {
    let root = scratch();
    plugin(&root, "a", "alpha");
    plugin(&root, "b", "beta");
    fs::create_dir_all(root.join("broken")).unwrap();
    write(&root, "stray.txt", "not a folder");
    let found = discover(&[(Tier::User, root.clone())]);
    let ids: Vec<&str> = found.plugins.iter().map(|p| p.manifest.id.as_str()).collect();
    assert_eq!(ids, ["alpha", "beta"], "sorted by id");
    assert_eq!(found.errors.len(), 1);
    assert_eq!(found.errors[0].0, root.join("broken"));
}

#[test]
fn a_missing_root_is_no_error() {
    let found = discover(&[(Tier::User, scratch().join("nope"))]);
    assert!(found.plugins.is_empty() && found.errors.is_empty());
}

#[test]
fn the_higher_tier_wins_a_shared_id() {
    let user = scratch();
    let dev = scratch();
    plugin(&user, "hello", "hello");
    plugin(&dev, "hello-dev", "hello");
    let found = discover(&[(Tier::User, user), (Tier::Dev, dev)]);
    assert_eq!(found.plugins.len(), 1);
    assert_eq!(found.plugins[0].tier, Tier::Dev);
    assert!(Tier::Dev > Tier::User && Tier::User > Tier::Bundled);
}

#[test]
fn a_duplicate_id_in_one_tier_loads_neither_folder() {
    // Otherwise a folder named to sort first could take another plugin's saved data.
    let root = scratch();
    plugin(&root, "a", "same");
    plugin(&root, "b", "same");
    plugin(&root, "c", "other");
    let found = discover(&[(Tier::User, root.clone())]);
    let ids: Vec<&str> = found.plugins.iter().map(|p| p.manifest.id.as_str()).collect();
    assert_eq!(ids, ["other"]);
    let mut dirs: Vec<_> = found.errors.iter().map(|(d, _)| d.clone()).collect();
    dirs.sort();
    assert_eq!(dirs, [root.join("a"), root.join("b")], "both are reported");
}

#[test]
fn a_lower_tier_duplicate_does_not_unseat_a_higher_one() {
    let (user, dev) = (scratch(), scratch());
    plugin(&dev, "d", "same");
    plugin(&user, "a", "same");
    plugin(&user, "b", "same");
    let found = discover(&[(Tier::User, user), (Tier::Dev, dev)]);
    assert_eq!(found.plugins.len(), 1);
    assert_eq!(found.plugins[0].tier, Tier::Dev);
}

#[test]
fn bundled_plugins_come_from_memory() {
    let p = orcflow_plugin::Plugin::from_files(
        Tier::Bundled,
        [("plugin.json", r#"{"id":"b","name":"B","version":"1"}"#), ("init.js", "module.exports = {};")],
    )
    .unwrap();
    assert_eq!(p.manifest.id, "b");
    assert!(p.dir.is_none());
}

#[test]
fn a_folder_plugin_replaces_a_bundled_one_with_its_id() {
    let bundled = |id: &str| {
        let manifest = format!(r#"{{"id":"{id}","name":"B","version":"1"}}"#);
        orcflow_plugin::Plugin::from_files(Tier::Bundled, [("plugin.json", manifest.as_str()), ("init.js", "module.exports = {};")]).unwrap()
    };
    let user = scratch();
    plugin(&user, "hello", "hello");
    let found = orcflow_plugin::discover_with(vec![bundled("hello"), bundled("zeta")], &[(Tier::User, user)]);
    let got: Vec<(&str, Tier)> = found.plugins.iter().map(|p| (p.manifest.id.as_str(), p.tier)).collect();
    assert_eq!(got, [("hello", Tier::User), ("zeta", Tier::Bundled)]);
}

// --- life ---

#[test]
fn a_plugin_boots_and_runs() {
    let mut life = Life::default();
    assert_eq!(life, Life::Stopped);
    assert_eq!(life.step(Event::Start), vec![Effect::Boot]);
    assert_eq!(life, Life::Starting { attempt: 0 });
    assert!(life.step(Event::Booted).is_empty());
    assert_eq!(life, Life::Running);
}

#[test]
fn a_failed_start_retries_once_then_errors() {
    let mut life = Life::default();
    life.step(Event::Start);
    assert_eq!(life.step(Event::Failed), vec![Effect::RetryLater]);
    assert_eq!(life, Life::Starting { attempt: 1 });
    assert_eq!(life.step(Event::Retry), vec![Effect::Boot]);
    assert!(life.step(Event::Failed).is_empty());
    assert_eq!(life, Life::Errored);
    assert_eq!(life.step(Event::Reload), vec![Effect::Boot], "reload tries again");
    assert_eq!(life, Life::Starting { attempt: 0 });
}

#[test]
fn a_running_plugin_that_overran_its_budget_stops_without_a_retry() {
    let mut life = Life::Running;
    assert_eq!(life.step(Event::Overran), vec![Effect::Shutdown]);
    assert_eq!(life, Life::Errored);
    let mut starting = Life::Starting { attempt: 0 };
    assert!(starting.step(Event::Overran).is_empty(), "only a running plugin can overrun");
    assert_eq!(life.step(Event::Reload), vec![Effect::Boot], "reload tries again");
}

#[test]
fn reload_restarts_a_running_plugin() {
    let mut life = Life::Running;
    assert_eq!(life.step(Event::Reload), vec![Effect::Shutdown, Effect::Boot]);
    assert_eq!(life, Life::Starting { attempt: 0 });
}

#[test]
fn disabling_shuts_down_and_enabling_boots() {
    let mut life = Life::Running;
    assert_eq!(life.step(Event::Disable), vec![Effect::Shutdown]);
    assert_eq!(life, Life::Disabled);
    assert!(life.step(Event::Start).is_empty(), "a disabled plugin stays off");
    assert!(life.step(Event::Reload).is_empty());
    assert_eq!(life.step(Event::Enable), vec![Effect::Boot]);
    let mut errored = Life::Errored;
    assert!(errored.step(Event::Disable).is_empty(), "nothing running to shut down");
    assert_eq!(errored, Life::Disabled);
}

#[test]
fn stale_events_are_ignored() {
    let mut life = Life::Running;
    assert!(life.step(Event::Retry).is_empty());
    assert!(life.step(Event::Booted).is_empty());
    assert_eq!(life, Life::Running);
    let mut stopped = Life::Stopped;
    assert!(stopped.step(Event::Failed).is_empty());
    assert_eq!(stopped, Life::Stopped);
}
