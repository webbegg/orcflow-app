use super::*;
use rune::{Cx, Env, Runtime, col};
use sleipnir_ui::elements::testing::{a11y, both, info};

#[test]
fn editor_status_caret_position_counts_lines_and_characters_from_one() {
    // (text, byte, (line, column)): the column counts characters, a tab is one, CRLF is one break.
    let table: &[(&str, usize, (usize, usize))] = &[
        // Empty text and a byte past it.
        ("", 0, (1, 1)),
        ("", 5, (1, 1)),
        // One line: the start, the middle, the end, past the end.
        ("abc", 0, (1, 1)),
        ("abc", 2, (1, 3)),
        ("abc", 3, (1, 4)),
        ("abc", 99, (1, 4)),
        // Lf breaks: the end of a line and the start of the next are different places.
        ("ab\ncd", 2, (1, 3)),
        ("ab\ncd", 3, (2, 1)),
        ("ab\ncd", 5, (2, 3)),
        // A final line without a newline, and a text that ends with one.
        ("a\nbc", 4, (2, 3)),
        ("a\n", 2, (2, 1)),
        ("a\n\n", 3, (3, 1)),
        ("a\n", 1, (1, 2)),
        // Empty lines.
        ("\n\n", 0, (1, 1)),
        ("\n\n", 1, (2, 1)),
        ("\n\n", 2, (3, 1)),
        // CRLF is one break; between its \r and \n is still the end of the line.
        ("ab\r\ncd", 2, (1, 3)),
        ("ab\r\ncd", 3, (1, 3)),
        ("ab\r\ncd", 4, (2, 1)),
        ("ab\r\ncd", 6, (2, 3)),
        ("\r\n\r\nx", 4, (3, 1)),
        // A lone \r is a character, not a break.
        ("a\rb", 3, (1, 4)),
        // A tab is one column.
        ("\tx", 1, (1, 2)),
        ("\t\tx", 2, (1, 3)),
        // Multibyte: é is 2 bytes, 😀 is 4; the columns count characters.
        ("é😀x", 0, (1, 1)),
        ("é😀x", 2, (1, 2)),
        ("é😀x", 6, (1, 3)),
        ("é😀x", 7, (1, 4)),
        ("x\né!", 4, (2, 2)),
        // A byte inside a character is the start of that character.
        ("é😀x", 1, (1, 1)),
        ("é😀x", 3, (1, 2)),
        ("é😀x", 5, (1, 2)),
        // A combining mark is a character of its own.
        ("e\u{301}x", 3, (1, 3)),
    ];
    for &(text, byte, want) in table {
        assert_eq!(caret_position(text, byte), want, "{text:?} at {byte}");
    }
}

#[test]
fn editor_status_line_ending_is_the_first_break_and_none_is_lf() {
    let table: &[(&str, LineEnding)] = &[
        ("", LineEnding::Lf),
        ("no break", LineEnding::Lf),
        ("a\nb", LineEnding::Lf),
        ("a\r\nb", LineEnding::Crlf),
        ("\r\n", LineEnding::Crlf),
        ("\n", LineEnding::Lf),
        // The first break wins.
        ("a\nb\r\nc", LineEnding::Lf),
        ("a\r\nb\nc", LineEnding::Crlf),
        // A lone \r is no break.
        ("a\rb", LineEnding::Lf),
        ("a\rb\r\nc", LineEnding::Crlf),
        ("é\r\nx", LineEnding::Crlf),
    ];
    for &(text, want) in table {
        assert_eq!(line_ending(text), want, "{text:?}");
    }
    assert_eq!(LineEnding::default(), LineEnding::Lf);
}

/// The window's state: the theme, how the line is configured and which way the locale reads.
struct Demo {
    t: Theme<'static>,
    line: fn(&Demo) -> StatusLine,
    rtl: bool,
    edit: TextEdit,
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    col().w(420.0).child((s.line)(s).build_in(s.t, s.rtl))
}

fn mount_with(t: Theme<'static>, rtl: bool, line: fn(&Demo) -> StatusLine, text: &str) -> Runtime<Demo> {
    let mut rt = Runtime::new(Demo { t, line, rtl, edit: TextEdit::new(text) }, view, (480.0, 120.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

fn full(_: &Demo) -> StatusLine {
    StatusLine::new("s").position(12, 4).language(Some("Rust")).indent(Indent::Spaces, 4).ending(LineEnding::Lf)
}

fn words(rt: &Runtime<Demo>, part: &str) -> String {
    info(rt, &format!("s-{part}")).text.unwrap_or_default()
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

#[test]
fn editor_status_reads_position_language_indent_and_ending() {
    for t in both() {
        let rt = mount_with(t, false, full, "");
        assert_eq!(words(&rt, "position"), "Ln 12, Col 4");
        assert_eq!(words(&rt, "language"), "Rust");
        assert_eq!(words(&rt, "indent"), "Spaces: 4");
        assert_eq!(words(&rt, "ending"), "LF");
        assert_eq!(info(&rt, "s-sep-0").text.as_deref(), Some("·"));
        let value = a11y(&rt, "s").and_then(|n| n.get("value").and_then(|v| v.as_str()).map(str::to_owned));
        assert_eq!(value.as_deref(), Some("Ln 12, Col 4 · Rust · Spaces: 4 · LF"));
    }
}

#[test]
fn editor_status_names_the_other_choices() {
    let rt = mount_with(both()[0], false, |_| StatusLine::new("s").language(Some("Go")).indent(Indent::Tabs, 8).ending(LineEnding::Crlf), "");
    assert_eq!((words(&rt, "indent").as_str(), words(&rt, "ending").as_str()), ("Tab size: 8", "CRLF"));
    // No language reads Plain text; indentation and ending are left out until asked for.
    let bare = mount_with(both()[0], false, |_| StatusLine::new("s"), "");
    assert_eq!(words(&bare, "position"), "Ln 1, Col 1");
    assert_eq!(words(&bare, "language"), "Plain text");
    assert!(!has(&bare, "s-indent") && !has(&bare, "s-ending"));
    assert!(has(&bare, "s-sep-0") && !has(&bare, "s-sep-1"), "one dot between two parts");
    let none = mount_with(both()[0], false, |_| StatusLine::new("s").language(None), "");
    assert_eq!(words(&none, "language"), "Plain text");
}

#[test]
fn editor_status_of_reads_the_caret_and_the_line_ending_from_the_text() {
    let of = |s: &Demo| StatusLine::of("s", &s.edit);
    let mut edit = TextEdit::new("ab\r\ncdé\n");
    edit.set_caret(8);
    let mut rt = mount_with(both()[0], false, |_| StatusLine::new("s"), "");
    rt.update(|s, _| s.edit = edit.clone());
    rt.state.line = of;
    rt.frame(0.0);
    assert_eq!(words(&rt, "position"), "Ln 2, Col 4", "after the é of the second line");
    assert_eq!(words(&rt, "ending"), "CRLF");
    rt.update(|s, _| s.edit.set_caret(0));
    rt.frame(0.0);
    assert_eq!(words(&rt, "position"), "Ln 1, Col 1", "it follows the caret");
    rt.update(|s, _| s.edit = TextEdit::new("x\ny"));
    rt.frame(0.0);
    assert_eq!(words(&rt, "ending"), "LF");
}

#[test]
fn editor_status_is_a_status_named_editor_status_and_faint() {
    for t in both() {
        let rt = mount_with(t, false, full, "");
        let row = info(&rt, "s");
        assert_eq!((row.role, row.label.as_deref()), ("status", Some("Editor status")));
        for part in ["position", "language", "indent", "ending"] {
            let el = info(&rt, &format!("s-{part}"));
            assert_eq!(el.text_color, Some(t.faint()), "{part} in the faint ink");
            assert_eq!(el.text_style.map(|s| s.size), Some(t.font(TextRole::Meta).size), "{part} at the meta size");
        }
        let json = rt.accessibility_json().to_string();
        assert_eq!(json.matches("Editor status").count(), 1, "named once: {json}");
    }
}

#[test]
fn editor_status_order_mirrors_under_a_right_to_left_locale() {
    for t in both() {
        let x = |rt: &Runtime<Demo>, part: &str| info(rt, &format!("s-{part}")).rect[0];
        let ltr = mount_with(t, false, full, "");
        assert!(x(&ltr, "position") < x(&ltr, "language") && x(&ltr, "language") < x(&ltr, "indent") && x(&ltr, "indent") < x(&ltr, "ending"));
        let rtl = mount_with(t, true, full, "");
        assert!(x(&rtl, "position") > x(&rtl, "language") && x(&rtl, "language") > x(&rtl, "indent") && x(&rtl, "indent") > x(&rtl, "ending"));
        let right = info(&rtl, "s").rect[0] + info(&rtl, "s").rect[2];
        let end = info(&rtl, "s-position");
        assert!((right - (end.rect[0] + end.rect[2])).abs() < 1.0, "the position stands at the right edge");
    }
}

#[test]
fn editor_status_rests_under_reduce_motion() {
    let mut rt = mount_with(both()[0], false, full, "");
    assert!(!rt.frame(0.0) && !rt.live_pending(), "a status line asks for no frames");
}
