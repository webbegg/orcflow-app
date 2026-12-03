//! Settings pages plugins add (`ctx.AddSettingsPage`), drawn by their `render(view)`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use orcflow_plugin::{Life, Plugin, Tier};
use rune::{Key, Runtime};

use super::MAX_FIELD;
use crate::App;
use crate::settings::{self, Page};
use crate::test_support::*;

fn hello(init: &str) -> Plugin {
    Plugin::from_files(
        Tier::Bundled,
        [("plugin.json", r#"{"id":"hello","name":"Hello","version":"1.0.0"}"#), ("init.js", init)],
    )
    .unwrap()
}

const PAGE: &str = r#"
const ui = require("@rune/ui");
module.exports = { activate(ctx) {
    ctx.AddSettingsPage({
        id: "prefs",
        title: "Hello prefs",
        description: "Hello's own settings.",
        render(view) {
            const loud = ctx.Get("loud") === true;
            return ui.col({ gap: 12 }, [
                ui.text(loud ? "Loud: on" : "Loud: off"),
                ui.settingsList({ title: "Greeting" }, [
                    ui.settingsRow({ id: "loud", title: "Greet loudly", description: "Shout it." },
                        ui.switch({ key: "loud", checked: loud, onChange: (e) => ctx.Set("loud", e.checked) })),
                    ui.settingsRow({ id: "say", title: "Say hello" },
                        ui.button({ key: "say", label: "Say it", onPress() {
                            ctx.Toast(loud ? "HELLO" : "hello there");
                        } })),
                    ui.settingsRow({ id: "size", title: "Size" },
                        ui.segmented({ key: "size", value: ctx.Get("size") ?? "m",
                            options: [{ id: "s", label: "Small" }, { id: "m", label: "Medium" }],
                            onChange: (e) => ctx.Set("size", e.value) })),
                ]),
            ]);
        },
    });
} };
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
        r#"module.exports = { activate(ctx) {
            ctx.AddSettingsPage({ id: "prefs", title: "Hello prefs", render() { throw new Error("bad page"); } });
        } };"#,
    );
    assert!(has_text(&rt, "bad page"));
    assert!(shown(&rt, "settings-rail"));
}

const ACTIONS: &str = r#"
const ui = require("@rune/ui");
module.exports = { activate(ctx) {
    ctx.AddSettingsPage({ id: "prefs", title: "Hello prefs", description: "Hello's own settings.",
        render() { return ui.text("Body"); },
        renderActions() {
            return ui.row({ gap: 8 }, [
                ui.button({ key: "refresh", label: "Refresh", onPress() {} }),
                ui.button({ key: "docs", label: "Docs", onPress() { ctx.Toast("Opening docs"); } }),
            ]);
        } });
} };
"#;

#[test]
fn actions_that_throw_leave_the_body_drawn_once() {
    let mut rt = on_page(
        r#"const ui = require("@rune/ui");
        let renders = 0;
        module.exports = { activate(ctx) {
            ctx.AddSettingsPage({ id: "prefs", title: "Hello prefs",
                render() { renders += 1; return ui.text("Body " + renders); },
                renderActions() { throw new Error("no actions"); } });
        } };"#,
    );
    let body = |rt: &Runtime<App>| texts(rt).into_iter().find(|t| t.starts_with("Body ")).unwrap();
    let first = body(&rt);
    // Frames that rebuild the view, as a moving pointer's do.
    for _ in 0..5 {
        rt.invalidate();
        rt.frame(0.0);
    }
    assert_eq!(body(&rt), first, "the body isn't drawn again");
    assert!(has_text(&rt, "no actions"), "the actions' error shows: {:?}", texts(&rt));
}

#[test]
fn one_editor_in_the_body_and_the_actions_gets_two_keys() {
    let mut rt = on_page(
        r#"const ui = require("@rune/ui");
        module.exports = { activate(ctx) {
            const q = ctx.CreateEditor("");
            ctx.AddSettingsPage({ id: "prefs", title: "Hello prefs",
                render() { return ui.col({}, [ui.field({ editor: q })]); },
                renderActions() { return ui.row({}, [ui.field({ editor: q })]); } });
        } };"#,
    );
    let keyed = |k: &str| rt.elements().into_iter().filter(|e| e.key.as_deref() == Some(k)).count();
    assert_eq!(keyed("plugin-field-0"), 1, "the body's");
    assert_eq!(keyed("actions/plugin-field-0"), 1, "the actions'");
    click(&mut rt, "actions/plugin-field-0");
    type_text(&mut rt, "hi");
    assert_eq!(rt.state.plugins.get("hello").unwrap().editors()[0].text, "hi", "the same editor");
}

fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key:?}")).rect
}

const SECTION: &str = r#"
const ui = require("@rune/ui");
module.exports = { activate(ctx) {
    ctx.AddSettingsPage({ id: "extra", title: "Hello extras", page: "general", render() {
        const loud = ctx.Get("loud") === true;
        return ui.settingsList({ title: "Hello" }, [
            ui.settingsRow({ id: "loud", title: "Greet loudly" },
                ui.switch({ key: "loud", checked: loud, onChange: (e) => ctx.Set("loud", e.checked) })),
            ui.settingsRow({ id: "color", title: "Colour" },
                ui.select({ key: "color", value: ctx.Get("color"), placeholder: "Pick a colour",
                    options: [{ value: "red", label: "Red" }, { value: "blue", label: "Blue" }],
                    onChange: (e) => ctx.Set("color", e.value) })),
        ]);
    } });
} };
"#;

fn on_general(init: &str) -> Runtime<App> {
    let mut rt = runtime_with(App::with_plugins(vec![hello(init)], None), true);
    press(&mut rt, Key::Command(','), primary());
    rt
}

#[test]
fn a_section_for_a_host_page_is_drawn_at_its_end_and_not_in_the_rail() {
    let mut rt = on_general(SECTION);
    assert_eq!(settings::state(&rt.state).page, Page::General);
    assert!(!shown(&rt, "settings-nav-hello.extra"), "no page of its own");
    let language = rect(&rt, "setting-language");
    let section = rect(&rt, "plugin-section-hello.extra");
    assert!(section[1] > language[1], "after the page's own rows");
    assert!(has_text(&rt, "Greet loudly"));
    click(&mut rt, "loud");
    assert_eq!(saved(&rt, "loud"), Some(serde_json::json!(true)));
    click(&mut rt, "settings-nav-appearance");
    assert!(!shown(&rt, "plugin-section-hello.extra"), "only on its host page");
}

#[test]
fn a_section_s_select_opens_and_picks() {
    let mut rt = on_general(SECTION);
    click(&mut rt, "hello/color-trigger");
    assert!(has_text(&rt, "Blue"), "its list is open: {:?}", texts(&rt));
    click(&mut rt, "option1");
    assert_eq!(saved(&rt, "color"), Some(serde_json::json!("blue")));
}

#[test]
fn two_plugins_sections_on_one_page_keep_their_selects_apart() {
    let plugin = |id: &str| {
        let init = format!(
            r#"const ui = require("@rune/ui");
            module.exports = {{ activate(ctx) {{
                ctx.AddSettingsPage({{ id: "extra", title: "{id}", page: "general", render() {{
                    return ui.settingsList({{ title: "{id}" }}, [ui.settingsRow({{ id: "pick", title: "Pick" }},
                        ui.select({{ options: [{{ value: "a", label: "A {id}" }}, {{ value: "b", label: "B {id}" }}],
                            onChange: (e) => ctx.Set("pick", e.value) }}))]);
                }} }});
            }} }};"#
        );
        let manifest = format!(r#"{{"id":"{id}","name":"{id}","version":"1.0.0"}}"#);
        Plugin::from_files(Tier::Bundled, [("plugin.json", manifest.as_str()), ("init.js", init.as_str())]).unwrap()
    };
    let mut rt = runtime_with(App::with_plugins(vec![plugin("aaa"), plugin("bbb")], None), true);
    press(&mut rt, Key::Command(','), primary());
    let trigger = rect(&rt, "bbb/plugin-select-trigger");
    click(&mut rt, "bbb/plugin-select-trigger");
    let list = rect(&rt, "bbb/plugin-select-content");
    assert!(list[1] >= trigger[1] + trigger[3] - 0.5, "its list opens under its own trigger: {list:?} {trigger:?}");
    assert!(has_text(&rt, "B bbb") && !has_text(&rt, "B aaa"));
    click(&mut rt, "option1");
    assert_eq!(rt.state.plugins.get("bbb").unwrap().store_value("pick"), Some(serde_json::json!("b")));
    assert_eq!(rt.state.plugins.get("aaa").unwrap().store_value("pick"), None);
}

#[test]
fn a_select_open_across_a_reload_closes_and_opens_again_working() {
    let mut rt = on_general(SECTION);
    click(&mut rt, "hello/color-trigger");
    rt.state.plugins.reload("hello");
    rt.frame(0.0);
    rt.frame(0.0);
    assert!(!shown(&rt, "option1"), "the old code's list closed");
    click(&mut rt, "hello/color-trigger");
    click(&mut rt, "option1");
    assert_eq!(saved(&rt, "color"), Some(serde_json::json!("blue")));
}

#[test]
fn a_section_for_a_page_the_app_does_not_have_fails_the_plugin() {
    let init = r#"module.exports = { activate(ctx) {
        ctx.AddSettingsPage({ id: "extra", title: "Hello extras", page: "servers", render() { return null; } });
    } };"#;
    let rt = runtime_with(App::with_plugins(vec![hello(init)], None), true);
    assert_ne!(life(&rt), Life::Running);
    let error = rt.state.plugins.get("hello").unwrap().error.clone().unwrap_or_default();
    assert!(error.contains("general, appearance or notifications"), "{error}");
}

#[test]
fn a_reloaded_page_s_switch_still_runs_the_plugin() {
    let mut rt = on_page(PAGE);
    rt.state.plugins.reload("hello");
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(life(&rt), Life::Running);
    click(&mut rt, "loud");
    assert_eq!(saved(&rt, "loud"), Some(serde_json::json!(true)));
    assert!(has_text(&rt, "Loud: on"));
}

#[test]
fn a_page_draws_its_actions_at_the_end_of_its_header_and_they_run() {
    let mut rt = on_page(ACTIONS);
    let header = rect(&rt, "settings-page-hello.prefs-header");
    let docs = rect(&rt, "docs");
    let body = rect(&rt, "settings-page-hello.prefs");
    assert!(docs[1] >= header[1] && docs[1] + docs[3] <= header[1] + header[3] + 0.5, "in the header: {docs:?} {header:?}");
    assert!((docs[0] + docs[2] - (body[0] + body[2])).abs() < 0.5, "at its end: {docs:?} {body:?}");
    click(&mut rt, "docs");
    assert!(has_text(&rt, "Opening docs"));
}

#[test]
fn actions_that_draw_nothing_leave_the_header_as_it_is() {
    let page = |actions: &str| {
        on_page(&format!(
            r#"module.exports = {{ activate(ctx) {{
                ctx.AddSettingsPage({{ id: "prefs", title: "Hello prefs", description: "Hello's own settings.", render() {{ return null; }}{actions} }});
            }} }};"#
        ))
    };
    let (plain, empty) = (page(""), page(", renderActions() { return null; }"));
    let header = "settings-page-hello.prefs-header";
    assert_eq!(rect(&empty, header), rect(&plain, header));
    assert!(has_text(&empty, "Hello prefs"));
}

#[test]
fn actions_that_are_not_a_function_fail_the_plugin() {
    let init = r#"module.exports = { activate(ctx) {
        ctx.AddSettingsPage({ id: "prefs", title: "Hello prefs", render() { return null; }, renderActions: 3 });
    } };"#;
    let rt = runtime_with(App::with_plugins(vec![hello(init)], None), true);
    assert_ne!(life(&rt), Life::Running);
    let error = rt.state.plugins.get("hello").unwrap().error.clone().unwrap_or_default();
    assert!(error.contains("renderActions must be a function"), "{error}");
}

const INPUTS: &str = r#"
const ui = require("@rune/ui");
module.exports = { activate(ctx) {
    const name = ctx.CreateEditor(ctx.Get("name") ?? "Ada");
    ctx.AddSettingsPage({ id: "prefs", title: "Hello prefs", render() {
        return ui.col({ gap: 12 }, [
            ui.text("Saved: " + (ctx.Get("name") ?? "-")),
            ui.text("Submitted: " + (ctx.Get("sent") ?? "-")),
            ui.text("Color: " + (ctx.Get("color") ?? "none")),
            ui.field({ key: "name", editor: name, placeholder: "Your name",
                onChange: (e) => ctx.Set("name", e.text),
                onSubmit: (e) => ctx.Set("sent", e.text) }),
            ui.button({ key: "clear", label: "Clear", onPress() { name.SetText(""); } }),
            ui.text("Reads: " + name.GetText()),
            ui.select({ key: "color", value: ctx.Get("color"), placeholder: "Pick a colour",
                options: [{ value: "red", label: "Red" }, { value: "blue", label: "Blue" }],
                onChange: (e) => ctx.Set("color", e.value) }),
        ]);
    } });
} };
"#;

fn saved(rt: &Runtime<App>, key: &str) -> Option<serde_json::Value> {
    rt.state.plugins.get("hello").unwrap().store_value(key)
}

const FIELDS: &str = r#"
const ui = require("@rune/ui");
module.exports = { activate(ctx) {
    const notes = ctx.CreateEditor("");
    const query = ctx.CreateEditor("abc");
    const code = ctx.CreateEditor("let x");
    ctx.AddSettingsPage({ id: "prefs", title: "Hello prefs", render() {
        return ui.col({ gap: 12 }, [
            ui.field({ key: "notes", editor: notes, multiline: true, rows: 4,
                onChange: (e) => ctx.Set("notes", e.text),
                onSubmit: (e) => ctx.Set("notesSent", e.text) }),
            ui.field({ key: "query", editor: query, clearable: true, icon: "magnifying-glass",
                keys: ["ArrowDown", "Escape"],
                onKey: (e) => ctx.Set("key", e.key),
                onChange: (e) => ctx.Set("query", e.text) }),
            ui.field({ key: "code", editor: code, mono: true, w: "full" }),
        ]);
    } });
} };
"#;

fn text_of(v: Option<serde_json::Value>) -> String {
    v.and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

#[test]
fn a_multiline_field_takes_enter_as_a_new_line_and_mod_enter_submits() {
    let mut rt = on_page(FIELDS);
    click(&mut rt, "notes");
    type_text(&mut rt, "one");
    press(&mut rt, Key::Enter, rune::Mods::default());
    type_text(&mut rt, "two");
    assert_eq!(text_of(saved(&rt, "notes")), "one\ntwo");
    assert_eq!(saved(&rt, "notesSent"), None, "Enter alone doesn't submit");
    press(&mut rt, Key::Enter, primary());
    assert_eq!(text_of(saved(&rt, "notesSent")), "one\ntwo");
}

#[test]
fn a_clearable_field_empties_its_editor_and_says_so() {
    let mut rt = on_page(FIELDS);
    assert!(shown(&rt, "leading"), "its icon");
    click(&mut rt, "action");
    assert_eq!(saved(&rt, "query"), Some(serde_json::json!("")));
    assert_eq!(rt.state.plugins.get("hello").unwrap().editors()[1].text, "");
}

#[test]
fn a_field_hands_the_keys_it_lists_to_the_plugin() {
    let mut rt = on_page(FIELDS);
    click(&mut rt, "query");
    press(&mut rt, Key::Up, rune::Mods::default());
    press(&mut rt, Key::End, rune::Mods::default());
    assert_eq!(saved(&rt, "key"), None, "a key it didn't list stays the field's");
    press(&mut rt, Key::Down, rune::Mods::default());
    assert_eq!(saved(&rt, "key"), Some(serde_json::json!("ArrowDown")));
    press(&mut rt, Key::Escape, rune::Mods::default());
    assert_eq!(saved(&rt, "key"), Some(serde_json::json!("Escape")));
    assert!(settings::is_open(&rt.state), "the plugin took Escape, so Settings stays");
    type_text(&mut rt, "d");
    assert_eq!(saved(&rt, "query"), Some(serde_json::json!("abcd")), "other keys type as usual");
}

#[test]
fn a_second_escape_in_a_row_is_the_apps_so_a_field_cannot_trap_it() {
    let mut rt = on_page(FIELDS);
    click(&mut rt, "query");
    press(&mut rt, Key::Escape, rune::Mods::default());
    assert_eq!(saved(&rt, "key"), Some(serde_json::json!("Escape")));
    rt.state.plugins.get("hello").unwrap();
    let focused = |rt: &Runtime<App>| rt.state.plugins.get("hello").unwrap().editors()[1].focused;
    assert!(focused(&rt), "the plugin took the first");
    press(&mut rt, Key::Escape, rune::Mods::default());
    assert!(!focused(&rt) || !settings::is_open(&rt.state), "the second left the field");
}

#[test]
fn typing_past_the_limit_keeps_the_text_already_there() {
    let mut rt = on_page(FIELDS);
    click(&mut rt, "code");
    press(&mut rt, Key::End, rune::Mods::default());
    type_text(&mut rt, &"x".repeat(MAX_FIELD - 10));
    press(&mut rt, Key::Home, rune::Mods::default());
    type_text(&mut rt, &"y".repeat(50));
    let text = rt.state.plugins.get("hello").unwrap().editors()[2].text.clone();
    assert_eq!(text.chars().count(), MAX_FIELD);
    assert!(text.starts_with("yyyyylet x"), "only what fits went in: {}…", &text[..20]);
}

#[test]
fn a_field_holds_no_more_than_its_limit() {
    let mut rt = on_page(FIELDS);
    click(&mut rt, "notes");
    type_text(&mut rt, &"x".repeat(MAX_FIELD + 50));
    assert_eq!(text_of(saved(&rt, "notes")).chars().count(), MAX_FIELD);
    assert_eq!(rt.state.plugins.get("hello").unwrap().editors()[0].text.chars().count(), MAX_FIELD);
}

#[test]
fn a_field_with_an_unknown_icon_or_key_says_so() {
    let rt = on_page(&FIELDS.replace("magnifying-glass", "no-such-icon"));
    assert!(has_text(&rt, "no-such-icon"), "{:?}", texts(&rt));
    let rt = on_page(&FIELDS.replace("\"Escape\"]", "\"Enter\"]"));
    assert!(has_text(&rt, "Enter"), "{:?}", texts(&rt));
}

#[test]
fn a_field_shows_its_editor_and_reports_typing() {
    let mut rt = on_page(INPUTS);
    assert!(has_text(&rt, "Ada"), "the editor's initial text");
    click(&mut rt, "name");
    type_text(&mut rt, "x");
    assert_eq!(saved(&rt, "name"), Some(serde_json::json!("Adax")), "onChange gets the text");
    assert!(has_text(&rt, "Reads: Adax"), "GetText reads what was typed");
    press(&mut rt, Key::Enter, rune::Mods::default());
    assert_eq!(saved(&rt, "sent"), Some(serde_json::json!("Adax")), "onSubmit on Enter");
}

#[test]
fn set_text_changes_the_field() {
    let mut rt = on_page(INPUTS);
    click(&mut rt, "clear");
    rt.frame(0.0);
    assert!(has_text(&rt, "Reads: "));
    assert!(!texts(&rt).iter().any(|t| t == "Ada"), "the field is empty: {:?}", texts(&rt));
    click(&mut rt, "name");
    type_text(&mut rt, "Bo");
    assert_eq!(saved(&rt, "name"), Some(serde_json::json!("Bo")));
}

#[test]
fn a_select_opens_and_reports_the_pick() {
    let mut rt = on_page(INPUTS);
    assert!(has_text(&rt, "Pick a colour"));
    click(&mut rt, "color-trigger");
    assert!(has_text(&rt, "Blue"), "the list is open");
    click(&mut rt, "option1");
    assert_eq!(saved(&rt, "color"), Some(serde_json::json!("blue")));
    assert!(has_text(&rt, "Color: blue"));
    assert!(!shown(&rt, "option0"), "the list closed");
}

#[test]
fn an_open_select_closes_when_its_page_is_left() {
    let mut rt = on_page(INPUTS);
    click(&mut rt, "color-trigger");
    press(&mut rt, Key::Escape, rune::Mods::default());
    assert!(settings::is_open(&rt.state), "Escape closed the list, not settings");
    assert!(!shown(&rt, "option0"));
    click(&mut rt, "color-trigger");
    rt.state.plugins.reload("hello");
    rt.frame(0.0);
    rt.frame(0.0);
    settings::show_page(&mut rt.state, Page::General);
    rt.frame(0.0);
    assert!(rt.state.plugins.open_select().is_none());
}

#[test]
fn a_select_leaves_out_options_whose_label_is_taken() {
    let mut rt = on_page(&INPUTS.replace(
        r#"{ value: "blue", label: "Blue" }"#,
        r#"{ value: "navy", label: "Red" }, { value: "blue", label: "Blue" }"#,
    ));
    click(&mut rt, "color-trigger");
    click(&mut rt, "option1");
    assert_eq!(saved(&rt, "color"), Some(serde_json::json!("blue")), "the second 'Red' isn't listed");
}

#[test]
fn a_reload_keeps_what_was_typed_and_a_restart_does_not() {
    let mut rt = on_page(FIELDS);
    click(&mut rt, "code");
    type_text(&mut rt, "!");
    assert!(has_text(&rt, "let x!"), "{:?}", texts(&rt));
    rt.state.plugins.reload("hello");
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(life(&rt), Life::Running);
    assert!(has_text(&rt, "let x!"), "the reloaded code finds the text as the user left it: {:?}", texts(&rt));
    click(&mut rt, "code");
    type_text(&mut rt, "?");
    assert!(has_text(&rt, "let x!?"), "and it still edits: {:?}", texts(&rt));
    rt.state.change_settings(|p| {
        p.plugins_disabled.insert("hello".into());
    });
    rt.frame(0.0);
    rt.state.change_settings(|p| {
        p.plugins_disabled.remove("hello");
    });
    for _ in 0..3 {
        rt.frame(0.0);
    }
    assert_eq!(life(&rt), Life::Running);
    click(&mut rt, "settings-nav-hello.prefs");
    rt.frame(0.0);
    assert!(has_text(&rt, "let x") && !has_text(&rt, "let x!?"), "turned off and on, it starts afresh: {:?}", texts(&rt));
}

#[test]
fn a_field_of_a_stopped_plugin_reaches_nothing() {
    let mut rt = on_page(INPUTS);
    click(&mut rt, "name");
    rt.state.change_settings(|p| {
        p.plugins_disabled.insert("hello".into());
    });
    // The field stays on screen this frame; typing into it must not reach the plugin.
    type_text(&mut rt, "zz");
    rt.frame(0.0);
    assert_eq!(saved(&rt, "name"), None);
    assert!(rt.state.plugins.get("hello").unwrap().editors().is_empty());
}

#[test]
fn editors_are_capped_and_a_field_needs_one() {
    let many = failing(
        r#"module.exports = { activate(ctx) { for (let i = 1; i <= 100; i++) { ctx.CreateEditor(); } } };"#,
    );
    assert!(many.contains("too many editors"), "{many}");
    let rt = on_page(
        r#"const ui = require("@rune/ui");
        module.exports = { activate(ctx) {
            ctx.AddSettingsPage({ id: "prefs", title: "Hello prefs", render() {
                return ui.col({}, [ui.field({ editor: { id: 0 } })]);
            } });
        } };"#,
    );
    assert!(has_text(&rt, "no editor"), "{:?}", texts(&rt));
}

/// Counts its starts in saved data; the second start adds a command, then fails.
const RESTARTS: &str = r#"
module.exports = { activate(ctx) {
    const boots = (ctx.Get("boots") ?? 0) + 1;
    ctx.Set("boots", boots);
    ctx.AddCommand({ id: "hello.c" + boots, title: "C", keybind: "mod+shift+h", run() { ctx.Toast("ran " + boots); } });
    ctx.AddSettingsPage({ id: "prefs", title: "Hello prefs", render() { throw new Error("bad page"); } });
    if (boots === 2) { throw new Error("second start fails"); }
} };
"#;

fn command_ids(rt: &Runtime<App>) -> Vec<&'static str> {
    rt.state.plugins.commands().iter().map(|c| c.id).collect()
}

#[test]
fn a_failed_reload_from_the_error_card_keeps_the_running_contributions() {
    let mut rt = on_page(RESTARTS);
    assert!(has_text(&rt, "bad page"));
    click(&mut rt, "js-reload");
    rt.frame(0.0);
    assert_eq!(command_ids(&rt), ["hello.c1"], "nothing from the VM that failed to start");
    press(&mut rt, Key::Command('h'), rune::Mods { shift: true, ..primary() });
    assert!(has_text(&rt, "ran 1"));
}

#[test]
fn a_reload_from_the_error_card_replaces_the_contributions() {
    let mut rt = on_page(&RESTARTS.replace("boots === 2", "boots === 99"));
    click(&mut rt, "js-reload");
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
        r#"const ui = require("@rune/ui");
        let ticks = 0;
        module.exports = { activate(ctx) {
            task.spawn(async () => { while (true) { ticks += 1; await task.wait(); } });
            ctx.AddSettingsPage({ id: "prefs", title: "Hello prefs", render() {
                return ui.col({ h: 400 }, [ui.virtualList({ count: 40, estimatedRowHeight: 20, version: ticks,
                    renderRow(i) {
                        const t = Date.now();
                        while (Date.now() - t < 20) {}
                        return ui.text(`row ${i}`);
                    } })]);
            } });
        } };"#,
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
    click(&mut rt, "welcome-signoff");
    type_text(&mut rt, "Bye");
    assert_eq!(rt.state.plugins.get("welcome").unwrap().store_value("signoff"), Some(serde_json::json!("Bye")));
    click(&mut rt, "welcome-step-trigger");
    click(&mut rt, "option1");
    assert_eq!(rt.state.plugins.get("welcome").unwrap().store_value("step"), Some(serde_json::json!("5")));
}

fn failing(init: &str) -> String {
    let mut rt = runtime_with(App::with_plugins(vec![hello(init)], None), true);
    rt.frame(0.0);
    assert_ne!(life(&rt), Life::Running);
    rt.state.plugins.get("hello").unwrap().error.clone().expect("why it failed")
}

#[test]
fn page_ids_titles_and_counts_are_checked() {
    let add = |spec: &str| format!("module.exports = {{ activate(ctx) {{ {spec} }} }};");
    let render = "render() { return null; }";
    let e = failing(&add(&format!(r#"ctx.AddSettingsPage({{ id: "a.b", title: "T", {render} }});"#)));
    assert!(e.contains("page id"), "{e}");
    let long = "x".repeat(65);
    let e = failing(&add(&format!(r#"ctx.AddSettingsPage({{ id: "p", title: "{long}", {render} }});"#)));
    assert!(e.contains("too long"), "{e}");
    let e = failing(&add(&format!(
        r#"for (let i = 1; i <= 9; i++) {{ ctx.AddSettingsPage({{ id: "p" + i, title: "T", {render} }}); }}"#
    )));
    assert!(e.contains("too many settings pages"), "{e}");
    let e = failing(&add(&format!(
        r#"for (let i = 1; i <= 2; i++) {{ ctx.AddSettingsPage({{ id: "p", title: "T", {render} }}); }}"#
    )));
    assert!(e.contains("already added"), "{e}");
}

#[test]
fn slow_presses_count_against_the_plugin_time_budget() {
    let mut rt = on_page(
        r#"const ui = require("@rune/ui");
        module.exports = { activate(ctx) {
            ctx.AddSettingsPage({ id: "prefs", title: "Hello prefs", render() {
                return ui.col({}, [ui.button({ key: "slow", label: "Slow", onPress() {
                    const t = Date.now();
                    while (Date.now() - t < 120) {}
                } })]);
            } });
        } };"#,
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
        r#"const ui = require("@rune/ui");
        let ticks = 0;
        module.exports = { activate(ctx) {
            task.spawn(async () => { while (true) { ticks += 1; await task.wait(); } });
            ctx.AddSettingsPage({ id: "prefs", title: "Hello prefs", render() {
                const t = Date.now();
                while (Date.now() - t < 120) {}
                return ui.text(`tick ${ticks}`);
            } });
        } };"#,
    );
    for i in 1..8 {
        rt.frame(f64::from(i) * 0.05);
    }
    assert_eq!(life(&rt), Life::Errored, "stopped for its renders' time");
    assert_eq!(settings::state(&rt.state).page, Page::Plugins);
}
