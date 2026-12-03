#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use orcflow_settings::{Corner, DEBOUNCE_SECS, KeyHints, ReduceMotion, Scheme, Settings, Store};
use serde_json::json;

fn temp_path() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "orcflow-settings-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    dir.join("settings.json")
}

fn read(path: &PathBuf) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn an_apps_settings_live_in_a_folder_named_by_its_id() {
    let base = PathBuf::from("config");
    assert_eq!(orcflow_settings::path_in(Some(base), "orcflow"), Some(PathBuf::from("config/orcflow/settings.json")));
    assert_eq!(orcflow_settings::path_in(None, "orcflow"), None, "no config folder: settings stay in memory");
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

#[test]
fn a_corrupt_file_is_set_aside_and_defaults_load() {
    let path = temp_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "{ not json").unwrap();
    let (_, s) = Store::open(&path);
    assert_eq!(s, Settings::default());
    let backup = path.with_extension("json.corrupt");
    assert_eq!(fs::read_to_string(backup).unwrap(), "{ not json");
}

#[test]
fn font_families_put_a_custom_face_ahead_of_the_default() {
    use orcflow_settings::{DEFAULT_MONO, DEFAULT_SANS, families};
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
