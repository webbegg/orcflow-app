//! What an app's `AppDef` adds to the shell.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::Key;
use sleipnir_kernel::{CommandEntry, Feature, KernelBuilder};

use crate::testing::*;
use crate::{App, AppDef, Config};

/// The test app with a feature of its own.
static HOPPING: AppDef = AppDef { features: &[&Hop], ..BASE };

struct Hop;

impl Feature<App> for Hop {
    fn id(&self) -> &'static str {
        "hop"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.add_command(CommandEntry::new("hop.hop", "Hop about", 100, |s: &mut App, _| crate::shell::toast::say(s, "Hopped")));
    }
}

#[test]
fn an_apps_own_feature_adds_its_commands_to_the_palette() {
    let mut rt = runtime_for(App::new(&HOPPING), true);
    press(&mut rt, Key::Command('k'), primary());
    type_text(&mut rt, "hop");
    assert!(shown(&rt, "palette-row-hop.hop"), "{:?}", texts(&rt));
    click(&mut rt, "palette-row-hop.hop");
    assert!(has_text(&rt, "Hopped"), "it runs: {:?}", texts(&rt));
}

/// A feature named like one of the shell's would be skipped without a word: it stops the app.
#[test]
#[should_panic(expected = "feature id \"settings\" is taken")]
fn an_apps_feature_cannot_take_a_shell_features_id() {
    struct Mine;
    impl Feature<App> for Mine {
        fn id(&self) -> &'static str {
            "settings"
        }
        fn register(&self, _: &mut KernelBuilder<App>) {}
    }
    static CLASH: AppDef = AppDef { features: &[&Mine], ..BASE };
    let _ = App::new(&CLASH);
}

#[test]
fn the_test_apps_window_comes_from_its_config() {
    assert_eq!((TEST_DEF.id(), TEST_DEF.name()), ("quokka", "Quokka"));
    assert_eq!((TEST_DEF.window().size(), TEST_DEF.window().min_size()), (WINDOW_SIZE, (1050.0, 640.0)));
}

/// A tray icon: a 16 px PNG.
const ICON: &[u8] = include_bytes!("test-tray.png");

/// The test app with a tray whose menu runs `command`.
macro_rules! trayed {
    ($command:literal) => {
        Config::new(concat!(
            r#"{"format": 1, "id": "quokka", "name": "Quokka", "windows": [{"label": "main", "layout": "shell", "title": "Q", "width": 800, "height": 600}], "#,
            r#""tray": {"menu": [{"title": "Run", "command": ""#,
            $command,
            r#""}, {"title": "Quit", "quit": true}]}}"#
        ))
    };
}

#[test]
fn a_tray_item_runs_a_command_of_the_shell_or_the_app() {
    static SHELLS: AppDef = AppDef { config: trayed!("settings.open"), tray_icon: Some(ICON), ..BASE };
    static APPS: AppDef = AppDef { config: trayed!("hop.hop"), tray_icon: Some(ICON), features: &[&Hop], ..BASE };
    SHELLS.check();
    APPS.check();
}

#[test]
#[should_panic(expected = "sleipnir.json: tray menu item \"Run\" runs \"hop.nope\", which is no command of the shell or the app")]
fn a_tray_item_cannot_run_a_command_nobody_registers() {
    static NOPE: AppDef = AppDef { config: trayed!("hop.nope"), tray_icon: Some(ICON), features: &[&Hop], ..BASE };
    NOPE.check();
}

#[test]
#[should_panic(expected = "sleipnir.json: there is a \"tray\" but no icon for it")]
fn a_tray_needs_an_icon() {
    static BARE: AppDef = AppDef { config: trayed!("settings.open"), ..BASE };
    let _ = App::new(&BARE);
}

#[test]
#[should_panic(expected = "sleipnir.json: AppDef.tray_icon isn't a PNG the shell can read")]
fn a_tray_icon_must_be_a_png() {
    static BROKEN: AppDef = AppDef { config: trayed!("settings.open"), tray_icon: Some(b"\x89PNG not really"), ..BASE };
    BROKEN.check();
}

#[test]
#[should_panic(expected = "sleipnir.json: AppDef.tray_icon is set but there is no \"tray\"")]
fn a_tray_icon_needs_a_tray() {
    static ICONED: AppDef = AppDef { tray_icon: Some(ICON), ..BASE };
    ICONED.check();
}

#[test]
#[should_panic(expected = "sleipnir.json: AppDef.tray_state is set but there is no \"tray\"")]
fn a_tray_state_needs_a_tray() {
    static STATED: AppDef = AppDef { tray_state: Some(|_| crate::tray::TrayState::default()), ..BASE };
    STATED.check();
}

#[test]
#[should_panic(expected = "sleipnir.json: format 2")]
fn checking_a_def_whose_config_cant_be_mounted_stops_the_app() {
    static BROKEN: AppDef = AppDef {
        config: Config::new(
            r#"{"format": 2, "id": "q", "name": "Q", "windows": [{"label": "main", "layout": "shell", "title": "Q", "width": 8, "height": 6}]}"#,
        ),
        ..BASE
    };
    BROKEN.check();
}

#[test]
fn the_shells_features_come_first_and_stay() {
    let rt = runtime_for(App::new(&HOPPING), true);
    for id in ["palette.open", "settings.open", "hop.hop"] {
        assert!(rt.state.kernel.commands.get(id).is_some(), "{id}");
    }
    assert!(runtime().state.kernel.commands.get("hop.hop").is_none(), "only that app has it");
}
