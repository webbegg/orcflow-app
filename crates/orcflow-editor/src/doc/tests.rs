use super::*;

const RUST: &str = "fn main() {\n    let x = 1;\n}\n";

#[test]
fn editor_doc_starts_loading_and_each_content_replaces_the_last() {
    let mut d = CodeDoc::new("main.rs");
    assert_eq!((d.content(), d.is_text(), d.line_count()), (&Content::Loading, false, 0));
    d.set_text(RUST);
    assert_eq!((d.content(), d.is_text(), d.line_count()), (&Content::Text, true, 4));
    d.set_binary("2.4 MB");
    assert_eq!((d.content(), d.is_text(), d.text()), (&Content::Binary { size: "2.4 MB".into() }, false, ""));
    d.set_missing();
    assert_eq!(d.content(), &Content::Missing);
    d.set_failed("Could not read main.rs", "Permission denied");
    assert_eq!(d.content(), &Content::Failed { what: "Could not read main.rs".into(), why: "Permission denied".into() });
    d.set_loading();
    assert_eq!(d.content(), &Content::Loading);
    d.set_text("a");
    assert_eq!(d.line_count(), 1);
    assert_eq!(d.name(), "main.rs");
}

#[test]
fn editor_doc_knows_its_lines_digits_and_widest_line() {
    let d = CodeDoc::with_text("a.txt", "ab\r\n\tc\nlast");
    assert_eq!((d.line_count(), d.digits(), d.columns()), (3, 3, 5));
    assert_eq!((d.line(1), d.line(2), d.line(3), d.line(4), d.line(0)), (Some("ab"), Some("\tc"), Some("last"), None, None));
    assert_eq!((d.line_range(1), d.line_range(3)), (Some((0, 2)), Some((7, 11))));
    let big = CodeDoc::with_text("a.txt", &"x\n".repeat(1_500));
    assert_eq!((big.line_count(), big.digits()), (1_501, 4));
    let none = CodeDoc::new("a.txt");
    assert_eq!((none.line_count(), none.digits(), none.columns(), none.line(1)), (0, 3, 0, None));
}

#[test]
fn editor_doc_the_language_comes_from_the_name_unless_told() {
    assert_eq!(CodeDoc::new("src/main.rs").language(), Some("rust"));
    assert_eq!(CodeDoc::new("notes.txt").language(), None);
    assert_eq!(CodeDoc::new("view.odin").language(), Some("auto"), "other code, generic colours");
    let mut d = CodeDoc::with_text("main.rs", "a");
    let before = d.version();
    d.set_language(None);
    assert_eq!(d.language(), None);
    assert_ne!(d.version(), before, "colour is made again for a new language");
    let kept = d.version();
    d.set_language(None);
    assert_eq!(d.version(), kept, "the same language changes nothing");
}

#[test]
fn editor_doc_a_new_language_colours_bands_already_made_again_and_clones_keep_theirs() {
    let mut d = CodeDoc::with_text("main.rs", RUST);
    let coloured = |d: &CodeDoc| d.band(0).is_some_and(|b| (1..=d.line_count()).any(|n| !b.line(n).is_empty()));
    assert!(coloured(&d), "Rust is coloured");
    let rust = d.clone();
    d.set_language(None);
    assert!(!coloured(&d), "plain once told: the band made for Rust is not reused");
    assert!(coloured(&rust), "a clone that is still Rust keeps its colour");
    d.set_language(Some("rust"));
    assert!(coloured(&d), "and back");
}

#[test]
fn editor_doc_the_version_changes_with_the_text_and_clones_share_it() {
    let mut d = CodeDoc::with_text("main.rs", RUST);
    let v = d.version();
    let snapshot = d.clone();
    assert_eq!(snapshot.version(), v, "a clone is the same text");
    d.set_wrap(true);
    d.set_selection(Some(LineRange::line(2)));
    d.set_cursor(3);
    assert_eq!(d.version(), v, "wrap, selection and cursor are not the text");
    d.set_text(RUST);
    assert_ne!(d.version(), v, "the same words again are a new text: the lines must be drawn again");
    assert_ne!(CodeDoc::with_text("a", "x").version(), CodeDoc::with_text("a", "x").version(), "unique across docs");
}

#[test]
fn editor_doc_bands_are_coloured_once_per_version_and_kept() {
    let d = CodeDoc::with_text("main.rs", &RUST.repeat(100));
    let first = d.band(0).expect("a text has bands");
    assert!(Rc::ptr_eq(&first, &d.band(0).expect("kept")), "asked again, the same colour");
    assert!(Rc::ptr_eq(&first, &d.clone().band(0).expect("shared")), "a clone shares the cache");
    assert!(!first.line(1).is_empty(), "rust is coloured");
    let mut e = d.clone();
    e.set_text(RUST);
    assert!(!Rc::ptr_eq(&first, &e.band(0).expect("new")), "a new text colours afresh");
    assert!(CodeDoc::new("main.rs").band(0).is_none(), "no text, no bands");
}

#[test]
fn editor_doc_keeps_only_a_few_coloured_bands() {
    let d = CodeDoc::with_text("main.rs", &"let x = 1;\n".repeat(BAND_LINES * (band::KEPT_BANDS + 8)));
    for b in 0..band::KEPT_BANDS + 8 {
        assert!(d.band(b).is_some());
    }
    let kept = d.body.as_ref().map_or(0, |b| b.bands.borrow().len());
    assert!(kept <= band::KEPT_BANDS, "{kept} kept");
}

#[test]
fn editor_doc_new_text_keeps_the_selection_and_cursor_inside_it() {
    let mut d = CodeDoc::with_text("a.txt", &"x\n".repeat(50));
    d.set_selection(Some(LineRange { start: 10, end: 20 }));
    d.set_cursor(30);
    d.set_text(&"x\n".repeat(40));
    assert_eq!((d.selection(), d.cursor()), (Some(LineRange { start: 10, end: 20 }), 30), "a reload leaves them");
    d.set_text("a\nb\nc");
    assert_eq!((d.selection(), d.cursor()), (None, 3), "a selection past the end goes, the cursor stops at the last line");
    d.set_binary("1 KB");
    assert_eq!((d.selection(), d.cursor()), (None, 1), "no text, no selection");
}

#[test]
fn editor_doc_wrap_is_a_setting_the_heights_forget() {
    let mut d = CodeDoc::with_text("a.txt", "a");
    assert!(!d.wrap());
    d.heights.borrow_mut().insert(1, 72.0);
    d.set_wrap(false);
    assert_eq!(d.heights.borrow().len(), 1, "no change, nothing forgotten");
    d.set_wrap(true);
    assert!(d.wrap() && d.heights.borrow().is_empty(), "wrapped rows are laid out again");
    d.heights.borrow_mut().insert(1, 72.0);
    d.set_text("b");
    assert!(d.heights.borrow().is_empty(), "so is a new text");
}

#[test]
fn editor_doc_sight_comes_from_where_the_scroll_was_last_laid_out() {
    let doc = CodeDoc::with_text("n.txt", &(1..=100).map(|i| i.to_string()).collect::<Vec<_>>().join("\n"));
    assert_eq!(doc.first_in_sight(), None, "before a layout");
    assert!(doc.in_sight(50), "not known: in sight");
    doc.seen().set([10.0 * LINE_H, 5.0 * LINE_H]);
    assert_eq!(doc.first_in_sight(), Some(11));
    assert!(doc.in_sight(11) && doc.in_sight(15), "the five lines in sight");
    assert!(!doc.in_sight(10) && !doc.in_sight(16), "and not the ones beside them");
    doc.seen().set([10.5 * LINE_H, 5.0 * LINE_H]);
    assert_eq!(doc.first_in_sight(), Some(12), "a row half scrolled away: the next is the first wholly in sight");
    assert!(!doc.in_sight(11), "the half row is not");
    doc.seen().set([10.5 * LINE_H, 0.5 * LINE_H]);
    assert_eq!(doc.first_in_sight(), Some(11), "shorter than a line: the one partly in sight");
    assert!(!doc.in_sight(11));
    doc.seen().set([500.0 * LINE_H, 5.0 * LINE_H]);
    assert_eq!(doc.first_in_sight(), Some(100), "past the end: the last line");

    let view = doc.clone();
    view.seen().set([0.0, 5.0 * LINE_H]);
    assert_eq!(doc.first_in_sight(), Some(1), "the view sets it through the clone it holds");
    let mut wrapped = doc.clone();
    wrapped.set_wrap(true);
    assert_eq!(wrapped.first_in_sight(), None, "wrapped rows vary in height: not known");
    assert!(wrapped.in_sight(1));
}

#[test]
fn editor_doc_scroll_top_keeps_a_few_rows_above_the_line() {
    for (line, count, want) in
        [(1, 100, 0.0), (3, 100, 0.0), (4, 100, 0.0), (5, 100, 24.0), (50, 100, 46.0 * 24.0), (500, 100, 96.0 * 24.0), (0, 100, 0.0), (9, 0, 0.0)]
    {
        assert_eq!(scroll_top(line, count), want, "line {line} of {count}");
    }
}
