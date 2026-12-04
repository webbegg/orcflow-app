//! What an app's `AppDef` adds to the shell.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use orcflow_kernel::{CommandEntry, Feature, KernelBuilder};
use rune::Key;

use crate::testing::*;
use crate::{App, AppDef};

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
fn the_shells_features_come_first_and_stay() {
    let rt = runtime_for(App::new(&HOPPING), true);
    for id in ["palette.open", "settings.open", "hop.hop"] {
        assert!(rt.state.kernel.commands.get(id).is_some(), "{id}");
    }
    assert!(runtime().state.kernel.commands.get("hop.hop").is_none(), "only that app has it");
}
