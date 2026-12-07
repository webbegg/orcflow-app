use super::*;

#[test]
fn editor_view_each_state_says_its_one_line_and_text_says_none() {
    let mut doc = CodeDoc::new("main.rs");
    assert_eq!(message(&doc).as_deref(), Some("Loading…"));
    doc.set_binary("2.4 MB");
    assert_eq!(message(&doc).as_deref(), Some("A binary file (2.4 MB) is not shown"));
    doc.set_missing();
    assert_eq!(message(&doc).as_deref(), Some("main.rs was not found"));
    doc.set_failed("Could not read main.rs", "Permission denied");
    assert_eq!(message(&doc).as_deref(), Some("Could not read main.rs: Permission denied"));
    doc.set_text("fn main() {}");
    assert_eq!(message(&doc), None);
}

#[test]
fn editor_view_a_failed_read_is_one_sentence_whichever_half_the_app_gave() {
    for (what, why, want) in [
        ("Could not read a", "no access", "Could not read a: no access"),
        ("Could not read a", "", "Could not read a"),
        ("Could not read a", "  ", "Could not read a"),
        ("", "no access", "no access"),
        ("  Could not read a ", " no access ", "Could not read a: no access"),
        ("", "", ""),
    ] {
        assert_eq!(failed(what, why), want, "{what:?} {why:?}");
    }
}
