use super::*;
use crate::look::LINE_H;
use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, col};
use sleipnir_ui::elements::testing::{a11y, both, click, info, inside};
use sleipnir_ui::foundations::TextRole;

const SOURCE: &str = "fn main() {\n    let x = (1, 2);\n}\n";

/// The window's state: the theme, the text, how the editor is set and what its callbacks did.
struct Demo {
    t: Theme<'static>,
    edit: TextEdit,
    set: fn(Editor) -> Editor,
    log: Vec<String>,
    /// The keys the app's `on_key` handler takes.
    take: Vec<Key>,
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let editor = Editor::new("ed", &s.edit)
        .on_edit(|s: &mut Demo| &mut s.edit)
        .on_change(|s: &mut Demo, _: &mut Tx| s.log.push(format!("change {}", s.edit.text.len())))
        .on_key(|s: &mut Demo, ev: &KeyEvent, _: &mut Tx| s.take.contains(&ev.key));
    col().key("window").w_full().child((s.set)(editor).build(s.t))
}

const WIN: (f32, f32) = (640.0, 480.0);

fn mount_with(t: Theme<'static>, text: &str, set: fn(Editor) -> Editor) -> Runtime<Demo> {
    let mut rt = Runtime::new(Demo { t, edit: TextEdit::new(text), set, log: Vec::new(), take: Vec::new() }, view, WIN, Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

fn mount(t: Theme<'static>, text: &str) -> Runtime<Demo> {
    mount_with(t, text, |e| e)
}

fn press(rt: &mut Runtime<Demo>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    rt.frame(0.0);
}

fn type_text(rt: &mut Runtime<Demo>, text: &str) {
    for ch in text.chars() {
        press(rt, Key::Text(ch.to_string()));
    }
}

/// The field focused: a click in it.
fn focus(rt: &mut Runtime<Demo>) {
    click(rt, "ed");
    assert!(inside(rt, "ed", "input").focused, "the field holds focus");
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn name_of(rt: &Runtime<Demo>) -> Option<String> {
    a11y(rt, "input").and_then(|n| n.get("name").and_then(|v| v.as_str()).map(str::to_owned))
}

#[test]
fn editor_editor_is_named_code_editor_by_default_and_the_name_can_be_set() {
    for t in both() {
        let rt = mount(t, SOURCE);
        assert_eq!(name_of(&rt).as_deref(), Some("Code editor"));
        let json = rt.accessibility_json().to_string();
        assert_eq!(json.matches("Code editor").count(), 1, "named once: {json}");
    }
    let rt = mount_with(both()[0], SOURCE, |e| e.label("main.rs"));
    assert_eq!(name_of(&rt).as_deref(), Some("main.rs"));
    assert!(!rt.accessibility_json().to_string().contains("Code editor"));
}

#[test]
fn editor_editor_is_keyed_and_holds_the_text() {
    for t in both() {
        let rt = mount(t, SOURCE);
        assert!(has(&rt, "ed"));
        assert_eq!(inside(&rt, "ed", "input").role, "textbox");
        assert!(a11y(&rt, "input").is_some_and(|n| n.to_string().contains("fn main")), "the text is in the field");
    }
}

#[test]
fn editor_editor_typing_edits_the_apps_text() {
    for t in both() {
        let mut rt = mount(t, "");
        focus(&mut rt);
        type_text(&mut rt, "let x");
        assert_eq!(rt.state.edit.text, "let x");
        assert_eq!(rt.state.log.last().map(String::as_str), Some("change 5"), "on_change ran after the last edit: {:?}", rt.state.log);
        press(&mut rt, Key::Backspace);
        assert_eq!(rt.state.edit.text, "let ");
    }
}

#[test]
fn editor_editor_read_only_refuses_edits_but_keeps_focus_and_selection() {
    for t in both() {
        let mut rt = mount_with(t, SOURCE, |e| e.read_only(true));
        focus(&mut rt);
        type_text(&mut rt, "zz");
        press(&mut rt, Key::Backspace);
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Tab);
        assert_eq!(rt.state.edit.text, SOURCE, "no edit got in");
        assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
    }
}

#[test]
fn editor_editor_shows_line_numbers_the_active_line_and_can_hide_them() {
    for t in both() {
        let rt = mount(t, SOURCE);
        for part in ["gutter", "gutter-numbers", "gutter-active-line", "active-line"] {
            assert!(has(&rt, part), "{part} by default");
        }
    }
    let rt = mount_with(both()[0], SOURCE, |e| e.line_numbers(false).active_line(false));
    for part in ["gutter", "gutter-numbers", "active-line"] {
        assert!(!has(&rt, part), "{part} off");
    }
}

#[test]
fn editor_editor_draws_in_our_code_face_on_rows_of_a_line() {
    for t in both() {
        let rt = mount(t, SOURCE);
        let face = info(&rt, "input").text_style.expect("the field has a style");
        let ours = t.font(TextRole::Code);
        assert_eq!(face.size, ours.size, "our font size");
        assert_eq!(face.line_height, LINE_H, "rows of LINE_H");
    }
}

#[test]
fn editor_editor_the_height_is_rows_or_a_fixed_height() {
    let rows = |rt: &Runtime<Demo>| info(rt, "ed").rect[3];
    let few = mount_with(both()[0], "", |e| e.rows(3));
    let many = mount_with(both()[0], "", |e| e.rows(9));
    assert!((rows(&many) - rows(&few) - 6.0 * LINE_H).abs() < 1.0, "six more rows, six more lines: {} vs {}", rows(&many), rows(&few));
    let fixed = mount_with(both()[0], &"line\n".repeat(200), |e| e.height(180.0));
    assert!((rows(&fixed) - 180.0).abs() < 1.0, "a fixed height holds however long the text: {}", rows(&fixed));
}

#[test]
fn editor_editor_indent_sets_what_tab_inserts() {
    let tab = |set: fn(Editor) -> Editor| {
        let mut rt = mount_with(both()[0], "", set);
        focus(&mut rt);
        press(&mut rt, Key::Tab);
        rt.state.edit.text.clone()
    };
    assert_eq!(tab(|e| e), "    ", "four spaces by default");
    assert_eq!(tab(|e| e.tab_width(2)), "  ");
    assert_eq!(tab(|e| e.indent(IndentStyle::Tabs)), "\t");
    assert_eq!(tab(|e| e.indent(IndentStyle::Spaces(8))), "        ");
}

#[test]
fn editor_editor_on_key_takes_a_key_before_the_editor_does() {
    let mut rt = mount(both()[0], "");
    focus(&mut rt);
    rt.state.take = vec![Key::Text("q".into())];
    type_text(&mut rt, "aqb");
    assert_eq!(rt.state.edit.text, "ab", "the app took the q");
}

#[test]
fn editor_editor_wrap_and_matches_and_a_language_build_and_leave_the_text_alone() {
    for t in both() {
        let mut rt = mount_with(t, SOURCE, |e| e.wrap(true).language("rust").matches([3..7, 20..21], Some(1)));
        for _ in 0..3 {
            rt.frame(0.0);
        }
        assert!(has(&rt, "ed") && !has(&rt, "scroll-x"), "wrapped: no sideways scroll");
        assert_eq!(rt.state.edit.text, SOURCE);
        let unwrapped = mount(t, SOURCE);
        assert!(has(&unwrapped, "scroll-x"), "unwrapped scrolls sideways");
    }
}

#[test]
fn editor_editor_keeps_a_finds_matches_without_a_copy() {
    let shared: std::rc::Rc<[Range<usize>]> = vec![0..2, 4..6].into();
    let editor = Editor::new("ed", &TextEdit::new(SOURCE)).matches(shared.clone(), None);
    assert!(std::rc::Rc::ptr_eq(&editor.matches, &shared));
}

#[test]
fn editor_editor_matches_paint_a_ground_the_active_one_stronger_and_skip_bad_ranges() {
    for t in both() {
        let look = CodeLook::new(t);
        let text = "aé b";
        // `é` is bytes 1..3: a range cutting it, an empty one and one past the end paint nothing.
        let spans = match_spans(text, &[0..1, 1..2, 2..2, 3..4, 3..9, Range { start: 4, end: 3 }], Some(3), &look);
        let painted: Vec<_> = spans.iter().map(|s| (s.start, s.end, s.bg)).collect();
        assert_eq!(
            painted,
            [(0, 1, Some(look.found)), (3, 4, Some(look.found_active))],
            "the cut, empty, past-the-end and backwards ranges are left out (the active index counts them)"
        );
        let spans = match_spans(text, &[0..1, 3..4], Some(1), &look);
        assert_eq!(spans[0].bg, Some(look.found));
        assert_eq!(spans[1].bg, Some(look.found_active), "the active match is stronger");
        assert_ne!(look.found, look.found_active);
        assert!(match_spans(text, &[], None, &look).is_empty());
    }
}

#[test]
fn editor_editor_rests_under_reduce_motion() {
    for t in both() {
        let mut rt = mount_with(t, SOURCE, |e| e.language("rust"));
        rt.set_system_reduced_motion(true);
        rt.frame(0.0);
        assert!(!rt.frame(1.0 / 60.0) && !rt.has_pending_input() && !rt.live_pending(), "an unfocused editor asks for no frames");
        focus(&mut rt);
        type_text(&mut rt, "x");
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        assert!(!rt.frame(1.0 / 60.0) && !rt.live_pending(), "and a focused one comes to rest too");
    }
}
