use super::*;
use rune::Ime;

/// `(text, caret, kind, range, query)` for a text that has a trigger at its caret.
type Case = (&'static str, usize, Kind, Range<usize>, &'static str);

fn found(text: &str, caret: usize) -> Option<(Kind, Range<usize>, String)> {
    trigger(text, caret).map(|t| (t.kind, t.range, t.query))
}

#[test]
fn chat_suggest_trigger_finds_a_mention_at_the_start_or_after_whitespace() {
    let cases: [Case; 10] = [
        ("@", 1, Kind::Mention, 0..1, ""),
        ("@src", 4, Kind::Mention, 0..4, "src"),
        ("look at @main.rs", 16, Kind::Mention, 8..16, "main.rs"),
        ("look at @", 9, Kind::Mention, 8..9, ""),
        ("a\n@b", 4, Kind::Mention, 2..4, "b"),
        ("a\t@b", 4, Kind::Mention, 2..4, "b"),
        ("x @a/b-c_d.e", 12, Kind::Mention, 2..12, "a/b-c_d.e"),
        ("@a@b", 4, Kind::Mention, 0..4, "a@b"),
        ("/review @fi", 11, Kind::Mention, 8..11, "fi"),
        ("see @/etc", 9, Kind::Mention, 4..9, "/etc"),
    ];
    for (text, caret, kind, range, query) in cases {
        assert_eq!(found(text, caret), Some((kind, range, query.to_owned())), "{text:?} at {caret}");
    }
}

#[test]
fn chat_suggest_trigger_finds_a_command_only_at_the_very_start() {
    let cases: [Case; 4] = [
        ("/", 1, Kind::Command, 0..1, ""),
        ("/cl", 3, Kind::Command, 0..3, "cl"),
        ("/clear", 6, Kind::Command, 0..6, "clear"),
        ("/a-b_c", 6, Kind::Command, 0..6, "a-b_c"),
    ];
    for (text, caret, kind, range, query) in cases {
        assert_eq!(found(text, caret), Some((kind, range, query.to_owned())), "{text:?} at {caret}");
    }
    for (text, caret) in [("hi /clear", 9), (" /clear", 7), ("a\n/clear", 8), ("x/y", 3), ("a /", 3)] {
        assert_eq!(found(text, caret), None, "{text:?} at {caret}");
    }
}

#[test]
fn chat_suggest_trigger_is_none_inside_a_word() {
    for (text, caret) in [("a@b", 3), ("a@", 2), ("mail me@x.io", 12), ("a/b", 3), ("x@", 2), ("é@é", 5)] {
        assert_eq!(found(text, caret), None, "{text:?} at {caret}");
    }
}

#[test]
fn chat_suggest_trigger_is_none_once_a_space_follows_the_name() {
    for (text, caret) in [("/clear ", 7), ("/clear arg", 10), ("/clear \n", 8), ("@a ", 3), ("@a b", 4), ("@ ", 2)] {
        assert_eq!(found(text, caret), None, "{text:?} at {caret}");
    }
    // After a space the next word can be a mention again.
    assert_eq!(found("/review @a", 10), Some((Kind::Mention, 8..10, "a".to_owned())));
}

#[test]
fn chat_suggest_trigger_needs_the_caret_at_the_end_of_the_run() {
    assert_eq!(found("@abc", 2), None, "inside the run");
    assert_eq!(found("@abc", 0), None, "before the sign");
    assert_eq!(found("/clear", 3), None);
    // Editing the name just before a space (or the end of a line) still counts.
    assert_eq!(found("@ab cd", 3), Some((Kind::Mention, 0..3, "ab".to_owned())));
    assert_eq!(found("/cl args", 3), Some((Kind::Command, 0..3, "cl".to_owned())));
    assert_eq!(found("@ab\ncd", 3), Some((Kind::Mention, 0..3, "ab".to_owned())));
}

#[test]
fn chat_suggest_trigger_ranges_stay_on_character_boundaries() {
    // "é" is 2 bytes, "日" 3, "🙂" 4.
    let text = "é @日本 🙂 @🙂x";
    let at = text.rfind('@').unwrap_or_default();
    assert_eq!(found(text, text.len()), Some((Kind::Mention, at..text.len(), "🙂x".to_owned())));
    let jp = text.find("@日本").unwrap_or_default();
    let end = jp + "@日本".len();
    assert_eq!(found(text, end), Some((Kind::Mention, jp..end, "日本".to_owned())));
    for caret in 0..=text.len() {
        if let Some(t) = trigger(text, caret) {
            assert!(text.is_char_boundary(t.range.start) && text.is_char_boundary(t.range.end), "{caret}");
            assert_eq!(t.range.end, caret);
            assert_eq!(&text[t.range.clone()][1..], t.query);
        }
    }
    // A caret inside a character, or past the end, has none.
    assert_eq!(found("@日", 2), None);
    assert_eq!(found("@日", 99), None);
    assert_eq!(found("", 0), None);
    assert_eq!(found("", 3), None);
}

#[test]
fn chat_suggest_trigger_of_an_edit_follows_its_caret_and_ignores_selections_and_composition() {
    let mut edit = TextEdit::new("hi @fo");
    assert_eq!(Trigger::of(&edit).map(|t| t.query), Some("fo".to_owned()), "a new edit's caret is at its end");
    edit.set_selection(3, 6);
    assert_eq!(Trigger::of(&edit), None, "a selection is not a word being typed");
    edit.set_caret(4);
    assert_eq!(Trigger::of(&edit), None, "inside the word");
    let mut composing = TextEdit::new("@");
    composing.set_caret(1);
    composing.ime(&Ime::Preedit("か".into(), Some((0, 3)), Vec::new()));
    assert!(composing.is_composing());
    assert_eq!(Trigger::of(&composing), None, "the input method owns the keys while it composes");
}

#[test]
fn chat_suggest_parse_slash_is_the_name_then_the_trimmed_arguments() {
    let cases = [
        ("/", Some(("", ""))),
        ("/new", Some(("new", ""))),
        ("/new arg", Some(("new", "arg"))),
        ("/new   spaced  out  ", Some(("new", "spaced  out"))),
        ("/model\tfast\n", Some(("model", "fast"))),
        ("/a\nb", Some(("a", "b"))),
        (" /new", None),
        ("new", None),
        ("", None),
        ("//x", Some(("/x", ""))),
        ("/日本 語", Some(("日本", "語"))),
    ];
    for (text, want) in cases {
        assert_eq!(parse_slash(text), want, "{text:?}");
    }
}

fn item(label: &str) -> Item {
    Item::new(label, label)
}

fn mention(text: &str, range: Range<usize>) -> Trigger {
    Trigger { kind: Kind::Mention, range, query: text.to_owned() }
}

#[test]
fn chat_suggest_apply_replaces_the_run_with_the_sign_label_and_a_space() {
    let at_end = trigger("look at @ma", 11).unwrap_or_else(|| panic!("a mention"));
    assert_eq!(apply("look at @ma", &at_end, &item("main.rs")), ("look at @main.rs ".to_owned(), 17));
    let command = trigger("/cl", 3).unwrap_or_else(|| panic!("a command"));
    assert_eq!(apply("/cl", &command, &item("clear")), ("/clear ".to_owned(), 7));
    let bare = trigger("@", 1).unwrap_or_else(|| panic!("a mention"));
    assert_eq!(apply("@", &bare, &item("a")), ("@a ".to_owned(), 3));
}

#[test]
fn chat_suggest_apply_in_the_middle_keeps_the_rest_and_reuses_the_space_after() {
    let t = trigger("see @ma and more", 7).unwrap_or_else(|| panic!("a mention"));
    assert_eq!(apply("see @ma and more", &t, &item("main.rs")), ("see @main.rs and more".to_owned(), 13));
    let on_line_end = trigger("see @ma\nnext", 7).unwrap_or_else(|| panic!("a mention"));
    assert_eq!(apply("see @ma\nnext", &on_line_end, &item("main.rs")), ("see @main.rs \nnext".to_owned(), 13));
    let command = trigger("/cl rest", 3).unwrap_or_else(|| panic!("a command"));
    assert_eq!(apply("/cl rest", &command, &item("clear")), ("/clear rest".to_owned(), 7));
}

#[test]
fn chat_suggest_apply_puts_the_caret_on_a_character_boundary_after_multibyte_text() {
    let text = "é @日";
    let t = trigger(text, text.len()).unwrap_or_else(|| panic!("a mention"));
    let (out, caret) = apply(text, &t, &item("日本語.md"));
    assert_eq!(out, "é @日本語.md ");
    assert_eq!(caret, out.len());
    assert!(out.is_char_boundary(caret));
}

#[test]
fn chat_suggest_apply_leaves_the_text_alone_for_a_range_that_is_not_in_it() {
    let reversed = Range { start: 5, end: 2 };
    for range in [0..9, reversed, 1..2] {
        let (out, caret) = apply("@日", &mention("x", range.clone()), &item("a"));
        assert_eq!((out.as_str(), caret), ("@日", "@日".len()), "{range:?}");
    }
}

#[test]
fn chat_suggest_apply_on_an_edit_matches_the_pure_apply_and_can_be_undone() {
    let cases = [("look at @ma", 11), ("see @ma and more", 7), ("/cl", 3), ("/cl rest", 3), ("é @日", 7), ("@", 1)];
    for (text, caret) in cases {
        let t = trigger(text, caret).unwrap_or_else(|| panic!("a trigger in {text:?}"));
        let picked = item("pick");
        let (want, want_caret) = apply(text, &t, &picked);
        let mut edit = TextEdit::new(text);
        edit.set_caret(caret);
        apply_edit(&mut edit, &t, &picked);
        assert_eq!((edit.text.as_str(), edit.range()), (want.as_str(), (want_caret, want_caret)), "{text:?}");
        edit.undo();
        assert_eq!(edit.text, text, "{text:?}: the pick is one edit the history can undo");
    }
    let mut edit = TextEdit::new("@日");
    apply_edit(&mut edit, &mention("x", 0..9), &item("a"));
    assert_eq!(edit.text, "@日", "a range outside the text does nothing");
}
