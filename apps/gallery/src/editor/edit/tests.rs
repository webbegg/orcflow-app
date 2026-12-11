use super::*;
use crate::DEF;
use rune::{Key, Mods, Runtime};
use sleipnir_shell::testing::{click, press, runtime_for, shown, type_text};
use sleipnir_shell::views;

/// Enough frames for the page's rows to lay out.
const SETTLE: usize = 90;
const FRAME: f64 = 1.0 / 60.0;

fn opened() -> Runtime<App> {
    let mut rt = runtime_for(App::new(&DEF), true);
    rt.update(|s, _| views::open(s, "editor-editor"));
    for _ in 0..SETTLE {
        rt.frame(FRAME);
    }
    rt
}

fn state_of(rt: &Runtime<App>) -> &EditState {
    rt.state.kernel.slots.try_get(&EDIT).expect("the first focus filled the slot")
}

fn words(rt: &Runtime<App>, key: &str) -> Option<String> {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).and_then(|e| e.text)
}

fn position(rt: &Runtime<App>) -> Option<String> {
    words(rt, "edit-status-position")
}

/// The caret moved to the top of the file, with the field focused.
fn focus_at_top(rt: &mut Runtime<App>) {
    click(rt, "edit-editor");
    rt.update(|s, _| state(s).file.set_caret(0));
    rt.frame(FRAME);
}

#[test]
fn gallery_editor_edit_rests_on_the_file_with_its_status_line_and_the_snippet() {
    let rt = opened();
    for key in
        ["edit-editor", "edit-status", "edit-status-position", "edit-status-language", "edit-status-indent", "edit-status-ending", "edit-small"]
    {
        assert!(shown(&rt, key), "{key} on the page");
    }
    assert!(FILE.lines().count() >= 36, "a file of about forty lines");
    assert_eq!(position(&rt).as_deref(), Some("Ln 1, Col 1"));
    assert_eq!(words(&rt, "edit-status-language").as_deref(), Some("Rust"));
    assert_eq!(words(&rt, "edit-status-indent").as_deref(), Some("Spaces: 4"));
    assert_eq!(words(&rt, "edit-status-ending").as_deref(), Some("LF"));
    assert!(rt.state.kernel.slots.try_get(&EDIT).is_none_or(|st| st.file.text == FILE), "nothing edited at rest");
}

#[test]
fn gallery_editor_edit_names_each_editor_and_the_status() {
    let rt = opened();
    let json = rt.accessibility_json().to_string();
    for name in ["Inventory source", "Read-only snippet", "Editor status"] {
        assert_eq!(json.matches(name).count(), 1, "{name} named once: {json}");
    }
}

#[test]
fn gallery_editor_edit_typing_edits_the_file_and_the_status_line_follows_the_caret() {
    let mut rt = opened();
    focus_at_top(&mut rt);
    type_text(&mut rt, "xy");
    assert!(state_of(&rt).file.text.starts_with("xy//! A small"), "typed at the top");
    assert_eq!(position(&rt).as_deref(), Some("Ln 1, Col 3"));
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(position(&rt).as_deref(), Some("Ln 2, Col 1"), "a new line");
    press(&mut rt, Key::Backspace, Mods::default());
    assert_eq!(position(&rt).as_deref(), Some("Ln 1, Col 3"), "and back");
}

#[test]
fn gallery_editor_edit_the_status_line_shows_a_crlf_file() {
    let mut rt = opened();
    rt.update(|s, _| state(s).file = TextEdit::new("a\r\nb\r\n"));
    rt.frame(FRAME);
    assert_eq!(words(&rt, "edit-status-ending").as_deref(), Some("CRLF"));
}

#[test]
fn gallery_editor_edit_the_snippet_refuses_edits() {
    let mut rt = opened();
    click(&mut rt, "edit-small");
    type_text(&mut rt, "zz");
    press(&mut rt, Key::Backspace, Mods::default());
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(state_of(&rt).snippet.text, SNIPPET, "no edit got in");
    assert_eq!(state_of(&rt).file.text, FILE, "and the file was not touched");
}

#[test]
fn gallery_editor_edit_at_rest_asks_for_no_frames() {
    let mut rt = opened();
    rt.set_system_reduced_motion(true);
    let rests = (0..SETTLE).any(|_| !rt.frame(FRAME) && !rt.has_pending_input() && !rt.live_pending() && rt.wake_deadline().is_none());
    assert!(rests, "no frame, input or wake left under Reduce Motion");
}
