//! A tray menu item's `titleKey`: its text from the app's own catalog, in the current language.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::Cell;

use rune::TrayItem;

use crate::config::{MenuItem, Title};
use crate::testing::*;
use crate::tray::display;
use crate::{App, AppDef, Config};

thread_local! {
    /// The test app's language, per test thread: English, or Spanish once `set_locale("es")`.
    static SPANISH: Cell<bool> = const { Cell::new(false) };
}

/// The test app's catalog, as an app's `tray_text` looks a key up in its own.
fn lookup(key: &str) -> Option<String> {
    let text = match (key, SPANISH.get()) {
        ("tray.open", false) => "Open Quokka",
        ("tray.open", true) => "Abrir Quokka",
        ("tray.quit", false) => "Quit Quokka",
        ("tray.quit", true) => "Salir de Quokka",
        _ => return None,
    };
    Some(text.into())
}

fn set_locale(id: &str) -> bool {
    let es = id.starts_with("es");
    SPANISH.replace(es) != es
}

const fn keyed(json: &'static str) -> AppDef {
    AppDef {
        config: Config::new(json),
        tray_icon: Some(include_bytes!("test-tray.png")),
        tray_text: Some(lookup),
        set_locale: Some(set_locale),
        ..BASE
    }
}

static KEYED: AppDef = keyed(
    r#"{"format": 1, "id": "quokka", "name": "Quokka", "windows": [{"label": "main", "layout": "shell", "title": "Q", "width": 1280, "height": 800}],
        "tray": {"menu": [{"titleKey": "tray.open", "open": "main"}, {"title": "Hide", "command": "sidebar.toggle"}, {"titleKey": "tray.quit", "quit": true}]}}"#,
);

#[test]
fn tray_title_key_is_read_from_the_config() {
    let menu = &KEYED.config.get().tray.as_ref().unwrap().menu;
    assert_eq!(menu[0], MenuItem::Open { title: Title::Key("tray.open".into()), window: "main".into() });
    assert_eq!(menu[1], MenuItem::Command { title: Title::Text("Hide".into()), id: "sidebar.toggle".into() });
    assert_eq!(menu[2], MenuItem::Quit { title: Title::Key("tray.quit".into()) });
}

#[test]
fn tray_title_key_shows_the_apps_text_and_follows_its_language() {
    let s = App::new(&KEYED);
    let titles = |s: &App| {
        display(s)
            .menu
            .into_iter()
            .map(|i| match i {
                TrayItem::Action { label, .. } => label,
                other => format!("{other:?}"),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(titles(&s), ["Open Quokka", "Hide", "Quit Quokka"]);
    assert!((KEYED.set_locale.unwrap())("es-ES"), "the Language setting hands the app its language");
    assert_eq!(titles(&s), ["Abrir Quokka", "Hide", "Salir de Quokka"], "the next sync shows it; a plain title stays");
}

#[test]
fn tray_title_key_and_title_are_one_or_the_other() {
    for item in
        [r#"{"title": "Open", "titleKey": "tray.open", "open": "main"}"#, r#"{"titleKey": "tray.open", "separator": true}"#, r#"{"open": "main"}"#]
    {
        let err = serde_json::from_str::<MenuItem>(item).expect_err(item).to_string();
        assert!(err.contains("exactly one of"), "{item}: {err}");
    }
}

#[test]
#[should_panic(expected = "sleipnir.json: tray menu item titleKey \"tray.open\" needs AppDef.tray_text to look it up")]
fn tray_title_key_needs_the_apps_lookup() {
    static NO_LOOKUP: AppDef = AppDef { tray_text: None, ..KEYED };
    NO_LOOKUP.check();
}

#[test]
#[should_panic(expected = "sleipnir.json: tray menu item titleKey \"tray.opne\" is no key AppDef.tray_text knows")]
fn tray_title_key_the_lookup_doesnt_know_is_refused() {
    static TYPO: AppDef = keyed(
        r#"{"format": 1, "id": "quokka", "name": "Quokka", "windows": [{"label": "main", "layout": "shell", "title": "Q", "width": 1280, "height": 800}],
            "tray": {"menu": [{"titleKey": "tray.opne", "open": "main"}, {"title": "Quit", "quit": true}]}}"#,
    );
    TYPO.check();
}
