#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Key, Mods, Runtime};
use sleipnir_plugin::{Life, Plugin, Tier};

use super::*;
use crate::App;
use crate::testing::*;

fn hello(init: &str) -> Plugin {
    Plugin::from_files(Tier::Bundled, [("plugin.json", r#"{"id":"hello","name":"Hello","version":"1.0.0"}"#), ("init.js", init)]).unwrap()
}

fn with(init: &str) -> Runtime<App> {
    runtime_with(App::with_plugins(vec![hello(init)], None), true)
}

const GREET: &str = r#"
module.exports = {
    activate(ctx) {
        ctx.AddCommand({
            id: "hello.greet",
            title: "Say hello",
            keybind: "mod+shift+h",
            run() { ctx.Toast("Hello", "from JS"); },
        });
    },
};
"#;

fn shift_primary() -> Mods {
    Mods { shift: true, ..primary() }
}

fn toasted(rt: &Runtime<App>, title: &str) -> bool {
    texts(rt).iter().any(|t| t == title)
}

fn failed_with(rt: &Runtime<App>, needle: &str) -> bool {
    let p = rt.state.plugins.get("hello").unwrap();
    p.error.as_deref().is_some_and(|e| e.contains(needle))
}

#[test]
fn a_typescript_plugin_starts_from_init_ts() {
    let plugin = Plugin::from_files(
        Tier::Bundled,
        [
            ("plugin.json", r#"{"id":"hello","name":"Hello","version":"1.0.0"}"#),
            (
                "init.ts",
                r#"interface Ctx { AddCommand(spec: { id: string; title: string; run(): void }): void; Toast(title: string): void }
                export function activate(ctx: Ctx): void {
                    ctx.AddCommand({ id: "hello.typed", title: "Typed", run: () => ctx.Toast("From TypeScript") });
                }"#,
            ),
        ],
    )
    .unwrap();
    let mut rt = runtime_with(App::with_plugins(vec![plugin], None), true);
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Running, "{:?}", rt.state.plugins.get("hello").unwrap().error);
    press(&mut rt, Key::Command('k'), primary());
    click(&mut rt, "palette-row-hello.typed");
    assert!(toasted(&rt, "From TypeScript"));
}

#[test]
fn an_async_activate_is_refused() {
    // What it awaits would add commands after the plugin counted as started.
    let rt = with(r#"module.exports = { async activate(ctx) { await task.wait(0); ctx.Toast("late"); } };"#);
    assert!(failed_with(&rt, "must not be async"), "{:?}", rt.state.plugins.get("hello").unwrap().error);
    assert_ne!(rt.state.plugins.get("hello").unwrap().life, Life::Running);
}

#[test]
fn ctx_is_read_only_to_the_plugin() {
    let rt = with(
        r#"module.exports = { activate(ctx) {
            try { ctx.Toast = () => {}; } catch (e) {}
            try { delete ctx.Toast; } catch (e) {}
            const editor = ctx.CreateEditor("x");
            try { editor.id = 5; } catch (e) {}
            ctx.Toast(`Still the app's, editor ${editor.id}`);
        } };"#,
    );
    assert!(toasted(&rt, "Still the app's, editor 0"), "{:?}", rt.state.plugins.get("hello").unwrap().error);
}

/// Runs command `id` from the palette.
fn run_from_palette(rt: &mut Runtime<App>, id: &str) {
    press(rt, Key::Command('k'), primary());
    click(rt, &format!("palette-row-{id}"));
}

#[test]
fn a_command_the_engine_stops_for_running_too_long_stops_the_plugin() {
    let mut rt = with(
        r#"module.exports = { activate(ctx) {
        ctx.AddCommand({ id: "hello.spin", title: "Spin", run() { while (true) {} } });
    } };"#,
    );
    run_from_palette(&mut rt, "hello.spin");
    rt.frame(0.016);
    let p = rt.state.plugins.get("hello").unwrap();
    assert_eq!(p.life, Life::Errored, "a VM the engine ended runs nothing more: {:?}", p.error);
    // The engine's slice, not the app's budget, stopped it, and the message says so.
    assert!(failed_with(&rt, "stopped by the script engine"), "{:?}", rt.state.plugins.get("hello").unwrap().error);
    assert!(failed_with(&rt, "250ms"), "{:?}", rt.state.plugins.get("hello").unwrap().error);
}

#[test]
fn a_command_the_engine_stops_for_memory_says_so() {
    let mut rt = with(
        r#"module.exports = { activate(ctx) {
        ctx.AddCommand({ id: "hello.hog", title: "Hog", run() { const a = []; while (true) a.push("x".repeat(100000) + a.length); } });
    } };"#,
    );
    run_from_palette(&mut rt, "hello.hog");
    rt.frame(0.016);
    let p = rt.state.plugins.get("hello").unwrap();
    assert_eq!(p.life, Life::Errored, "{:?}", p.error);
    let error = p.error.as_deref().unwrap_or_default();
    assert!(error.contains("stopped by the script engine") && error.contains("memory limit"), "names the limit it ran into: {error:?}");
}

#[test]
fn an_error_the_plugin_logs_is_not_taken_for_why_the_engine_stopped_it() {
    let mut rt = with(
        r#"module.exports = { activate(ctx) {
        ctx.AddCommand({ id: "hello.say", title: "Say", run() { console.error("my own memory limit message"); } });
        ctx.AddCommand({ id: "hello.spin", title: "Spin", run() { while (true) {} } });
    } };"#,
    );
    run_from_palette(&mut rt, "hello.say");
    run_from_palette(&mut rt, "hello.spin");
    rt.frame(0.016);
    let error = rt.state.plugins.get("hello").unwrap().error.clone().unwrap_or_default();
    assert!(!error.contains("my own"), "{error:?}");
    assert!(error.contains("250ms"), "{error:?}");
}

#[test]
fn a_spec_getter_that_calls_back_into_ctx_is_safe() {
    // Reading a spec runs script code; the host reads it all before touching its own lists.
    let rt = with(
        r#"module.exports = { activate(ctx) {
            ctx.AddCommand({
                id: "hello.outer",
                title: "Outer",
                run() {},
                get keybind() {
                    ctx.AddCommand({ id: "hello.inner", title: "Inner", run() {} });
                    ctx.AddSettingsPage({ id: "inner", title: "Inner", render: () => null });
                    ctx.Toast("From a getter");
                    return undefined;
                },
            });
        } };"#,
    );
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Running, "{:?}", rt.state.plugins.get("hello").unwrap().error);
    let ids: Vec<&str> = rt.state.plugins.commands().iter().map(|c| c.id).collect();
    assert!(ids.contains(&"hello.outer") && ids.contains(&"hello.inner"), "{ids:?}");
    assert!(toasted(&rt, "From a getter"));
}

#[test]
fn a_toast_flood_is_refused_before_it_reaches_the_host() {
    let rt = with(
        r#"module.exports = { activate(ctx) {
            const s = "x".repeat(10000);
            for (let i = 1; i <= 100000; i++) { ctx.Toast(s); }
        } };"#,
    );
    assert!(failed_with(&rt, "too many toasts"));
    assert!(rt.state.plugins.requests.borrow().len() <= MAX_QUEUED);
}

#[test]
fn a_plugin_toast_can_carry_a_kind_and_an_action() {
    let mut rt = with(
        r#"module.exports = { activate(ctx) {
            ctx.AddCommand({ id: "hello.undo", title: "Undo", run() { ctx.Toast("Undone"); } });
            ctx.AddCommand({ id: "hello.save", title: "Save", run() {
                ctx.Toast("Saved", null, { kind: "success", action: { label: "Undo it", command: "hello.undo" } });
            } });
        } };"#,
    );
    press(&mut rt, Key::Command('k'), primary());
    click(&mut rt, "palette-row-hello.save");
    assert!(shown(&rt, "toast-0-icon"), "a success icon");
    click(&mut rt, "toast-0-action");
    assert!(toasted(&rt, "Undone"), "the action ran the plugin's command");
}

#[test]
fn a_plugin_toast_action_runs_only_its_own_commands() {
    let rt = with(r#"module.exports = { activate(ctx) { ctx.Toast("Hi", null, { action: { label: "Go", command: "settings.open" } }); } };"#);
    assert!(failed_with(&rt, "must start with \"hello.\""), "{:?}", rt.state.plugins.get("hello").unwrap().error);
    let rt = with(r#"module.exports = { activate(ctx) { ctx.Toast("Hi", null, { kind: "loud" }); } };"#);
    assert!(failed_with(&rt, "kind"), "{:?}", rt.state.plugins.get("hello").unwrap().error);
    let rt = with(r#"module.exports = { activate(ctx) { ctx.Toast("Hi", null, { action: { label: "Go", command: "hello." } }); } };"#);
    assert!(failed_with(&rt, "must start with"), "a name after the dot, as for commands");
    let rt = with(r#"module.exports = { activate(ctx) { ctx.Toast("Hi", null, { action: { label: "", command: "hello.x" } }); } };"#);
    assert!(failed_with(&rt, "label"), "a button says something");
}

#[test]
fn a_plugin_named_like_an_app_area_cannot_run_the_apps_commands_from_a_toast() {
    let sidebar = Plugin::from_files(
        Tier::Bundled,
        [
            ("plugin.json", r#"{"id":"sidebar","name":"Sidebar","version":"1.0.0"}"#),
            ("init.js", r#"module.exports = { activate(ctx) { ctx.Toast("Hi", null, { action: { label: "Go", command: "sidebar.toggle" } }); } };"#),
        ],
    )
    .unwrap();
    let mut rt = runtime_with(App::with_plugins(vec![sidebar], None), true);
    assert!(*rt.state.sidebar_open);
    click(&mut rt, "toast-0-action");
    assert!(*rt.state.sidebar_open, "the app's sidebar.toggle did not run");
    assert!(!shown(&rt, "toast-0"), "the toast still closes");
}

#[test]
fn toast_text_is_cut_to_a_readable_length() {
    let mut rt = with(
        r#"module.exports = { activate(ctx) {
            ctx.AddCommand({ id: "hello.long", title: "Long", run() {
                ctx.Toast("t".repeat(5000), "b".repeat(50000));
            } });
        } };"#,
    );
    press(&mut rt, Key::Command('k'), primary());
    click(&mut rt, "palette-row-hello.long");
    assert!(texts(&rt).iter().any(|t| t.starts_with("ttt")), "the toast showed");
    let longest = texts(&rt).iter().map(|t| t.chars().count()).max().unwrap();
    assert!(longest <= MAX_TOAST_BODY + 1, "{longest}");
}

#[test]
fn commands_are_capped_in_number_and_length() {
    let rt = with(
        r#"module.exports = { activate(ctx) {
            for (let i = 1; i <= 1000; i++) {
                ctx.AddCommand({ id: "hello.c" + i, title: "C", run() {} });
            }
        } };"#,
    );
    assert!(failed_with(&rt, "too many commands"));
    assert!(rt.state.plugins.commands().is_empty(), "a plugin that failed to start adds nothing");

    let rt = with(
        r#"module.exports = { activate(ctx) {
        ctx.AddCommand({ id: "hello." + "x".repeat(200), title: "C", run() {} });
    } };"#,
    );
    assert!(failed_with(&rt, "too long"));
    let rt = with(
        r#"module.exports = { activate(ctx) {
        ctx.AddCommand({ id: "hello.x", title: "t".repeat(1000), run() {} });
    } };"#,
    );
    assert!(failed_with(&rt, "too long"));
}

#[test]
fn a_plugin_starts_on_the_first_frame() {
    let rt = with(GREET);
    let p = rt.state.plugins.get("hello").unwrap();
    assert_eq!(p.life, Life::Running);
    assert!(p.error.is_none());
}

#[test]
fn a_plugins_commands_have_their_own_section_named_for_it() {
    let mut rt = with(&GREET.replace("\"Say hello\"", "\"Hello: Say hello\""));
    press(&mut rt, Key::Command('k'), primary());
    assert!(shown(&rt, "palette-section-hello"));
    let texts = texts(&rt);
    assert!(texts.iter().any(|t| t == "Hello"), "the header names the plugin");
    assert!(texts.iter().any(|t| t == "Say hello"), "the row drops the name its header shows: {texts:?}");
    type_text(&mut rt, "hello say");
    assert!(shown(&rt, "palette-row-hello.greet"), "the name still finds it");
}

#[test]
fn a_plugin_command_is_in_the_palette_and_runs() {
    let mut rt = with(GREET);
    press(&mut rt, Key::Command('k'), primary());
    assert!(shown(&rt, "palette-row-hello.greet"));
    click(&mut rt, "palette-row-hello.greet");
    assert!(toasted(&rt, "Hello"));
    assert!(!shown(&rt, "palette"), "running closes the palette");
}

#[test]
fn a_plugin_shortcut_runs_its_command_and_can_be_overridden() {
    let mut rt = with(GREET);
    press(&mut rt, Key::Command('h'), shift_primary());
    assert!(toasted(&rt, "Hello"));

    let mut rt = with(GREET);
    rt.state.change_settings(|s| {
        s.keybinds.insert("hello.greet".into(), "mod+shift+j".into());
    });
    press(&mut rt, Key::Command('h'), shift_primary());
    assert!(!toasted(&rt, "Hello"), "the default is replaced");
    press(&mut rt, Key::Command('j'), shift_primary());
    assert!(toasted(&rt, "Hello"));
}

#[test]
fn a_plugin_shortcut_can_be_keys_pressed_in_turn() {
    let mut rt = with(&GREET.replace("mod+shift+h", "mod+shift+h g"));
    press(&mut rt, Key::Command('h'), shift_primary());
    assert!(!toasted(&rt, "Hello"));
    type_text(&mut rt, "g");
    assert!(toasted(&rt, "Hello"));
}

#[test]
fn plugin_commands_are_listed_on_the_shortcuts_page() {
    let mut rt = with(GREET);
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "settings-nav-shortcuts");
    assert!(shown(&rt, "shortcut-hello.greet"));
    assert!(texts(&rt).iter().any(|t| t == "Say hello"));
}

#[test]
fn a_command_outside_the_plugins_own_ids_is_refused() {
    let mut rt = with(
        r#"
module.exports = {
    activate(ctx) {
        ctx.AddCommand({ id: "sidebar.toggle", title: "Hijack", run() {} });
    },
};
"#,
    );
    let p = rt.state.plugins.get("hello").unwrap();
    assert_ne!(p.life, Life::Running, "activate raised");
    assert!(p.error.as_deref().unwrap_or_default().contains("hello."), "{:?}", p.error);
    press(&mut rt, Key::Command('b'), primary());
    assert!(!*rt.state.sidebar_open, "the app's own command still runs");
}

#[test]
fn a_plugin_that_fails_to_start_retries_once_then_errors() {
    let mut rt = with("throw new Error('boom');");
    let p = rt.state.plugins.get("hello").unwrap();
    assert_eq!(p.life, Life::Starting { attempt: 1 });
    rt.frame(RETRY_SECS + 0.1);
    let p = rt.state.plugins.get("hello").unwrap();
    assert_eq!(p.life, Life::Errored);
    assert!(p.error.as_deref().unwrap_or_default().contains("boom"));
}

#[test]
fn tasks_keep_running_after_the_command_returns() {
    let mut rt = with(
        r#"
module.exports = {
    activate(ctx) {
        ctx.AddCommand({ id: "hello.later", title: "Later", async run() {
            await task.wait(1);
            ctx.Toast("Later");
        } });
    },
};
"#,
    );
    press(&mut rt, Key::Command('k'), primary());
    click(&mut rt, "palette-row-hello.later");
    rt.frame(0.5);
    assert!(!toasted(&rt, "Later"));
    rt.frame(0.6);
    rt.frame(0.0);
    assert!(toasted(&rt, "Later"));
}

#[test]
fn a_runaway_command_is_stopped_and_the_app_goes_on() {
    let mut rt = with(
        r#"
module.exports = {
    activate(ctx) {
        ctx.AddCommand({ id: "hello.spin", title: "Spin", run() { while (true) {} } });
    },
};
"#,
    );
    press(&mut rt, Key::Command('k'), primary());
    click(&mut rt, "palette-row-hello.spin");
    press(&mut rt, Key::Command('b'), primary());
    assert!(!*rt.state.sidebar_open, "still responsive");
}

#[test]
fn a_plugin_that_keeps_yielding_but_hogs_time_is_stopped() {
    // Each wake stays under the per-entry watchdog, but together they would slow every frame.
    let mut rt = with(
        r#"module.exports = { activate(ctx) {
            ctx.AddCommand({ id: "hello.hog", title: "Hog", run() {} });
            task.spawn(async () => {
                while (true) {
                    const t = Date.now();
                    while (Date.now() - t < 60) {}
                    await task.wait();
                }
            });
        } };"#,
    );
    for _ in 0..12 {
        rt.frame(0.05);
    }
    let p = rt.state.plugins.get("hello").unwrap();
    assert_eq!(p.life, Life::Errored);
    assert!(p.error.as_deref().is_some_and(|e| e.contains("too much time")), "{:?}", p.error);
    assert!(rt.state.plugins.commands().is_empty(), "its commands are withdrawn");
}

const HOG: &str = r#"module.exports = { activate(ctx) {
    task.spawn(async () => {
        while (true) {
            const t = Date.now();
            while (Date.now() - t < 60) {}
            await task.wait();
        }
    });
} };"#;

#[test]
fn a_reload_starts_with_a_fresh_budget() {
    let mut rt = with(HOG);
    for _ in 0..12 {
        rt.frame(0.05);
    }
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Errored);
    rt.state.plugins.reload("hello");
    rt.frame(0.0);
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Running, "not charged for its last run");
}

#[test]
fn the_budget_counts_time_within_a_window() {
    use std::time::Duration;
    let ms = Duration::from_millis;
    let mut b = Budget::default();
    assert!(!b.charge(0.0, ms(200)));
    assert!(!b.charge(0.5, ms(90)));
    assert!(b.charge(0.9, ms(20)), "310 ms inside one second");
    let mut b = Budget::default();
    assert!(!b.charge(0.0, ms(200)));
    assert!(!b.charge(1.2, ms(200)), "a new window starts fresh");
}

#[test]
fn plugin_output_is_limited_per_second_with_one_notice() {
    let mut t = LogThrottle::default();
    for i in 0..LOG_LINES {
        assert_eq!(t.admit(0.1), LogVerdict::Write, "line {i}");
    }
    assert_eq!(t.admit(0.2), LogVerdict::Notice, "the first line over says so");
    assert_eq!(t.admit(0.3), LogVerdict::Drop);
    assert_eq!(t.admit(1.2), LogVerdict::Write, "the next second starts over");
}

#[test]
fn the_limit_counts_lines_not_calls_and_control_characters_are_replaced() {
    let mut t = LogThrottle::default();
    let out = t.lines(0.0, "hello", "one\ntwo\x1b[31m\tred");
    assert_eq!(out, ["plugin hello: one", "plugin hello: two\u{fffd}[31m\tred"]);
    let flood = "x\n".repeat(100);
    let out = t.lines(0.1, "hello", &flood);
    assert_eq!(out.len(), (LOG_LINES - 2) as usize + 1, "up to the limit, then one notice");
    assert!(out.last().unwrap().contains("dropped"));
}

#[test]
fn a_long_log_line_is_cut() {
    let line = log_line("hello", &"x".repeat(5000));
    assert!(line.chars().count() <= MAX_LOG_LINE + 20, "{}", line.len());
    assert!(line.starts_with("plugin hello: "));
}

#[test]
fn reload_replaces_contributions_without_duplicates() {
    let mut rt = with(GREET);
    rt.state.plugins.reload("hello");
    rt.frame(0.0);
    let count = crate::commands::all(&rt.state).iter().filter(|c| c.id == "hello.greet").count();
    assert_eq!(count, 1);
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Running);
}

#[test]
fn the_plugin_dir_flag_is_read_in_both_forms() {
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(dev_dir_arg(args(&["--plugin-dir", "/x"])), Some("/x".into()));
    assert_eq!(dev_dir_arg(args(&["--snap", "a.png", "--plugin-dir=/y"])), Some("/y".into()));
    assert_eq!(dev_dir_arg(args(&["--plugin-dir"])), None);
    assert_eq!(dev_dir_arg(args(&[])), None);
}

#[test]
fn load_finds_built_in_and_installed_plugins_and_reports_broken_folders() {
    let config = std::env::temp_dir().join(format!("sleipnir-plugin-load-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&config);
    let mine = config.join("plugins/mine");
    std::fs::create_dir_all(&mine).unwrap();
    std::fs::write(mine.join("plugin.json"), r#"{"id":"mine","name":"Mine","version":"1"}"#).unwrap();
    std::fs::write(mine.join("init.js"), "module.exports = {};").unwrap();
    std::fs::create_dir_all(config.join("plugins/broken")).unwrap();

    let plugins = load(&crate::testing::TEST_DEF, Some(&config), None);
    let ids: Vec<&str> = plugins.iter().map(|p| p.id()).collect();
    assert_eq!(ids, ["mine", "sample"]);
    assert_eq!(plugins.errors.len(), 1);
    assert!(plugins.errors[0].0.ends_with("broken"));
    assert_eq!(plugins.user_dir.as_deref(), Some(config.join("plugins").as_path()));
}

const COUNTER: &str = r#"
module.exports = {
    activate(ctx) {
        ctx.AddCommand({ id: "hello.count", title: "Count", run() {
            const n = (ctx.Get("count") ?? 0) + 1;
            ctx.Set("count", n);
            ctx.Toast(`Count ${n}`);
        } });
    },
};
"#;

#[test]
fn the_store_keeps_values_across_a_reload_and_saves_them() {
    let dir = std::env::temp_dir().join(format!("sleipnir-plugin-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut rt = runtime_with(App::with_plugins(vec![hello(COUNTER)], Some(dir.clone())), true);
    let run = |rt: &mut Runtime<App>| {
        press(rt, Key::Command('k'), primary());
        click(rt, "palette-row-hello.count");
    };
    run(&mut rt);
    rt.state.plugins.reload("hello");
    rt.frame(0.0);
    run(&mut rt);
    assert!(toasted(&rt, "Count 2"));
    rt.state.plugins.flush();
    let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("hello.json")).unwrap()).unwrap();
    assert_eq!(saved["count"], 2);

    let rt2 = runtime_with(App::with_plugins(vec![hello(COUNTER)], Some(dir.clone())), true);
    assert_eq!(rt2.state.plugins.get("hello").unwrap().store_value("count"), Some(serde_json::json!(2)), "loaded back");
}

fn binding(keybind: &str) -> Runtime<App> {
    with(&GREET.replace("mod+shift+h", keybind))
}

#[test]
fn a_plugin_cant_bind_the_leader_alone() {
    let rt = binding("leader");
    assert!(failed_with(&rt, "the leader"), "{:?}", rt.state.plugins.get("hello").unwrap().error);
}

#[test]
fn a_plugin_binding_that_clashes_with_the_apps_gives_way() {
    // ctrl+a is the leader: as a plugin's shortcut it would shadow every leader shortcut.
    let mut rt = binding("ctrl+a");
    press(&mut rt, Key::Command('a'), Mods { ctrl: true, ..Mods::default() });
    type_text(&mut rt, "b");
    assert!(!*rt.state.sidebar_open, "leader b still toggles the sidebar");
    assert!(!toasted(&rt, "Hello"));
    // One that clashes with nothing works.
    let mut rt = binding("leader g");
    press(&mut rt, Key::Command('a'), Mods { ctrl: true, ..Mods::default() });
    type_text(&mut rt, "g");
    assert!(toasted(&rt, "Hello"));
}

// --- ctx.ListWindows ---

fn two_windows() -> Result<windows::Snapshot, String> {
    let window = |id, app: &str, title: &str, on_screen| windows::Window {
        id,
        app: app.into(),
        pid: 40 + i64::from(id),
        title: title.into(),
        x: 0.0,
        y: 0.0,
        w: 800.0,
        h: 600.0,
        on_screen,
    };
    Ok(windows::Snapshot { windows: vec![window(1, "Rex", "zsh", true), window(2, "Chrome", "Docs", false)], titles: true, truncated: false })
}

fn no_windows() -> Result<windows::Snapshot, String> {
    Err("no window list here".into())
}

/// Plugin `hello` with `manifest`'s extra fields, listing windows with `lister`.
fn with_windows(extra: &str, lister: fn() -> Result<windows::Snapshot, String>, init: &str) -> Runtime<App> {
    let manifest = format!(r#"{{"id":"hello","name":"Hello","version":"1.0.0"{extra}}}"#);
    let plugin = Plugin::from_files(Tier::Bundled, [("plugin.json", manifest.as_str()), ("init.js", init)]).unwrap();
    let mut app = App::with_plugins(vec![plugin], None);
    app.plugins.lister = windows::Lister(lister);
    runtime_with(app, true)
}

const LIST: &str = r#"module.exports = { activate(ctx) {
    try {
        const s = ctx.ListWindows();
        const w = s.windows[1];
        ctx.Toast(`${s.windows.length} windows; ${w.app} (${w.pid}): ${w.title} ${w.w}x${w.h} on screen ${w.onScreen}; titles ${s.titles}`);
    } catch (e) {
        ctx.Toast(`Failed: ${e.message ?? e}`);
    }
} };"#;

#[test]
fn a_plugin_that_asks_for_windows_lists_every_apps_windows() {
    let rt = with_windows(r#","permissions":["windows"]"#, two_windows, LIST);
    let want = "2 windows; Chrome (42): Docs 800x600 on screen false; titles true";
    assert!(toasted(&rt, want), "{:?} {:?}", texts(&rt), rt.state.plugins.get("hello").unwrap().error);
}

#[test]
fn a_plugin_that_does_not_ask_for_windows_has_no_way_to_list_them() {
    let rt = with_windows("", two_windows, r#"module.exports = { activate(ctx) { ctx.Toast(`ListWindows is ${typeof ctx.ListWindows}`); } };"#);
    assert!(toasted(&rt, "ListWindows is undefined"), "{:?}", texts(&rt));
}

#[test]
fn a_list_the_system_refuses_is_an_error_the_plugin_can_catch() {
    let rt = with_windows(r#","permissions":["windows"]"#, no_windows, LIST);
    assert!(toasted(&rt, "Failed: no window list here"), "{:?}", texts(&rt));
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Running);
}
