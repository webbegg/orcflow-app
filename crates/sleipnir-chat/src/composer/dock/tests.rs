use super::*;
use rune::{Cx, Env, Ime, Key, KeyEvent, Mods, Runtime, col};
use sleipnir_ui::elements::testing::{a11y, both, click, info, inside, states};

/// The window's state: the theme, the text and what is on it, and what the callbacks did.
struct Demo {
    t: Theme<'static>,
    edit: TextEdit,
    busy: bool,
    reduced: bool,
    files: Vec<Attachment>,
    log: Vec<String>,
    /// The keys the app's `on_key` handler takes, and the keys it was offered.
    take: Vec<Key>,
    seen: Vec<Key>,
}

fn demo(t: Theme<'static>, text: &str) -> Demo {
    Demo { t, edit: TextEdit::new(text), busy: false, reduced: false, files: Vec::new(), log: Vec::new(), take: Vec::new(), seen: Vec::new() }
}

fn keys(s: &mut Demo, ev: &KeyEvent, _: &mut Tx) -> bool {
    s.seen.push(ev.key.clone());
    s.take.contains(&ev.key)
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let composer = Composer::new("c", &s.edit)
        .on_edit(|s: &mut Demo| &mut s.edit)
        .on_submit(|s: &mut Demo, _: &mut Tx| s.log.push(format!("submit {}", s.edit.text)))
        .busy(s.busy)
        .reduced_motion(s.reduced)
        .on_stop(|s: &mut Demo, _: &mut Tx| s.log.push("stop".to_owned()))
        .on_key(keys)
        .attachments(s.files.clone())
        .on_remove(|s: &mut Demo, id: &str, _: &mut Tx| {
            s.log.push(format!("remove {id}"));
            s.files.retain(|f| f.id != id);
        })
        .leading(vec![el().key("lead").size(28.0, 28.0)])
        .trailing(vec![el().key("trail").size(28.0, 28.0)]);
    col().key("window").w_full().child(composer.build(s.t))
}

const WIN: (f32, f32) = (480.0, 480.0);

fn mount_with(state: Demo) -> Runtime<Demo> {
    let t = state.t;
    let mut rt = Runtime::new(state, view, WIN, Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

fn mount(t: Theme<'static>, text: &str) -> Runtime<Demo> {
    mount_with(demo(t, text))
}

fn press_with(rt: &mut Runtime<Demo>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.0);
}

fn press(rt: &mut Runtime<Demo>, key: Key) {
    press_with(rt, key, Mods::default());
}

fn type_text(rt: &mut Runtime<Demo>, text: &str) {
    for ch in text.chars() {
        press(rt, Key::Text(ch.to_string()));
    }
}

/// The field focused: a click in the text, which a press anywhere in the field focuses.
fn focus(rt: &mut Runtime<Demo>) {
    click(rt, "c-text");
    assert!(inside(rt, "c-text", "input").focused, "the field holds focus");
}

fn shift() -> Mods {
    Mods { shift: true, ..Mods::default() }
}

fn text_height(rt: &Runtime<Demo>) -> f32 {
    info(rt, "c-text").rect[3]
}

fn lines(n: usize) -> String {
    (0..n).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n")
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

#[test]
fn chat_composer_toolbar_runs_leading_room_trailing_and_mirrors_under_right_to_left() {
    assert_eq!(toolbar_order(false, vec!["+", "mode"], "room", vec!["mic", "send"]), ["+", "mode", "room", "mic", "send"]);
    assert_eq!(toolbar_order(true, vec!["+", "mode"], "room", vec!["mic", "send"]), ["send", "mic", "room", "mode", "+"]);
    assert_eq!(toolbar_order(false, Vec::new(), "room", vec!["send"]), ["room", "send"]);
    assert_eq!(toolbar_order(true, Vec::new(), "room", vec!["send"]), ["send", "room"]);
}

#[test]
fn chat_composer_blank_is_no_text_or_only_whitespace() {
    for (text, blank) in [("", true), ("   ", true), ("\n\t \n", true), ("a", false), ("  a  ", false), ("\n\nhi", false)] {
        assert_eq!(is_blank(&TextEdit::new(text)), blank, "{text:?}");
    }
}

#[test]
fn chat_composer_is_named_message_by_default_and_the_name_can_be_set() {
    let rt = mount(both()[0], "");
    let name = a11y(&rt, "input").and_then(|n| n.get("name").and_then(|v| v.as_str()).map(str::to_owned));
    assert_eq!(name.as_deref(), Some("Message"));
    fn named(s: &Demo, _: &mut Cx<Demo>) -> El {
        Composer::new("c", &s.edit).label("Prompt").placeholder("Ask anything").build(s.t)
    }
    let mut rt = Runtime::new(demo(both()[0], ""), named, WIN, Env::new(false, 2.0));
    rt.frame(0.0);
    let json = rt.accessibility_json().to_string();
    assert!(json.contains("\"Prompt\"") && !json.contains("\"Message\""), "{json}");
}

#[test]
fn chat_composer_typing_edits_the_apps_text() {
    for t in both() {
        let mut rt = mount(t, "");
        focus(&mut rt);
        type_text(&mut rt, "hello");
        assert_eq!(rt.state.edit.text, "hello");
        assert!(rt.state.log.is_empty(), "typing submits nothing: {:?}", rt.state.log);
    }
}

#[test]
fn chat_composer_enter_submits_the_text() {
    for t in both() {
        let mut rt = mount(t, "");
        focus(&mut rt);
        type_text(&mut rt, "hello");
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.log, ["submit hello"]);
    }
}

#[test]
fn chat_composer_shift_enter_breaks_the_line_and_submits_nothing() {
    let mut rt = mount(both()[0], "");
    focus(&mut rt);
    type_text(&mut rt, "a");
    press_with(&mut rt, Key::Enter, shift());
    type_text(&mut rt, "b");
    assert_eq!(rt.state.edit.text, "a\nb");
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
}

#[test]
fn chat_composer_blank_text_never_submits() {
    for text in ["", "   ", "\n \n"] {
        let mut rt = mount(both()[0], text);
        focus(&mut rt);
        press(&mut rt, Key::Enter);
        assert!(rt.state.log.is_empty(), "{text:?} submitted {:?}", rt.state.log);
    }
    let mut rt = mount(both()[0], "");
    focus(&mut rt);
    type_text(&mut rt, "x");
    press(&mut rt, Key::Backspace);
    press(&mut rt, Key::Enter);
    assert!(rt.state.log.is_empty(), "text typed away is blank again: {:?}", rt.state.log);
}

#[test]
fn chat_composer_enter_follows_keys_that_land_in_the_same_frame() {
    // Several keys in one frame: a fast typist, a paste then Enter.
    let key = |rt: &mut Runtime<Demo>, key| rt.key(KeyEvent { key, mods: Mods::default() });
    let mut rt = mount(both()[0], "");
    focus(&mut rt);
    key(&mut rt, Key::Text("x".into()));
    key(&mut rt, Key::Enter);
    rt.frame(0.0);
    assert_eq!(rt.state.log, ["submit x"], "typed in the same frame, so not blank");
    let mut rt = mount(both()[0], "x");
    focus(&mut rt);
    key(&mut rt, Key::Backspace);
    key(&mut rt, Key::Enter);
    rt.frame(0.0);
    assert!(rt.state.edit.text.is_empty() && rt.state.log.is_empty(), "emptied in the same frame, so blank: {:?}", rt.state.log);
}

// Rune queues events and the frame that follows runs them, so the tree an Enter finds is the
// one built before any of them. These tests change the app's text with no frame before the Enter.

#[test]
fn chat_composer_enter_reads_the_text_it_finds_not_the_text_the_view_was_built_with() {
    let mut rt = mount(both()[0], "");
    focus(&mut rt);
    rt.update(|s, _| s.edit.text.push_str("typed"));
    rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
    rt.frame(0.0);
    assert_eq!(rt.state.log, ["submit typed"], "text that landed since the last build still submits");
    let mut rt = mount(both()[0], "");
    focus(&mut rt);
    rt.paste("pasted".to_owned());
    rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
    rt.frame(0.0);
    assert_eq!(rt.state.log, ["submit pasted"], "a paste then Enter in one frame submits the paste");
}

#[test]
fn chat_composer_enter_after_the_text_went_blank_in_the_same_frame_submits_nothing() {
    let mut rt = mount(both()[0], "hello");
    focus(&mut rt);
    rt.update(|s, _| s.edit.text.clear());
    rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
    rt.frame(0.0);
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
}

#[test]
fn chat_composer_the_send_button_reads_the_text_it_finds_when_pressed() {
    let mut rt = mount(both()[0], "hi");
    rt.update(|s, _| s.edit = TextEdit::new(""));
    click(&mut rt, "c-submit");
    assert!(rt.state.log.is_empty(), "the text went blank before the press: {:?}", rt.state.log);
}

#[test]
fn chat_composer_enter_while_busy_still_submits_for_the_app_to_queue_or_steer() {
    let mut rt = mount_with(Demo { busy: true, ..demo(both()[0], "next") });
    focus(&mut rt);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, ["submit next"], "Enter is not Stop; blank text still submits nothing");
    let mut rt = mount_with(Demo { busy: true, ..demo(both()[0], "") });
    focus(&mut rt);
    press(&mut rt, Key::Enter);
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
}

#[test]
fn chat_composer_the_enter_of_an_input_method_composition_never_submits() {
    let mut rt = mount(both()[0], "x");
    focus(&mut rt);
    rt.ime(Ime::Preedit("か".into(), Some((0, 3)), Vec::new()));
    rt.frame(0.0);
    assert!(rt.state.edit.is_composing(), "the field is composing");
    press(&mut rt, Key::Enter);
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
    rt.ime(Ime::Commit("か".into()));
    rt.frame(0.0);
    assert!(!rt.state.edit.is_composing() && rt.state.edit.text.contains('か'));
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log.len(), 1, "the next Enter submits what was composed: {:?}", rt.state.log);
}

#[test]
fn chat_composer_the_text_grows_from_one_line_and_stops_at_the_cap() {
    for t in both() {
        let mut rt = mount(t, "");
        let one = text_height(&rt);
        let mut last = one;
        let mut heights = Vec::new();
        for n in [2, 3, 5] {
            rt.update(move |s, _| s.edit = TextEdit::new(lines(n)));
            for _ in 0..90 {
                rt.frame(1.0 / 60.0);
            }
            let h = text_height(&rt);
            assert!(h > last, "{n} lines are taller than fewer: {h} vs {last}");
            last = h;
            heights.push(h);
        }
        assert!(one > 0.0 && last < COMPOSER_MAX_H, "five lines still fit: {heights:?}");
        for n in [12, 40, 400] {
            rt.update(move |s, _| s.edit = TextEdit::new(lines(n)));
            for _ in 0..90 {
                rt.frame(1.0 / 60.0);
            }
            assert_eq!(text_height(&rt), COMPOSER_MAX_H, "{n} lines stop at the cap");
        }
    }
}

#[test]
fn chat_composer_past_the_cap_the_text_scrolls_inside_and_the_toolbar_stays_put() {
    let mut rt = mount(both()[0], "");
    rt.update(|s, _| s.edit = TextEdit::new(lines(12)));
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    let toolbar = info(&rt, "c-toolbar").rect;
    rt.update(|s, _| s.edit = TextEdit::new(lines(400)));
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("scroll") && e.scroll_axes[1]), "a vertical scroller holds the text");
    assert_eq!(info(&rt, "c-toolbar").rect, toolbar, "more text moves nothing below the cap");
}

#[test]
fn chat_composer_the_dock_is_a_raised_ten_point_box_inset_twelve_from_its_edges() {
    for t in both() {
        let rt = mount(t, "");
        let (dock, boxed) = (info(&rt, "c"), info(&rt, "c-box"));
        assert_eq!(boxed.rect[0] - dock.rect[0], DOCK_INSET);
        assert_eq!(dock.rect[0] + dock.rect[2] - (boxed.rect[0] + boxed.rect[2]), DOCK_INSET);
        assert_eq!(dock.rect[1] + dock.rect[3] - (boxed.rect[1] + boxed.rect[3]), DOCK_INSET, "the dock's bottom inset");
        assert_eq!(boxed.radius, RADIUS.xl);
        let fill = if t.dark() { t.k.c.layer_01 } else { t.k.c.bg_base };
        assert_eq!(boxed.fill, fill);
    }
}

#[test]
fn chat_composer_the_toolbar_holds_leading_then_trailing_then_the_submit_button() {
    for t in both() {
        let rt = mount(t, "x");
        let toolbar = info(&rt, "c-toolbar");
        assert_eq!(toolbar.rect[3], TOOLBAR_H);
        let x = |key: &str| inside(&rt, "c-toolbar", key).rect[0];
        assert!(x("lead") < x("trail") && x("trail") < x("c-submit"), "lead {} trail {} submit {}", x("lead"), x("trail"), x("c-submit"));
        let submit = info(&rt, "c-submit");
        assert_eq!(submit.rect[0] + submit.rect[2] + TOOLBAR_PX, toolbar.rect[0] + toolbar.rect[2], "the submit button ends the toolbar");
        assert!(info(&rt, "c-text").rect[1] + info(&rt, "c-text").rect[3] <= toolbar.rect[1], "the text is above the toolbar");
    }
}

#[test]
fn chat_composer_send_while_idle_stop_while_busy_each_named_once() {
    let mut rt = mount(both()[0], "hi");
    let b = info(&rt, "c-submit");
    assert_eq!((b.role, b.label.as_deref()), ("button", Some("Send")));
    rt.update(|s, _| s.busy = true);
    rt.frame(0.0);
    let b = info(&rt, "c-submit");
    assert_eq!((b.role, b.label.as_deref()), ("button", Some("Stop")));
}

#[test]
fn chat_composer_send_is_disabled_until_there_is_text_and_stop_never_is() {
    let mut rt = mount(both()[0], "");
    assert!(states(&rt, "c-submit").contains("disabled"), "nothing to send");
    click(&mut rt, "c-submit");
    assert!(rt.state.log.is_empty());
    rt.update(|s, _| s.edit = TextEdit::new("   "));
    rt.frame(0.0);
    assert!(states(&rt, "c-submit").contains("disabled"), "whitespace is nothing");
    rt.update(|s, _| s.edit = TextEdit::new("hi"));
    rt.frame(0.0);
    assert!(!states(&rt, "c-submit").contains("disabled"));
    rt.update(|s, _| {
        s.edit = TextEdit::new("");
        s.busy = true;
    });
    rt.frame(0.0);
    assert!(!states(&rt, "c-submit").contains("disabled"), "Stop is live with an empty field");
}

#[test]
fn chat_composer_the_buttons_run_submit_and_stop() {
    let mut rt = mount(both()[0], "hi");
    click(&mut rt, "c-submit");
    assert_eq!(rt.state.log, ["submit hi"], "Send is Enter's callback");
    rt.update(|s, _| s.busy = true);
    rt.frame(0.0);
    click(&mut rt, "c-submit");
    assert_eq!(rt.state.log, ["submit hi", "stop"]);
}

#[test]
fn chat_composer_escape_while_busy_stops_from_the_focused_field_only() {
    let mut rt = mount(both()[0], "");
    focus(&mut rt);
    press(&mut rt, Key::Escape);
    assert!(rt.state.log.is_empty(), "not busy: Escape is left alone");
    // Escape left the field (it blurs a field nothing else took Escape from): back into it.
    rt.update(|s, _| s.busy = true);
    rt.frame(0.0);
    focus(&mut rt);
    press_with(&mut rt, Key::Escape, shift());
    assert!(rt.state.log.is_empty(), "with a modifier it is not Stop");
    focus(&mut rt);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["stop"]);
    assert!(inside(&rt, "c-text", "input").focused, "the field keeps its focus: Escape was its Stop");
    rt.state.log.clear();
    click(&mut rt, "c-submit");
    assert_eq!(rt.state.log, ["stop"], "the button is the same Stop");
    rt.state.log.clear();
    press(&mut rt, Key::Escape);
    assert!(rt.state.log.is_empty(), "focus is on the button, not the field: {:?}", rt.state.log);
}

#[test]
fn chat_composer_a_held_escape_stops_once() {
    let mut rt = mount(both()[0], "");
    rt.update(|s, _| s.busy = true);
    rt.frame(0.0);
    focus(&mut rt);
    rt.repeat_key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    rt.frame(0.0);
    assert!(rt.state.log.is_empty(), "a repeat is not a press of its own: {:?}", rt.state.log);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["stop"]);
}

#[test]
fn chat_composer_escape_during_composition_cancels_it_and_does_not_stop() {
    let mut rt = mount(both()[0], "");
    rt.update(|s, _| s.busy = true);
    focus(&mut rt);
    rt.ime(Ime::Preedit("か".into(), Some((0, 3)), Vec::new()));
    rt.frame(0.0);
    press(&mut rt, Key::Escape);
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
}

#[test]
fn chat_composer_attachments_sit_above_the_text_and_each_can_be_removed_by_click() {
    let mut rt = mount_with(Demo {
        files: vec![Attachment::new("a", "notes.md", "Markdown"), Attachment::new("b", "shot.png", "PNG")],
        ..demo(both()[0], "")
    });
    let (chips, text) = (info(&rt, "c-chips"), info(&rt, "c-text"));
    assert!(chips.rect[1] + chips.rect[3] <= text.rect[1], "chips above the text");
    assert_eq!(info(&rt, "c-chips-chip-a-remove").label.as_deref(), Some("Remove notes.md"));
    click(&mut rt, "c-chips-chip-b-remove");
    assert_eq!(rt.state.log, ["remove b"]);
    assert!(has(&rt, "c-chips-chip-a") && !has(&rt, "c-chips-chip-b"));
}

#[test]
fn chat_composer_attachments_can_be_removed_from_the_keyboard() {
    let mut rt = mount_with(Demo { files: vec![Attachment::new("a", "notes.md", "Markdown")], ..demo(both()[0], "") });
    press(&mut rt, Key::Tab);
    assert!(info(&rt, "c-chips-chip-a-remove").focused, "the chip is the first Tab stop");
    press(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.log, ["remove a"]);
}

#[test]
fn chat_composer_with_no_attachments_there_is_no_chip_strip() {
    let rt = mount(both()[0], "");
    assert!(!has(&rt, "c-chips"));
}

#[test]
fn chat_composer_the_glyph_swap_rests_at_once_under_reduce_motion() {
    let mut rt = mount_with(Demo { reduced: true, ..demo(both()[0], "hi") });
    rt.set_system_reduced_motion(true);
    rt.update(|s, _| s.busy = true);
    rt.frame(0.0);
    assert!(has(&rt, "c-submit-stop-glyph") && !has(&rt, "c-submit-send-glyph"), "the square is in and the arrow gone at once");
    assert_eq!(info(&rt, "c-submit-stop-glyph").scale, 1.0);
}

#[test]
fn chat_composer_on_key_sees_the_fields_keys_and_untaken_ones_go_on_to_the_text_and_to_submit() {
    let mut rt = mount(both()[0], "");
    focus(&mut rt);
    type_text(&mut rt, "hi");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.edit.text, "hi", "nothing taken: typing edits as before");
    assert_eq!(rt.state.log, ["submit hi"], "an untaken Enter still submits");
    assert_eq!(rt.state.seen, [Key::Text("h".into()), Key::Text("i".into()), Key::Enter], "the handler is offered each key");
}

#[test]
fn chat_composer_on_key_taking_enter_does_not_submit_or_break_the_line() {
    for t in both() {
        let mut rt = mount_with(Demo { take: vec![Key::Enter], ..demo(t, "hello") });
        focus(&mut rt);
        press(&mut rt, Key::Enter);
        assert!(rt.state.log.is_empty(), "the app took Enter: {:?}", rt.state.log);
        assert_eq!(rt.state.edit.text, "hello", "and it typed nothing");
        assert_eq!(rt.state.seen, [Key::Enter]);
        rt.state.take.clear();
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.log, ["submit hello"], "released, Enter submits again");
    }
}

#[test]
fn chat_composer_on_key_runs_before_stop_so_a_taken_escape_does_not_stop() {
    let mut rt = mount_with(Demo { busy: true, take: vec![Key::Escape], ..demo(both()[0], "") });
    focus(&mut rt);
    press(&mut rt, Key::Escape);
    assert!(rt.state.log.is_empty(), "the app took Escape: {:?}", rt.state.log);
    assert!(inside(&rt, "c-text", "input").focused, "and the field keeps its focus");
    rt.state.take.clear();
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["stop"], "not taken, Escape stops as before");
}

#[test]
fn chat_composer_on_key_runs_first_whichever_order_it_and_on_stop_were_set() {
    fn first(s: &Demo, _: &mut Cx<Demo>) -> El {
        let composer = Composer::new("c", &s.edit)
            .on_key(keys)
            .on_edit(|s: &mut Demo| &mut s.edit)
            .busy(true)
            .on_stop(|s: &mut Demo, _: &mut Tx| s.log.push("stop".to_owned()));
        col().key("window").w_full().child(composer.build(s.t))
    }
    let mut rt = Runtime::new(Demo { take: vec![Key::Escape], ..demo(both()[0], "") }, first, WIN, Env::new(false, 2.0));
    rt.frame(0.0);
    focus(&mut rt);
    press(&mut rt, Key::Escape);
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
    assert_eq!(rt.state.seen, [Key::Escape]);
}

#[test]
fn chat_composer_on_key_taking_a_character_keeps_it_out_of_the_text() {
    let mut rt = mount_with(Demo { take: vec![Key::Text("x".into())], ..demo(both()[0], "") });
    focus(&mut rt);
    type_text(&mut rt, "axb");
    assert_eq!(rt.state.edit.text, "ab");
}

#[test]
fn chat_composer_on_key_never_sees_the_enter_or_escape_of_a_composition() {
    let mut rt = mount_with(Demo { busy: true, take: vec![Key::Enter, Key::Escape], ..demo(both()[0], "x") });
    focus(&mut rt);
    rt.ime(Ime::Preedit("か".into(), Some((0, 3)), Vec::new()));
    rt.frame(0.0);
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Escape);
    assert!(rt.state.seen.is_empty(), "the input method owns them: {:?}", rt.state.seen);
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
}
