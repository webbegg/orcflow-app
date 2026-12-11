#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;
use sleipnir_settings::{Corner, DEBOUNCE_SECS, KeyHints, ReduceMotion, Scheme, Settings, Store};

fn temp_path() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("sleipnir-settings-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::remove_dir_all(&dir);
    dir.join("settings.json")
}

fn read(path: &PathBuf) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn data_dir_default_path_joins_app_dir_name() {
    let base = PathBuf::from("config");
    let folder = sleipnir_settings::app_dir_name("sleipnir", cfg!(debug_assertions));
    assert_eq!(sleipnir_settings::path_in(Some(base.clone()), "sleipnir"), Some(base.join(&folder).join("settings.json")));
    assert_eq!(sleipnir_settings::path_in(None, "sleipnir"), None, "no config folder: settings stay in memory");
    assert_eq!(
        sleipnir_settings::default_path("sleipnir"),
        sleipnir_settings::app_dir("sleipnir").map(|d| d.join("settings.json")),
        "the settings file is in the app's data dir"
    );
    assert_eq!(sleipnir_settings::app_dir("sleipnir"), sleipnir_settings::config_dir().map(|c| c.join(folder)));
}

#[test]
fn data_dir_folder_name_is_the_id_plus_dev_in_debug_builds() {
    assert_eq!(sleipnir_settings::app_dir_name("sleipnir", false), "sleipnir");
    assert_eq!(sleipnir_settings::app_dir_name("sleipnir", true), "sleipnir-dev");
}

#[test]
fn data_dir_override_replaces_the_platform_folder() {
    use std::ffi::OsString;
    let env = |over: Option<&'static str>| {
        move |k: &str| match k {
            "SLEIPNIR_DATA_DIR" => over.map(OsString::from),
            "HOME" => Some(OsString::from("/home/me")),
            "APPDATA" => Some(OsString::from("C:/Users/me/AppData/Roaming")),
            _ => None,
        }
    };
    assert_eq!(sleipnir_settings::config_dir_with(env(Some("/tmp/data"))), Some(PathBuf::from("/tmp/data")));
    let platform = sleipnir_settings::config_dir_with(env(None));
    assert!(platform.is_some());
    assert_eq!(sleipnir_settings::config_dir_with(env(Some(""))), platform, "an empty override is ignored");
}

#[test]
fn defaults_survive_a_json_round_trip() {
    let s = Settings::default();
    assert_eq!(Settings::from_json(&s.to_json()), s);
    assert_eq!(s.scheme, Scheme::System);
    assert_eq!(s.zoom, 1.0);
    assert_eq!(s.reduce_motion, ReduceMotion::Off, "animations play even when the OS asks to reduce motion");
    assert_eq!(ReduceMotion::parse(None), ReduceMotion::Off, "a file without the key keeps animations");
    assert!(s.sidebar_on_launch);
    assert!(!s.system_titlebar, "the app draws its own titlebar unless asked not to");
    assert_eq!(s.leader_key, "ctrl+a", "as in tmux");
    assert_eq!(s.key_hints, KeyHints::BottomRight);
    assert_eq!(s.toast_spot, Corner::BottomRight);
    assert_eq!(s.toast_secs, 4, "as before the setting");
}

#[test]
fn toast_settings_keep_what_they_can() {
    let s = Settings::from_json(&json!({ "toastSpot": "top-left", "toastSecs": 0 }));
    assert_eq!((s.toast_spot, s.toast_secs), (Corner::TopLeft, 0), "0 keeps a toast until it's closed");
    let s = Settings::from_json(&json!({ "toastSpot": "middle", "toastSecs": 9000 }));
    assert_eq!((s.toast_spot, s.toast_secs), (Corner::BottomRight, 60), "an unknown spot defaults; a long time caps");
    let s = Settings::from_json(&json!({ "toastSecs": -3 }));
    assert_eq!(s.toast_secs, 4);
}

#[test]
fn the_default_animates_even_when_the_os_reduces_motion() {
    assert!(!Settings::default().reduce_motion.resolve(true));
    assert!(ReduceMotion::System.resolve(true), "System still follows the OS");
    for junk in [json!("bogus"), json!(3)] {
        let s = Settings::from_json(&json!({ "reduceMotion": junk }));
        assert_eq!(s.reduce_motion, ReduceMotion::Off, "an unknown value falls back to the default");
    }
}

#[test]
fn every_field_survives_a_json_round_trip() {
    let mut s = Settings {
        scheme: Scheme::Light,
        theme: Some("dracula".into()),
        ui_font: "IBM Plex Sans".into(),
        code_font: "JetBrains Mono".into(),
        zoom: 1.25,
        reduce_motion: ReduceMotion::On,
        language: Some("en".into()),
        sidebar_on_launch: false,
        system_titlebar: true,
        recent_commands: vec!["zoom.in".into(), "sidebar.toggle".into()],
        leader_key: "ctrl+space".into(),
        key_hints: KeyHints::TopLeft,
        toast_spot: Corner::TopRight,
        toast_secs: 8,
        ..Settings::default()
    };
    s.keybinds.insert("sidebar.toggle".into(), "mod+shift+b".into());
    s.keybinds.insert("zoom.reset".into(), "none".into());
    assert_eq!(Settings::from_json(&s.to_json()), s);
}

#[test]
fn bad_or_missing_values_fall_back_field_by_field() {
    let s = Settings::from_json(&json!({
        "scheme": "purple",
        "theme": 7,
        "uiFont": "Inter Display",
        "zoom": "big",
        "reduceMotion": "on",
        "keybinds": { "zoom.in": "mod+i", "bad": 3 },
    }));
    assert_eq!(s.scheme, Scheme::System);
    assert_eq!(s.theme, None);
    assert_eq!(s.ui_font, "Inter Display");
    assert_eq!(s.zoom, 1.0);
    assert_eq!(s.reduce_motion, ReduceMotion::On);
    assert_eq!(s.keybinds.len(), 1);
    assert_eq!(Settings::from_json(&json!(null)), Settings::default());
}

#[test]
fn zoom_is_clamped_on_load() {
    assert_eq!(Settings::from_json(&json!({ "zoom": 9.0 })).zoom, 2.0);
    assert_eq!(Settings::from_json(&json!({ "zoom": 0.1 })).zoom, 0.5);
}

#[test]
fn a_missing_file_loads_defaults_and_writes_nothing_until_a_change() {
    let path = temp_path();
    let (mut store, s) = Store::open(&path);
    assert_eq!(s, Settings::default());
    assert!(!store.poll(&s, 10.0).unwrap());
    assert!(!path.exists());
}

#[test]
fn a_change_is_written_once_the_debounce_elapses() {
    let path = temp_path();
    let (mut store, mut s) = Store::open(&path);
    s.scheme = Scheme::Dark;
    store.touch(1.0);
    assert_eq!(store.due(), Some(1.0 + DEBOUNCE_SECS));
    assert!(!store.poll(&s, 1.0 + DEBOUNCE_SECS / 2.0).unwrap());
    assert!(!path.exists());
    // A second change inside the window keeps the first deadline: saves can't starve.
    store.touch(1.1);
    assert_eq!(store.due(), Some(1.0 + DEBOUNCE_SECS));
    assert!(store.poll(&s, 1.0 + DEBOUNCE_SECS).unwrap());
    assert_eq!(read(&path)["scheme"], "dark");
    assert_eq!(store.due(), None);
    let (_, again) = Store::open(&path);
    assert_eq!(again, s);
}

#[test]
fn an_unchanged_value_is_not_rewritten() {
    let path = temp_path();
    let (mut store, mut s) = Store::open(&path);
    s.zoom = 1.5;
    store.touch(0.0);
    assert!(store.flush(&s).unwrap());
    store.touch(1.0);
    assert!(!store.flush(&s).unwrap(), "same JSON as on disk");
}

#[test]
fn keys_this_version_does_not_know_are_kept() {
    let path = temp_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, r#"{ "scheme": "light", "futureFlag": { "a": 1 } }"#).unwrap();
    let (mut store, mut s) = Store::open(&path);
    assert_eq!(s.scheme, Scheme::Light);
    s.zoom = 0.9;
    store.touch(0.0);
    store.flush(&s).unwrap();
    let on_disk = read(&path);
    assert_eq!(on_disk["futureFlag"], json!({ "a": 1 }));
    assert_eq!(on_disk["zoom"], json!(0.9));
}

/// The files in `path`'s folder, sorted.
fn files_beside(path: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(path.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

/// The backup of an unreadable `settings.json` beside `path`, if there is one.
fn backup_of(path: &std::path::Path) -> Option<PathBuf> {
    let names = files_beside(path);
    let backups: Vec<&String> = names.iter().filter(|n| n.starts_with("settings.json.unreadable-")).collect();
    assert!(backups.len() <= 1, "one backup at most: {names:?}");
    let name = backups.first()?;
    let hash = name.trim_start_matches("settings.json.unreadable-");
    assert!(hash.len() == 16 && hash.chars().all(|c| c.is_ascii_hexdigit()), "named by a 16-digit hash: {name}");
    Some(path.with_file_name(name))
}

/// A store opened on a file holding `bytes`: its load issue is recorded, nothing is written at
/// open, and the first save keeps the original bytes beside the new file.
fn assert_unreadable_kept(bytes: &[u8]) {
    let path = temp_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, bytes).unwrap();
    let (mut store, mut s) = Store::open(&path);
    assert!(store.load_issue().is_some(), "an issue for {:?}", String::from_utf8_lossy(bytes));
    assert_eq!(files_beside(&path), ["settings.json"], "opening writes nothing");

    s.zoom = 1.5;
    store.touch(0.0);
    assert!(store.flush(&s).unwrap());
    let backup = backup_of(&path).expect("a backup");
    assert_eq!(fs::read(&backup).unwrap(), bytes, "the original bytes");
    assert_eq!(read(&path)["zoom"], json!(1.5));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&backup).unwrap().permissions().mode() & 0o777, 0o600);
    }

    s.zoom = 1.2;
    store.touch(1.0);
    assert!(store.flush(&s).unwrap(), "later saves go ahead");
    assert_eq!(fs::read(&backup).unwrap(), bytes, "the backup isn't touched again");
}

#[test]
fn load_issue_invalid_json_is_kept_before_the_first_save() {
    assert_unreadable_kept(b"{ not json");
}

#[test]
fn load_issue_non_utf8_bytes_are_kept_before_the_first_save() {
    assert_unreadable_kept(&[b'{', 0xff, 0xfe, b'}']);
}

#[test]
fn load_issue_a_json_array_is_kept_before_the_first_save() {
    assert_unreadable_kept(b"[1, 2]");
}

#[test]
fn load_issue_a_value_that_doesnt_survive_reading_is_kept() {
    assert_unreadable_kept(br#"{ "zoom": "big" }"#);
    assert_unreadable_kept(br#"{ "zoom": 3 }"#);
}

#[test]
fn load_issue_a_value_the_app_adjusts_is_kept_before_the_first_save() {
    let path = temp_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let original = br#"{ "leaderKey": "f2", "zoom": 1.5 }"#;
    fs::write(&path, original).unwrap();
    let (mut store, mut s) = Store::open(&path);
    assert_eq!(store.load_issue(), None, "the file itself reads clean");

    s.leader_key = Settings::default().leader_key;
    store.adjusted("leaderKey");
    assert!(store.load_issue().is_some_and(|why| why.contains("leaderKey")), "{:?}", store.load_issue());
    assert_eq!(files_beside(&path), ["settings.json"], "adjusting writes nothing");

    s.zoom = 1.2;
    store.touch(0.0);
    assert!(store.flush(&s).unwrap());
    assert_eq!(fs::read(backup_of(&path).expect("a backup")).unwrap(), original, "the original bytes");
    assert_eq!(read(&path)["leaderKey"], json!("ctrl+a"));
}

#[test]
fn load_issue_an_adjustment_joins_an_earlier_issue() {
    let path = temp_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, br#"{ "zoom": "big", "leaderKey": "f2" }"#).unwrap();
    let (mut store, _) = Store::open(&path);
    store.adjusted("leaderKey");
    let why = store.load_issue().unwrap();
    assert!(why.contains("zoom") && why.contains("leaderKey"), "{why}");
}

#[test]
fn load_issue_the_same_adjustment_twice_is_noted_once() {
    let mut store = Store::memory();
    store.adjusted("leaderKey");
    store.adjusted("leaderKey");
    assert_eq!(store.load_issue().unwrap().matches("leaderKey").count(), 1, "{:?}", store.load_issue());
}

#[test]
fn load_issue_an_adjustment_after_a_save_keeps_no_stale_copy() {
    let path = temp_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, br#"{ "zoom": 1.5 }"#).unwrap();
    let (mut store, mut s) = Store::open(&path);
    s.zoom = 1.2;
    store.touch(0.0);
    assert!(store.flush(&s).unwrap());
    store.adjusted("leaderKey");
    s.zoom = 1.3;
    store.touch(1.0);
    assert!(store.flush(&s).unwrap());
    assert_eq!(files_beside(&path), ["settings.json"], "the file was ours by then: nothing to keep");
}

#[test]
fn load_issue_an_adjustment_without_a_file_is_noted_and_nothing_is_kept() {
    let mut store = Store::memory();
    store.adjusted("leaderKey");
    assert!(store.load_issue().is_some());
    let path = temp_path();
    let (mut store, s) = Store::open(&path);
    store.adjusted("leaderKey");
    store.touch(0.0);
    assert!(store.flush(&s).unwrap(), "a missing file is just written");
    assert_eq!(files_beside(&path), ["settings.json"]);
}

#[test]
fn load_issue_none_for_a_clean_or_missing_file() {
    for text in [r#"{ "zoom": 1 }"#, "{}", r#"{ "scheme": "light", "futureFlag": [1] }"#] {
        let path = temp_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        assert_eq!(Store::open(&path).0.load_issue(), None, "{text}");
    }
    let written = temp_path();
    let (mut store, mut s) = Store::open(&written);
    assert_eq!(store.load_issue(), None, "a missing file");
    s.zoom = 0.9;
    s.plugins_disabled = ["b".to_owned(), "a".to_owned()].into();
    store.touch(0.0);
    store.flush(&s).unwrap();
    assert_eq!(Store::open(&written).0.load_issue(), None, "what the store writes reads back clean");
    assert_eq!(backup_of(&written), None);
}

#[test]
fn load_issue_a_backup_that_cant_be_written_refuses_saves() {
    let path = temp_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "{ not json").unwrap();
    let (mut store, mut s) = Store::open(&path);
    // Take every name the backup could have: the hash names it, so make it first.
    let (mut probe, _) = Store::open(&path);
    probe.touch(0.0);
    probe.flush(&Settings::default()).unwrap();
    let backup = backup_of(&path).unwrap();
    fs::write(&path, "{ not json").unwrap();
    fs::remove_file(&backup).unwrap();
    fs::create_dir(&backup).unwrap();

    s.zoom = 1.5;
    store.touch(0.0);
    assert!(store.flush(&s).is_err(), "refused");
    assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json", "untouched");
    store.touch(1.0);
    assert!(store.flush(&s).is_err(), "refused until restart");
    assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
}

#[test]
fn load_issue_a_backup_from_an_earlier_launch_is_reused() {
    let path = temp_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "{ not json").unwrap();
    let (mut first, s) = Store::open(&path);
    first.touch(0.0);
    first.flush(&s).unwrap();
    let backup = backup_of(&path).unwrap();

    // The same unreadable bytes again (say, restored by a sync tool) on the next launch.
    fs::write(&path, "{ not json").unwrap();
    let (mut second, mut s) = Store::open(&path);
    assert!(second.load_issue().is_some());
    s.zoom = 1.5;
    second.touch(0.0);
    assert!(second.flush(&s).unwrap(), "the existing backup counts");
    assert_eq!(backup_of(&path), Some(backup.clone()), "one backup");
    assert_eq!(fs::read_to_string(&backup).unwrap(), "{ not json");
    assert_eq!(read(&path)["zoom"], json!(1.5));
}

#[cfg(unix)]
#[test]
fn load_issue_a_symlinked_backup_to_a_file_counts() {
    let path = temp_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "{ not json").unwrap();
    let (mut probe, _) = Store::open(&path);
    probe.touch(0.0);
    probe.flush(&Settings::default()).unwrap();
    let backup = backup_of(&path).unwrap();
    let kept = path.with_file_name("kept");
    fs::rename(&backup, &kept).unwrap();
    std::os::unix::fs::symlink(&kept, &backup).unwrap();
    fs::write(&path, "{ not json").unwrap();

    let (mut store, s) = Store::open(&path);
    store.touch(0.0);
    assert!(store.flush(&s).unwrap());
}

#[test]
fn load_issue_a_file_that_cant_be_read_refuses_saves() {
    let path = temp_path();
    fs::create_dir_all(&path).unwrap(); // a folder where the file should be
    let (mut store, mut s) = Store::open(&path);
    assert!(store.load_issue().is_some());
    store.adjusted("leaderKey");
    s.zoom = 1.5;
    store.touch(0.0);
    assert!(store.flush(&s).is_err(), "an adjustment doesn't lift the refusal");
    assert!(path.is_dir(), "untouched");
}

#[test]
fn font_families_put_a_custom_face_ahead_of_the_default() {
    use sleipnir_settings::{DEFAULT_MONO, DEFAULT_SANS, families};
    assert_eq!(families(&Settings::default()), (DEFAULT_SANS.to_owned(), DEFAULT_MONO.to_owned()));
    let s = Settings { ui_font: "IBM Plex Sans".into(), code_font: " Fira, \"Code\" ".into(), ..Settings::default() };
    let (sans, mono) = families(&s);
    assert_eq!(sans, format!("\"IBM Plex Sans\", {DEFAULT_SANS}"));
    assert_eq!(mono, format!("\"Fira Code\", {DEFAULT_MONO}"), "commas and quotes can't break the list");
}

#[test]
fn disabled_plugins_round_trip_and_skip_junk() {
    let s = Settings { plugins_disabled: ["b".to_owned(), "a".to_owned()].into(), ..Settings::default() };
    let json = s.to_json();
    assert_eq!(json["pluginsDisabled"], serde_json::json!(["a", "b"]), "sorted");
    assert_eq!(Settings::from_json(&json), s);
    let messy = serde_json::json!({ "pluginsDisabled": ["x", 3, null, "x"] });
    assert_eq!(Settings::from_json(&messy).plugins_disabled, ["x".to_owned()].into());
    let wrong = serde_json::json!({ "pluginsDisabled": "x" });
    assert!(Settings::from_json(&wrong).plugins_disabled.is_empty());
}

#[test]
fn trusted_plugins_round_trip_and_skip_junk() {
    let s = Settings { plugins_trusted: [("mine".to_owned(), "ab12".to_owned())].into(), ..Settings::default() };
    let json = s.to_json();
    assert_eq!(json["pluginsTrusted"], serde_json::json!({ "mine": "ab12" }));
    assert_eq!(Settings::from_json(&json), s);
    let messy = serde_json::json!({ "pluginsTrusted": { "a": "d1", "b": 3, "c": null } });
    assert_eq!(Settings::from_json(&messy).plugins_trusted, [("a".to_owned(), "d1".to_owned())].into());
    assert!(Settings::from_json(&serde_json::json!({ "pluginsTrusted": [] })).plugins_trusted.is_empty());
}

#[test]
fn a_memory_store_never_touches_disk() {
    let mut store = Store::memory();
    store.touch(0.0);
    assert!(!store.flush(&Settings::default()).unwrap());
    assert_eq!(store.due(), None);
}
