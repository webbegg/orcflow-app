//! Settings › Plugins, turning plugins off and on, and the plugins built in.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use orcflow_plugin::{Life, Plugin, Tier};
use rune::{Key, Runtime};

use crate::App;
use crate::test_support::*;

fn hello(init: &str) -> Plugin {
    Plugin::from_files(
        Tier::Bundled,
        [("plugin.json", r#"{"id":"hello","name":"Hello","version":"1.2.3","description":"Says hello."}"#), ("init.luau", init)],
    )
    .unwrap()
}

const GREET: &str = r#"
return { activate = function(ctx)
    ctx:AddCommand({ id = "hello.greet", title = "Say hello", run = function() ctx:Toast("Hello") end })
end }
"#;

fn on_plugins(app: App) -> Runtime<App> {
    let mut rt = runtime_with(app, true);
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "settings-nav-plugins");
    rt
}

fn has_text(rt: &Runtime<App>, needle: &str) -> bool {
    texts(rt).iter().any(|t| t.contains(needle))
}

fn in_palette(rt: &mut Runtime<App>, id: &str) -> bool {
    press(rt, Key::Command('k'), primary());
    let there = shown(rt, &format!("palette-row-{id}"));
    press(rt, Key::Escape, Default::default());
    there
}

#[test]
fn the_page_lists_each_plugin_with_its_version_and_state() {
    let rt = on_plugins(App::with_plugins(vec![hello(GREET)], None));
    assert!(shown(&rt, "setting-plugin-hello"));
    assert!(has_text(&rt, "Hello"));
    assert!(has_text(&rt, "1.2.3"));
    assert!(has_text(&rt, "Says hello."));
    assert!(has_text(&rt, "Running"));
}

#[test]
fn turning_a_plugin_off_stops_it_and_is_saved() {
    let mut rt = on_plugins(App::with_plugins(vec![hello(GREET)], None));
    click(&mut rt, "plugin-hello-switch");
    assert!(rt.state.settings.plugins_disabled.contains("hello"));
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Disabled);
    assert!(has_text(&rt, "Off"));
    assert!(!in_palette(&mut rt, "hello.greet"));

    assert!(shown(&rt, "settings-plugins"), "the palette closed back onto the page");
    click(&mut rt, "plugin-hello-switch");
    assert!(rt.state.settings.plugins_disabled.is_empty());
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Running);
    assert!(in_palette(&mut rt, "hello.greet"));
}

#[test]
fn a_plugin_turned_off_never_starts() {
    let mut app = App::with_plugins(vec![hello("error('should not run')")], None);
    app.change_settings(|s| {
        s.plugins_disabled.insert("hello".into());
    });
    let rt = runtime_with(app, true);
    let p = rt.state.plugins.get("hello").unwrap();
    assert_eq!(p.life, Life::Disabled);
    assert!(p.error.is_none(), "its code never ran");
}

#[test]
fn a_failed_plugin_shows_why_and_reload_tries_again() {
    let mut rt = on_plugins(App::with_plugins(vec![hello("error('boom')")], None));
    rt.frame(crate::plugins::RETRY_SECS + 0.1);
    rt.frame(0.0);
    assert!(has_text(&rt, "boom"));
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Errored);
    click(&mut rt, "plugin-hello-reload");
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Starting { attempt: 1 }, "it was tried again");
}

#[test]
fn folders_that_failed_to_load_are_listed() {
    let mut app = App::with_plugins(Vec::new(), None);
    app.plugins.errors.push(("/plugins/broken".into(), "no plugin.json".into()));
    let rt = on_plugins(app);
    assert!(has_text(&rt, "/plugins/broken"));
    assert!(has_text(&rt, "no plugin.json"));
}

#[test]
fn the_built_in_plugins_start_cleanly() {
    let bundled = crate::plugins::bundled();
    assert!(!bundled.is_empty());
    let ids: Vec<String> = bundled.iter().map(|p| p.manifest.id.clone()).collect();
    let rt = runtime_with(App::with_plugins(bundled, None), true);
    for id in ids {
        let p = rt.state.plugins.get(&id).unwrap();
        assert_eq!(p.life, Life::Running, "{id}: {:?}", p.error);
    }
}
