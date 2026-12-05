//! "Launch at login" in General: an app with a tray only, each status the system can give, and
//! what turning it on registers. Every test reaches login items through an injected backend
//! (`App.login`), never the system's.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;

use rune::{LoginItemError, LoginItemOptions, LoginItemStatus};

use crate::login::{Login, LoginItems};
use crate::testing::*;
use crate::{App, AppDef, Config};

static TRAYED: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka", "name": "Quokka", "windows": [{"label": "main", "layout": "shell", "title": "Q", "width": 1280, "height": 800}],
            "tray": {"menu": [{"title": "Open", "open": "main"}, {"title": "Quit", "quit": true}]}}"#,
    ),
    tray_icon: Some(include_bytes!("test-tray.png")),
    ..BASE
};

const ROW: &str = "setting-launch-at-login";
const SWITCH: &str = "setting-launch-at-login-switch";

/// One ask of the test backend: on, the login id, the launch arguments.
type Set = (bool, Option<String>, Vec<String>);

thread_local! {
    /// What the test backend was asked to set.
    static SET: RefCell<Vec<Set>> = const { RefCell::new(Vec::new()) };
}

fn record(on: bool, o: &LoginItemOptions) -> Result<LoginItemStatus, LoginItemError> {
    SET.with(|c| c.borrow_mut().push((on, o.app_id_override().map(str::to_owned), o.launch_args().to_vec())));
    Ok(if on { LoginItemStatus::Enabled } else { LoginItemStatus::Disabled })
}

fn denied(_: bool, _: &LoginItemOptions) -> Result<LoginItemStatus, LoginItemError> {
    Err(LoginItemError::Denied("not allowed here".into()))
}

/// The backend reporting `status`, and recording what it is asked to set.
fn reporting(status: fn(&LoginItemOptions) -> LoginItemStatus) -> Login {
    Login::with(LoginItems { status, set: record })
}

/// `def`'s app with `login`, its settings open at General.
fn settings_with(def: &'static AppDef, login: Option<Login>) -> rune::Runtime<App> {
    let mut app = App::new(def);
    if let Some(login) = login {
        app.login = login.into();
    }
    let mut rt = runtime_for(app, true);
    rt.update(|s, _| crate::settings::open(s));
    rt.frame(0.0);
    rt
}

/// The states assistive technology reads for the switch, as JSON text; none without one.
fn switch_states(rt: &rune::Runtime<App>) -> Option<String> {
    fn find(v: &serde_json::Value) -> Option<String> {
        if v.get("key").and_then(|k| k.as_str()) == Some(SWITCH) {
            return Some(v.get("states").map(ToString::to_string).unwrap_or_default());
        }
        v.get("children")?.as_array()?.iter().find_map(find)
    }
    find(&rt.accessibility_json())
}

/// Whether the switch reads as on; none without one.
fn switch_on(rt: &rune::Runtime<App>) -> Option<bool> {
    switch_states(rt).map(|s| s.contains("\"checked\""))
}

fn switch_disabled(rt: &rune::Runtime<App>) -> bool {
    switch_states(rt).is_some_and(|s| s.contains("disabled"))
}

#[test]
fn login_item_row_only_in_an_app_with_a_tray() {
    let rt = settings_with(&TEST_DEF, None);
    assert!(!shown(&rt, ROW), "no tray: nothing to start at login");
    let rt = settings_with(&TRAYED, None);
    assert!(shown(&rt, ROW));
    assert_eq!(switch_on(&rt), Some(false), "a test runtime reads a fixed Disabled at once");
    assert!(!has_text(&rt, "Checking"), "never Checking… in a test or golden");
}

#[test]
fn login_item_row_shows_each_status() {
    let rt = settings_with(&TRAYED, Some(reporting(|_| LoginItemStatus::Enabled)));
    assert_eq!(switch_on(&rt), Some(true));
    let rt = settings_with(&TRAYED, Some(reporting(|_| LoginItemStatus::Disabled)));
    assert_eq!(switch_on(&rt), Some(false));
    let rt = settings_with(&TRAYED, Some(reporting(|_| LoginItemStatus::NotFound)));
    assert!(switch_disabled(&rt), "it can't be turned on");
    assert!(has_text(&rt, "Needs the installed app"));
    let rt = settings_with(&TRAYED, Some(reporting(|_| LoginItemStatus::RequiresApproval)));
    if cfg!(any(target_os = "macos", target_os = "windows")) {
        assert!(shown(&rt, "setting-launch-at-login-approve"), "a button to the system's settings");
    } else {
        assert!(has_text(&rt, "Needs your approval"));
    }
    let rt = settings_with(&TRAYED, Some(reporting(|_| LoginItemStatus::Unsupported)));
    assert!(!shown(&rt, ROW), "the system has none");
}

#[test]
fn login_item_row_says_checking_until_the_status_arrives() {
    let mut rt = settings_with(&TRAYED, None);
    rt.update(|s, _| s.login.status = None);
    rt.frame(0.0);
    assert!(has_text(&rt, "Checking…"));
    assert_eq!(switch_on(&rt), None);
    rt.update(|s, tx| crate::login::arrived(s, LoginItemStatus::Enabled, tx));
    rt.frame(0.0);
    assert_eq!(switch_on(&rt), Some(true));
}

#[test]
fn login_item_row_turning_it_on_registers_the_apps_login_id_with_hidden() {
    let mut rt = settings_with(&TRAYED, Some(reporting(|_| LoginItemStatus::Disabled)));
    SET.with(|c| c.borrow_mut().clear());
    click(&mut rt, SWITCH);
    let id = if cfg!(debug_assertions) { "quokka-dev" } else { "quokka" };
    assert_eq!(SET.with(|c| c.borrow().clone()), [(true, Some(id.to_owned()), vec!["--hidden".to_owned()])]);
    assert_eq!(switch_on(&rt), Some(true));
    click(&mut rt, SWITCH);
    assert_eq!(SET.with(|c| c.borrow().last().map(|s| s.0)), Some(false), "and off again");
    assert_eq!(switch_on(&rt), Some(false));
}

#[test]
fn login_item_row_shows_why_it_couldnt_change() {
    let mut rt = settings_with(&TRAYED, Some(Login::with(LoginItems { status: |_| LoginItemStatus::Disabled, set: denied })));
    click(&mut rt, SWITCH);
    assert!(has_text(&rt, "not allowed here"), "{:?}", texts(&rt));
    assert_eq!(switch_on(&rt), Some(false), "still off");
}

#[test]
fn login_item_row_is_found_by_settings_search_only_where_it_shows() {
    let entries = |rt: &rune::Runtime<App>| crate::settings::search::index(&rt.state).into_iter().any(|e| e.row.as_deref() == Some(ROW));
    assert!(entries(&settings_with(&TRAYED, None)));
    assert!(!entries(&settings_with(&TEST_DEF, None)));
    assert!(!entries(&settings_with(&TRAYED, Some(reporting(|_| LoginItemStatus::Unsupported)))));
}
