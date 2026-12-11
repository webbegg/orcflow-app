//! Command palette and toasts, driven through the headless runtime.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Env, Key, KeyEvent, Mods, Runtime};

use super::palette::{self, PALETTE};
use super::toast::{self, TOAST_SECS};
use super::*;
use crate::testing::{click, has_text, texts};

fn runtime() -> Runtime<App> {
    let mut rt = Runtime::new(App::default(), view, crate::WINDOW_SIZE, Env::new(true, 1.0));
    rt.on_key = Some(keys::on_key);
    rt.poll = Some(crate::tick::poll);
    rt.frame(0.0);
    rt
}

fn primary() -> Mods {
    Mods { cmd: true, ctrl: !cfg!(target_os = "macos"), logo: cfg!(target_os = "macos"), ..Mods::default() }
}

fn press(rt: &mut Runtime<App>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.0);
}

fn type_text(rt: &mut Runtime<App>, s: &str) {
    press(rt, Key::Text(s.into()), Mods::default());
}

fn open_palette(rt: &mut Runtime<App>) {
    press(rt, Key::Command('p'), Mods { shift: true, ..primary() });
}

fn shown(rt: &Runtime<App>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
}

fn rows(rt: &Runtime<App>) -> Vec<String> {
    let mut rows: Vec<_> = rt.elements().into_iter().filter_map(|e| Some((e.rect[1], e.key?.strip_prefix("palette-row-")?.to_owned()))).collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, id)| id).collect()
}

/// The id of the row the palette has lit.
fn lit(rt: &Runtime<App>) -> String {
    palette::lit(&rt.state).unwrap_or_default().to_owned()
}

#[test]
fn mod_shift_p_opens_the_palette_listing_every_command_with_the_field_focused() {
    let mut rt = runtime();
    open_palette(&mut rt);
    assert!(rt.state.kernel.slots.get(&PALETTE).open);
    assert!(rt.state.kernel.overlays.contains(palette::ID));
    assert_eq!(rt.presented_focus_key(), Some("palette-input"));
    assert_eq!(rows(&rt), ["settings.open", "sidebar.toggle", "zoom.in", "zoom.out", "zoom.reset", "app.quit"]);
}

#[test]
fn typing_filters_the_commands_by_every_word() {
    let mut rt = runtime();
    open_palette(&mut rt);
    type_text(&mut rt, "zoom");
    assert_eq!(rows(&rt), ["zoom.in", "zoom.out", "zoom.reset", "setting:appearance:zoom"]);
    type_text(&mut rt, " out");
    assert_eq!(rows(&rt), ["zoom.out"]);
}

#[test]
fn arrows_move_the_selection_and_enter_runs_it_and_closes() {
    let mut rt = runtime();
    open_palette(&mut rt);
    type_text(&mut rt, "zoom");
    press(&mut rt, Key::Down, Mods::default());
    press(&mut rt, Key::Down, Mods::default());
    press(&mut rt, Key::Up, Mods::default());
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(rt.state.zoom(), 0.9, "zoom.out ran");
    assert!(!rt.state.kernel.slots.get(&PALETTE).open);
    assert!(rt.state.kernel.overlays.is_empty());
}

#[test]
fn escape_closes_the_palette_and_reopening_starts_empty() {
    let mut rt = runtime();
    open_palette(&mut rt);
    type_text(&mut rt, "zo");
    press(&mut rt, Key::Escape, Mods::default());
    assert!(!rt.state.kernel.slots.get(&PALETTE).open);
    assert!(rt.state.kernel.overlays.is_empty());
    assert!(!shown(&rt, "palette"));
    open_palette(&mut rt);
    assert_eq!(rt.state.kernel.slots.get(&PALETTE).query.text, "");
}

#[test]
fn clicking_a_row_runs_its_command() {
    let mut rt = runtime();
    open_palette(&mut rt);
    let (x, y) = rt.find("palette-row-sidebar.toggle").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(!*rt.state.sidebar_open);
    assert!(!rt.state.kernel.slots.get(&PALETTE).open);
}

#[test]
fn the_best_matches_come_first() {
    let mut rt = runtime();
    open_palette(&mut rt);
    // "Zoom in" has a word that starts with it; "Open settings" only holds it.
    type_text(&mut rt, "in");
    let want = ["zoom.in", "settings.open", "setting:appearance:ui-font", "setting:page:plugins", "setting:shortcuts:key-hints"];
    assert_eq!(rows(&rt), want);
}

#[test]
fn the_accent_marks_the_match_that_ranked_the_row() {
    assert_eq!(palette::marks("Zoom out", "o"), [(5, 6)], "the word that starts with it");
    assert_eq!(palette::marks("Open settings", "set op"), [(0, 2), (5, 8)]);
    assert_eq!(palette::marks("Toggle sidebar", "gg"), [(2, 4)]);
}

#[test]
fn only_a_word_of_three_letters_or_more_finds_a_command_by_its_id() {
    let mut rt = runtime();
    open_palette(&mut rt);
    type_text(&mut rt, "o");
    assert!(!rows(&rt).contains(&"zoom.reset".to_owned()), "\"Actual size\" has no o");
    press(&mut rt, Key::Backspace, Mods::default());
    type_text(&mut rt, "reset");
    assert_eq!(rows(&rt), ["zoom.reset"]);
}

#[test]
fn a_word_s_letters_in_order_from_a_word_start_find_a_command() {
    let mut rt = runtime();
    open_palette(&mut rt);
    type_text(&mut rt, "tgsb");
    assert_eq!(rows(&rt), ["sidebar.toggle"]);
    assert_eq!(palette::marks("Toggle sidebar", "tgsb"), [(0, 1), (2, 3), (7, 8), (11, 12)]);
}

#[test]
fn letters_in_order_rank_under_a_word_that_holds_them() {
    let mut rt = runtime();
    open_palette(&mut rt);
    // "Open settings" holds "se"; "sidebar" and "size" only have its letters in order.
    type_text(&mut rt, "se");
    assert_eq!(rows(&rt), ["settings.open", "sidebar.toggle", "zoom.reset", "setting:appearance:system-titlebar"]);
}

#[test]
fn letters_in_order_must_start_at_a_word() {
    let mut rt = runtime();
    open_palette(&mut rt);
    // "Toggle" has an o then an e, but not from its start: only "Open settings" counts.
    type_text(&mut rt, "oe");
    assert_eq!(rows(&rt), ["settings.open"]);
}

fn run_from_palette(rt: &mut Runtime<App>, query: &str) {
    open_palette(rt);
    type_text(rt, query);
    press(rt, Key::Enter, Mods::default());
}

#[test]
fn commands_run_from_the_palette_lead_it_next_time_newest_first() {
    let mut rt = runtime();
    run_from_palette(&mut rt, "zoom out");
    run_from_palette(&mut rt, "zoom in");
    run_from_palette(&mut rt, "zoom out");
    assert_eq!(rt.state.settings.recent_commands, ["zoom.out", "zoom.in"], "saved once each, newest first");
    open_palette(&mut rt);
    assert!(shown(&rt, "palette-section-recent"));
    assert_eq!(rows(&rt), ["zoom.out", "zoom.in", "settings.open", "sidebar.toggle", "zoom.reset", "app.quit"], "each listed once");
    assert_eq!(lit(&rt), "zoom.out", "Enter runs the last one again");
}

#[test]
fn only_the_last_five_are_kept() {
    let mut rt = runtime();
    for q in ["zoom in", "zoom out", "actual", "zoom in", "zoom out", "actual", "toggle", "open set"] {
        run_from_palette(&mut rt, q);
        if crate::settings::is_open(&rt.state) {
            press(&mut rt, Key::Escape, Mods::default());
        }
    }
    assert_eq!(rt.state.settings.recent_commands, ["settings.open", "sidebar.toggle", "zoom.reset", "zoom.out", "zoom.in"]);
}

#[test]
fn a_recent_command_wins_a_tie_under_a_query() {
    let mut rt = runtime();
    run_from_palette(&mut rt, "zoom out");
    open_palette(&mut rt);
    type_text(&mut rt, "zoom");
    assert_eq!(rows(&rt)[..2], ["zoom.out", "zoom.in"]);
}

#[test]
fn a_recent_command_that_is_gone_is_skipped() {
    let mut app = App::default();
    app.settings.recent_commands = vec!["gone.away".into()];
    let mut rt = Runtime::new(app, view, crate::WINDOW_SIZE, Env::new(true, 1.0));
    rt.on_key = Some(keys::on_key);
    rt.frame(0.0);
    open_palette(&mut rt);
    assert!(!shown(&rt, "palette-section-recent"));
    assert_eq!(rows(&rt), ["settings.open", "sidebar.toggle", "zoom.in", "zoom.out", "zoom.reset", "app.quit"]);
}

#[test]
fn a_query_lists_matching_settings_after_the_commands() {
    let mut rt = runtime();
    open_palette(&mut rt);
    type_text(&mut rt, "zoom");
    assert!(shown(&rt, "palette-section-settings"));
    assert_eq!(rows(&rt), ["zoom.in", "zoom.out", "zoom.reset", "setting:appearance:zoom"]);
    let texts = crate::testing::texts(&rt);
    assert!(texts.iter().any(|t| t == "Appearance"), "the row says where the setting is: {texts:?}");
}

#[test]
fn an_empty_palette_lists_no_settings_and_shortcuts_are_not_repeated() {
    let mut rt = runtime();
    open_palette(&mut rt);
    assert!(!shown(&rt, "palette-section-settings"));
    type_text(&mut rt, "toggle sidebar");
    assert!(!rows(&rt).iter().any(|r| r.starts_with("setting:shortcut")), "the command row is the shortcut's: {:?}", rows(&rt));
}

#[test]
fn running_a_setting_opens_settings_on_its_row() {
    let mut rt = runtime();
    open_palette(&mut rt);
    type_text(&mut rt, "title bar");
    assert_eq!(lit(&rt), "setting:appearance:system-titlebar");
    press(&mut rt, Key::Enter, Mods::default());
    assert!(!rt.state.kernel.slots.get(&PALETTE).open);
    assert!(crate::settings::is_open(&rt.state));
    assert!(shown(&rt, "settings-appearance"));
    assert_eq!(crate::settings::search::reveal_of(&rt.state, "setting-system-titlebar"), Some(true), "its row lit");
    assert!(rt.state.settings.recent_commands.is_empty(), "a setting isn't a command");
}

#[test]
fn home_and_end_light_the_first_and_last_rows_and_up_wraps() {
    let mut rt = runtime();
    open_palette(&mut rt);
    press(&mut rt, Key::Up, Mods::default());
    assert_eq!(lit(&rt), "app.quit", "up from the first wraps to the last");
    press(&mut rt, Key::Home, Mods::default());
    assert_eq!(lit(&rt), "settings.open");
    press(&mut rt, Key::End, Mods::default());
    assert_eq!(lit(&rt), "app.quit");
}

/// The app with `plugins` plugins of `each` commands each ("p<n>.c<m>", titled "Item <m>").
fn with_many_commands(plugins: usize, each: usize) -> Runtime<App> {
    let list = (0..plugins)
        .map(|n| {
            let manifest = format!(r#"{{"id":"p{n}","name":"Plugin {n}","version":"1.0.0"}}"#);
            let init = format!(
                r#"module.exports = {{ activate(ctx) {{ for (let m = 0; m < {each}; m++) {{
                    ctx.AddCommand({{ id: "p{n}.c" + m, title: "Item " + m, run() {{}} }}); }} }} }};"#
            );
            sleipnir_plugin::Plugin::from_files(sleipnir_plugin::Tier::Bundled, [("plugin.json", manifest.as_str()), ("init.js", init.as_str())])
                .unwrap()
        })
        .collect();
    let mut rt = Runtime::new(App::with_plugins(list, None), view, crate::WINDOW_SIZE, Env::new(true, 1.0));
    rt.on_key = Some(keys::on_key);
    rt.poll = Some(crate::tick::poll);
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

#[test]
fn a_long_list_builds_only_the_rows_near_sight_and_the_keys_reach_every_one() {
    let mut rt = with_many_commands(5, 60);
    open_palette(&mut rt);
    let listed = palette::entries(&rt.state).len();
    assert!(listed > 300, "{listed} listed");
    let built = rows(&rt).len();
    assert!(built < listed / 2, "{built} of {listed} rows built");
    assert!(shown(&rt, "palette-row-settings.open"), "the first row");
    press(&mut rt, Key::End, Mods::default());
    rt.frame(0.0);
    assert_eq!(lit(&rt), "p4.c59");
    assert!(shown(&rt, "palette-row-p4.c59"), "End brings the last row into sight");
    assert!(!shown(&rt, "palette-row-settings.open"), "and the first goes");
    assert!(shown(&rt, "palette-section-p4"), "its section's header holds the top");
    press(&mut rt, Key::Down, Mods::default());
    rt.frame(0.0);
    assert_eq!(lit(&rt), "settings.open", "down from the last wraps to the first");
    assert!(shown(&rt, "palette-row-settings.open"));
}

#[test]
fn the_pointer_lights_the_row_it_moves_over_and_only_that_one() {
    let mut rt = runtime();
    open_palette(&mut rt);
    let (x, y) = rt.find("palette-row-zoom.in").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.0);
    assert_eq!(lit(&rt), "zoom.in");
    let fill = |rt: &Runtime<App>, k: &str| crate::testing::fill_of(rt, &format!("palette-row-{k}"));
    assert_eq!(fill(&rt, "settings.open").a, 0.0, "the first row lets the highlight go");
    assert!(fill(&rt, "zoom.in").a > 0.0);
    press(&mut rt, Key::Enter, Mods::default());
    assert!(rt.state.zoom() > 1.0, "Enter runs the lit row");
}

#[test]
fn a_pointer_that_has_not_moved_leaves_the_light_where_the_keys_put_it() {
    let mut rt = runtime();
    open_palette(&mut rt);
    let (x, y) = rt.find("palette-row-zoom.in").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.0);
    press(&mut rt, Key::Down, Mods::default());
    assert_eq!(lit(&rt), "zoom.out");
    // The list scrolling under a still pointer reports it at the same place.
    rt.pointer_move(x, y);
    rt.frame(0.0);
    assert_eq!(lit(&rt), "zoom.out");
}

#[test]
fn a_shortcut_shows_as_keycaps() {
    let mut rt = runtime();
    open_palette(&mut rt);
    let texts = crate::testing::texts(&rt);
    assert!(texts.iter().any(|t| t == "B"), "each key its own cap: {texts:?}");
    assert!(!texts.iter().any(|t| t.contains("+B")), "not one joined label");
}

#[test]
fn no_match_says_so() {
    let mut rt = runtime();
    open_palette(&mut rt);
    type_text(&mut rt, "qqqq");
    assert!(rows(&rt).is_empty());
    assert!(shown(&rt, "palette-empty"));
}

#[test]
fn a_toast_shows_then_expires() {
    let mut rt = runtime();
    toast::say(&mut rt.state, "Saved");
    rt.frame(0.0);
    assert!(shown(&rt, "toast-0"));
    for _ in 0..((TOAST_SECS + 1.0) * 10.0) as usize {
        rt.frame(0.1);
    }
    assert!(!shown(&rt, "toast-0"), "gone after {TOAST_SECS}s");
}

#[test]
fn a_toast_stays_as_long_as_the_setting_says() {
    let mut rt = runtime();
    rt.state.change_settings(|s| s.toast_secs = 2);
    toast::say(&mut rt.state, "Saved");
    rt.frame(0.0);
    for _ in 0..15 {
        rt.frame(0.1);
    }
    assert!(shown(&rt, "toast-0"), "still there at 1.5s");
    for _ in 0..10 {
        rt.frame(0.1);
    }
    assert!(!shown(&rt, "toast-0"), "gone after 2s");

    rt.state.change_settings(|s| s.toast_secs = 0);
    toast::say(&mut rt.state, "Kept");
    rt.frame(0.0);
    for _ in 0..600 {
        rt.frame(0.1);
    }
    assert!(shown(&rt, "toast-1"), "0 keeps it until it's closed");
    click(&mut rt, "toast-1-dismiss");
    rt.frame(1.0);
    assert!(!shown(&rt, "toast-1"));
}

#[test]
fn a_toast_sits_where_the_setting_puts_it() {
    use sleipnir_settings::Corner;
    let mut rt = runtime();
    let [w, h] = [crate::WINDOW_SIZE.0, crate::WINDOW_SIZE.1];
    let at = |rt: &Runtime<App>, id: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(id)).unwrap().target;
    toast::say(&mut rt.state, "Saved");
    rt.frame(0.0);
    let [x, y, cw, ch] = at(&rt, "toast-0");
    assert!(x + cw > w - 40.0 && y + ch > h - 40.0, "bottom right by default: {x} {y}");
    rt.state.change_settings(|s| s.toast_spot = Corner::TopLeft);
    rt.invalidate();
    rt.frame(1.0);
    let [x, y, ..] = at(&rt, "toast-0");
    assert!(x < 40.0 && y < 80.0, "top left: {x} {y}");
    assert!(y >= super::chrome::TITLEBAR_H, "below the titlebar, clear of the window's controls: {y}");
    rt.state.change_settings(|s| s.toast_spot = Corner::BottomCenter);
    rt.invalidate();
    rt.frame(1.0);
    let [x, _, cw, _] = at(&rt, "toast-0");
    assert!(((x + cw / 2.0) - w / 2.0).abs() < 2.0, "centred: {x} {cw}");
}

#[test]
fn every_toast_is_kept_newest_first_even_once_gone() {
    let mut rt = runtime();
    toast::notify(&mut rt.state, "First", "one");
    toast::say(&mut rt.state, "Second");
    toast::dismiss(&mut rt.state, 0);
    let past: Vec<_> = toast::history(&rt.state).iter().map(|t| t.title.as_str()).collect();
    assert_eq!(past, ["Second", "First"]);
    toast::clear_history(&mut rt.state);
    assert!(toast::history(&rt.state).is_empty());
}

#[test]
fn a_toast_shows_the_icon_of_its_kind() {
    use toast::{Kind, Notice};
    let mut rt = runtime();
    toast::show(&mut rt.state, Notice::new("Saved").kind(Kind::Success));
    toast::say(&mut rt.state, "Plain");
    rt.frame(0.0);
    assert!(shown(&rt, "toast-0-icon"), "a success toast leads with its icon");
    assert!(!shown(&rt, "toast-1-icon"), "a plain toast has none");
    assert_eq!(toast::history(&rt.state)[1].kind, Kind::Success, "the history keeps the kind");
}

#[test]
fn a_toasts_kind_picks_its_cards_tone() {
    use sleipnir_ui::foundations::Tone;
    use toast::Kind;
    let pairs = [
        (Kind::Plain, Tone::Neutral),
        (Kind::Info, Tone::Info),
        (Kind::Success, Tone::Success),
        (Kind::Warning, Tone::Warning),
        (Kind::Error, Tone::Danger),
    ];
    for (kind, tone) in pairs {
        assert_eq!(kind.tone(), tone, "{kind:?}");
    }
}

/// The card is the library's `ToastCard`: read once, as a group named by its title and
/// described by its body, so a screen reader hears both, each once.
#[test]
fn a_toast_is_read_once_as_the_librarys_card() {
    use toast::{Kind, Notice};
    let mut rt = runtime();
    toast::show(&mut rt.state, Notice::new("Could not save").body("The disk is full.").kind(Kind::Error));
    rt.frame(0.0);
    fn find<'a>(n: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
        if n["key"] == key {
            return Some(n);
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    let a11y = rt.accessibility_json();
    let card = find(&a11y, "toast-0").expect("the card is in the tree");
    assert_eq!((card["role"].as_str(), card["name"].as_str()), (Some("group"), Some("Could not save")), "a group named by its title");
    let all = a11y.to_string();
    assert_eq!(all.matches("The disk is full.").count(), 1, "its body is heard, once: {card}");
    assert!(card.to_string().contains("The disk is full."), "on the card: {card}");
    assert!(has_text(&rt, "The disk is full."), "and drawn");
}

#[test]
fn an_error_toast_stays_until_closed() {
    use toast::{Kind, Notice};
    let mut rt = runtime();
    toast::show(&mut rt.state, Notice::new("Could not save").kind(Kind::Error));
    toast::say(&mut rt.state, "Saved");
    rt.frame(0.0);
    for _ in 0..((TOAST_SECS + 5.0) * 10.0) as usize {
        rt.frame(0.1);
    }
    assert!(shown(&rt, "toast-0"), "an error waits to be read");
    assert!(!shown(&rt, "toast-1"), "the plain one went");
}

#[test]
fn a_toast_action_runs_its_command_and_closes_the_toast() {
    use toast::Notice;
    let mut rt = runtime();
    toast::show(&mut rt.state, Notice::new("Shortcut taken").action("Open settings", "settings.open"));
    rt.frame(0.0);
    assert!(texts(&rt).iter().any(|t| t == "Open settings"));
    click(&mut rt, "toast-0-action");
    rt.frame(1.0);
    assert!(crate::settings::is_open(&rt.state), "the command ran");
    assert!(!shown(&rt, "toast-0"), "and the toast closed");
}

#[test]
fn a_toast_closes_from_its_cross() {
    let mut rt = runtime();
    toast::notify(&mut rt.state, "Saved", "All of it");
    rt.frame(0.0);
    click(&mut rt, "toast-0-dismiss");
    rt.frame(0.5);
    assert!(!shown(&rt, "toast-0"));
}

#[test]
fn a_toast_waits_while_the_pointer_is_on_it() {
    let mut rt = runtime();
    toast::say(&mut rt.state, "Saved");
    rt.frame(0.0);
    let (x, y) = rt.find("toast-0").unwrap();
    rt.pointer_move(x, y);
    for _ in 0..((TOAST_SECS + 1.0) * 10.0) as usize {
        rt.frame(0.1);
    }
    assert!(shown(&rt, "toast-0"), "held under the pointer");
    rt.pointer_move(1.0, 1.0);
    rt.frame(0.0);
    rt.frame(TOAST_SECS - 0.5);
    assert!(shown(&rt, "toast-0"), "its time starts again from where it stopped, not at once");
    for _ in 0..30 {
        rt.frame(0.1);
    }
    assert!(!shown(&rt, "toast-0"), "then it goes");
}

#[test]
fn a_long_toast_body_wraps_instead_of_running_off() {
    let mut rt = runtime();
    toast::notify(&mut rt.state, "Hello from a plugin", "This toast came from plugins/welcome/init.js, and says a little more.");
    rt.frame(0.0);
    let card = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("toast-0")).unwrap();
    let body = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("toast-0-body")).unwrap();
    let ([cx, _, cw, _], [bx, _, bw, bh]) = (card.target, body.target);
    assert!(bh > 20.0, "two lines at least: {:?}", body.target);
    assert!(bx + bw <= cx + cw, "inside the card");
}
