//! An app's own catalog follows the Language setting (`AppDef::set_locale`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Mutex;

use rune::{Cx, El, text};
use sleipnir_ui::palette::Pal;

use crate::def::View;
use crate::testing::*;
use crate::{App, AppDef};

/// The language the hook was last handed. Only [`LOCALED`] calls the hook, so no other test
/// writes it.
static LOCALE: Mutex<String> = Mutex::new(String::new());

fn set_locale(id: &str) -> bool {
    let mut current = LOCALE.lock().unwrap();
    let changed = *current != id;
    id.clone_into(&mut current);
    changed
}

/// Text from the app's catalog, inside a memo whose version never changes: only invalidating
/// the memos redraws it.
fn greeting(_: &App, p: &Pal, _: &mut Cx<App>, _: &mut Vec<El>) -> El {
    rune::memo("greeting", 0, || text(format!("speaking {}", LOCALE.lock().unwrap())).key("greeting").color(p.text))
}

static LOCALED: AppDef =
    AppDef { views: &[View { id: "greeting", title: || "Greeting", render: greeting, group: None }], set_locale: Some(set_locale), ..BASE };

#[test]
fn the_language_setting_reaches_the_apps_catalog_and_redraws_its_text() {
    let mut rt = runtime_for(App::new(&LOCALED), true);
    let first = LOCALE.lock().unwrap().clone();
    assert!(!first.is_empty(), "the first frame hands it the language in use");
    assert!(has_text(&rt, &format!("speaking {first}")), "{:?}", texts(&rt));
    rt.frame(0.0);
    rt.update(|s, _| s.change_settings(|p| p.language = Some("qq".into())));
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(*LOCALE.lock().unwrap(), "qq", "the chosen language, even one the shell lacks");
    assert!(has_text(&rt, "speaking qq"), "the memo was invalidated: {:?}", texts(&rt));
}
