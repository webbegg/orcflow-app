//! Settings pages plugins add (`ctx:AddSettingsPage`), drawn by their `render(view)`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use orcflow_plugin::{Life, Plugin, Tier};
use rune::{Key, Runtime};

use crate::App;
use crate::settings::{self, Page};
use crate::test_support::*;

fn hello(init: &str) -> Plugin {
    Plugin::from_files(
        Tier::Bundled,
        [("plugin.json", r#"{"id":"hello","name":"Hello","version":"1.0.0"}"#), ("init.luau", init)],
    )
    .unwrap()
}

const PAGE: &str = r#"
local ui = require("@rune/ui")
return { activate = function(ctx)
    ctx:AddSettingsPage({
        id = "prefs",
        title = "Hello prefs",
        description = "Hello's own settings.",
        render = function(view)
            local loud = ctx:Get("loud") == true
            return ui.col({ gap = 12 }, {
                ui.text(if loud then "Loud: on" else "Loud: off"),
                ui.settingsList({ title = "Greeting" }, {
                    ui.settingsRow({ id = "loud", title = "Greet loudly", description = "Shout it." },
                        ui.switch({ key = "loud", checked = loud, onChange = function(e) ctx:Set("loud", e.checked) end })),
                    ui.settingsRow({ id = "say", title = "Say hello" },
                        ui.button({ key = "say", label = "Say it", onPress = function()
                            ctx:Toast(if loud then "HELLO" else "hello there")
                        end })),
                    ui.settingsRow({ id = "size", title = "Size" },
                        ui.segmented({ key = "size", value = ctx:Get("size") or "m",
                            options = { { id = "s", label = "Small" }, { id = "m", label = "Medium" } },
                            onChange = function(e) ctx:Set("size", e.value) end })),
                }),
            })
        end,
    })
end }
"#;

fn on_page(init: &str) -> Runtime<App> {
    let mut rt = runtime_with(App::with_plugins(vec![hello(init)], None), true);
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "settings-nav-hello.prefs");
    rt
}

fn has_text(rt: &Runtime<App>, needle: &str) -> bool {
    texts(rt).iter().any(|t| t.contains(needle))
}

fn life(rt: &Runtime<App>) -> Life {
    rt.state.plugins.get("hello").unwrap().life
}

#[test]
fn a_plugins_page_is_in_the_rail_and_draws_its_rows() {
    let rt = on_page(PAGE);
    assert_eq!(settings::state(&rt.state).page, Page::Plugin("hello.prefs"));
    for words in ["Hello prefs", "Hello's own settings.", "Greeting", "Greet loudly", "Shout it.", "Loud: off", "Medium"] {
        assert!(has_text(&rt, words), "{words:?} on the page");
    }
}

#[test]
fn its_switch_runs_the_plugin_and_the_page_redraws() {
    let mut rt = on_page(PAGE);
    click(&mut rt, "loud");
    assert_eq!(rt.state.plugins.get("hello").unwrap().store_value("loud"), Some(serde_json::json!(true)));
    assert!(has_text(&rt, "Loud: on"));
    click(&mut rt, "loud");
    assert!(has_text(&rt, "Loud: off"));
}

#[test]
fn its_button_shows_a_toast_in_the_same_frame() {
    let mut rt = on_page(PAGE);
    click(&mut rt, "say");
    assert!(has_text(&rt, "hello there"));
}

#[test]
fn a_segmented_control_passes_the_picked_option() {
    let mut rt = on_page(PAGE);
    click(&mut rt, "size-s");
    assert_eq!(rt.state.plugins.get("hello").unwrap().store_value("size"), Some(serde_json::json!("s")));
}

#[test]
fn turning_the_plugin_off_removes_its_page_and_shows_plugins() {
    let mut rt = on_page(PAGE);
    rt.state.change_settings(|s| {
        s.plugins_disabled.insert("hello".into());
    });
    rt.frame(0.0);
    rt.frame(0.0);
    assert!(!shown(&rt, "settings-nav-hello.prefs"));
    assert_eq!(settings::state(&rt.state).page, Page::Plugins);
    assert!(shown(&rt, "settings-plugins"));
}

#[test]
fn a_render_error_shows_why_and_the_app_goes_on() {
    let rt = on_page(
        r#"return { activate = function(ctx)
            ctx:AddSettingsPage({ id = "prefs", title = "Hello prefs", render = function() error("bad page") end })
        end }"#,
    );
    assert!(has_text(&rt, "bad page"));
    assert!(shown(&rt, "settings-rail"));
}

/// Counts its starts in saved data; the second start adds a command, then fails.
const RESTARTS: &str = r#"
return { activate = function(ctx)
    local boots = (ctx:Get("boots") or 0) + 1
    ctx:Set("boots", boots)
    ctx:AddCommand({ id = "hello.c" .. boots, title = "C", keybind = "mod+shift+h", run = function() ctx:Toast("ran " .. boots) end })
    ctx:AddSettingsPage({ id = "prefs", title = "Hello prefs", render = function() error("bad page") end })
    if boots == 2 then error("second start fails") end
end }
"#;

fn command_ids(rt: &Runtime<App>) -> Vec<&'static str> {
    rt.state.plugins.commands().iter().map(|c| c.id).collect()
}

#[test]
fn a_failed_reload_from_the_error_card_keeps_the_running_contributions() {
    let mut rt = on_page(RESTARTS);
    assert!(has_text(&rt, "bad page"));
    click(&mut rt, "luau-reload");
    rt.frame(0.0);
    assert_eq!(command_ids(&rt), ["hello.c1"], "nothing from the VM that failed to start");
    press(&mut rt, Key::Command('h'), rune::Mods { shift: true, ..primary() });
    assert!(has_text(&rt, "ran 1"));
}

#[test]
fn a_reload_from_the_error_card_replaces_the_contributions() {
    let mut rt = on_page(&RESTARTS.replace("boots == 2", "boots == 99"));
    click(&mut rt, "luau-reload");
    rt.frame(0.0);
    assert_eq!(command_ids(&rt), ["hello.c2"], "the new VM's, not both");
    assert_eq!(rt.state.plugins.pages().len(), 1);
    assert!(has_text(&rt, "bad page"), "its page draws (and fails) as before, not 'already added'");
    press(&mut rt, Key::Command('h'), rune::Mods { shift: true, ..primary() });
    assert!(has_text(&rt, "ran 2"));
}

#[test]
fn list_rows_count_against_the_plugin_time_budget() {
    let mut rt = on_page(
        r#"local ui = require("@rune/ui")
        local ticks = 0
        return { activate = function(ctx)
            task.spawn(function() while true do ticks += 1; task.wait() end end)
            ctx:AddSettingsPage({ id = "prefs", title = "Hello prefs", render = function()
                return ui.col({ h = 400 }, { ui.virtualList({ count = 40, estimatedRowHeight = 20, version = ticks,
                    renderRow = function(i)
                        local t = os.clock()
                        while os.clock() - t < 0.02 do end
                        return ui.text(`row {i}`)
                    end }) })
            end })
        end }"#,
    );
    for i in 1..8 {
        rt.frame(f64::from(i) * 0.05);
    }
    assert_eq!(life(&rt), Life::Errored, "stopped for its rows' time");
}

#[test]
fn the_built_in_example_has_a_working_page() {
    let mut rt = runtime_with(App::with_plugins(crate::plugins::bundled(), None), true);
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "settings-nav-welcome.settings");
    assert!(has_text(&rt, "Counted to 0"));
    click(&mut rt, "welcome-announce");
    assert_eq!(rt.state.plugins.get("welcome").unwrap().store_value("announce"), Some(serde_json::json!(false)));
    click(&mut rt, "welcome-name-Orcflow");
    assert_eq!(rt.state.plugins.get("welcome").unwrap().store_value("name"), Some(serde_json::json!("Orcflow")));
}

fn failing(init: &str) -> String {
    let mut rt = runtime_with(App::with_plugins(vec![hello(init)], None), true);
    rt.frame(0.0);
    assert_ne!(life(&rt), Life::Running);
    rt.state.plugins.get("hello").unwrap().error.clone().expect("why it failed")
}

#[test]
fn page_ids_titles_and_counts_are_checked() {
    let add = |spec: &str| format!("return {{ activate = function(ctx) {spec} end }}");
    let render = "render = function() return nil end";
    let e = failing(&add(&format!(r#"ctx:AddSettingsPage({{ id = "a.b", title = "T", {render} }})"#)));
    assert!(e.contains("page id"), "{e}");
    let long = "x".repeat(65);
    let e = failing(&add(&format!(r#"ctx:AddSettingsPage({{ id = "p", title = "{long}", {render} }})"#)));
    assert!(e.contains("too long"), "{e}");
    let e = failing(&add(&format!(
        r#"for i = 1, 9 do ctx:AddSettingsPage({{ id = "p" .. i, title = "T", {render} }}) end"#
    )));
    assert!(e.contains("too many settings pages"), "{e}");
    let e = failing(&add(&format!(
        r#"for i = 1, 2 do ctx:AddSettingsPage({{ id = "p", title = "T", {render} }}) end"#
    )));
    assert!(e.contains("already added"), "{e}");
}

#[test]
fn slow_presses_count_against_the_plugin_time_budget() {
    let mut rt = on_page(
        r#"local ui = require("@rune/ui")
        return { activate = function(ctx)
            ctx:AddSettingsPage({ id = "prefs", title = "Hello prefs", render = function()
                return ui.col({}, { ui.button({ key = "slow", label = "Slow", onPress = function()
                    local t = os.clock()
                    while os.clock() - t < 0.12 do end
                end }) })
            end })
        end }"#,
    );
    for _ in 0..3 {
        click(&mut rt, "slow");
    }
    rt.frame(0.0);
    assert_eq!(life(&rt), Life::Errored, "stopped for its presses' time");
}

#[test]
fn a_slow_render_counts_against_the_plugin_time_budget() {
    let mut rt = on_page(
        r#"local ui = require("@rune/ui")
        local ticks = 0
        return { activate = function(ctx)
            task.spawn(function() while true do ticks += 1; task.wait() end end)
            ctx:AddSettingsPage({ id = "prefs", title = "Hello prefs", render = function()
                local t = os.clock()
                while os.clock() - t < 0.12 do end
                return ui.text(`tick {ticks}`)
            end })
        end }"#,
    );
    for i in 1..8 {
        rt.frame(f64::from(i) * 0.05);
    }
    assert_eq!(life(&rt), Life::Errored, "stopped for its renders' time");
    assert_eq!(settings::state(&rt.state).page, Page::Plugins);
}
