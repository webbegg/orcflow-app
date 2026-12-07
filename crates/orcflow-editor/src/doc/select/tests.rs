use super::*;

fn doc(lines: usize) -> CodeDoc {
    CodeDoc::with_text("a.txt", &(1..=lines).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n"))
}

fn sel(d: &CodeDoc) -> Option<(u32, u32)> {
    d.selection().map(|s| (s.start, s.end))
}

#[test]
fn editor_doc_line_range_reads_either_way_round() {
    for (r, ordered, len) in [((3, 5), (3, 5), 3), ((5, 3), (3, 5), 3), ((4, 4), (4, 4), 1)] {
        let r = LineRange { start: r.0, end: r.1 };
        assert_eq!(r.ordered(), ordered);
        assert_eq!(r.len(), len);
        assert!(r.contains(ordered.0) && r.contains(ordered.1) && !r.contains(ordered.1 + 1) && !r.contains(ordered.0 - 1));
    }
    assert_eq!(LineRange::line(7), LineRange { start: 7, end: 7 });
    assert!(!LineRange::line(7).is_empty());
}

#[test]
fn editor_doc_line_at_walks_rows_of_any_height_from_where_the_drag_began() {
    let flat = |_: u32| 24.0;
    for (from, dy, want) in [
        (5, 0.0, 5),
        (5, 23.9, 5),
        (5, 24.0, 6),
        (5, 100.0, 9),
        (5, -0.1, 4),
        (5, -24.0, 4),
        (5, -24.1, 3),
        (5, -1000.0, 1),
        (5, 1000.0, 10),
        (0, 0.0, 1),
        (99, 0.0, 10),
    ] {
        assert_eq!(line_at(from, dy, 10, flat), want, "from {from}, {dy} pt");
    }
    let tall = |n: u32| if n == 6 { 72.0 } else { 24.0 };
    assert_eq!(line_at(5, 24.0 + 71.0, 10, tall), 6, "a wrapped line stays under the pointer for its height");
    assert_eq!(line_at(5, 24.0 + 72.0, 10, tall), 7);
    assert_eq!(line_at(7, -1.0, 10, tall), 6);
    assert_eq!(line_at(7, -73.0, 10, tall), 5);
    assert_eq!(line_at(1, 10.0, 0, flat), 1, "no lines: line 1 and no walk");
    for dy in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(line_at(4, dy, 10, flat), 4, "a delta that is not a number of points stays: {dy}");
    }
}

#[test]
fn editor_doc_a_press_on_a_number_selects_its_line_and_moves_the_cursor() {
    let mut d = doc(10);
    d.press(4, false);
    assert_eq!(sel(&d), Some((4, 4)));
    assert!(d.tracking(), "the press is held");
    assert_eq!(d.cursor(), 4);
    d.release();
    assert_eq!(sel(&d), Some((4, 4)), "a release keeps it");
    assert!(!d.tracking());
}

#[test]
fn editor_doc_shift_press_extends_from_the_end_the_press_leaves_in_place() {
    let mut d = doc(20);
    d.press(5, false);
    d.release();
    d.press(9, true);
    d.release();
    assert_eq!(sel(&d), Some((5, 9)), "below: from the start");
    d.press(2, true);
    d.release();
    assert_eq!(sel(&d), Some((9, 2)), "above the top: from the far end, the end the press leaves in place");
    d.press(12, true);
    d.release();
    assert_eq!(sel(&d), Some((2, 12)), "below the selection again: from the end it kept, its top");
}

#[test]
fn editor_doc_dragging_over_the_numbers_selects_the_lines_it_crosses() {
    let mut d = doc(20);
    d.press(5, false);
    d.drag_to(8);
    assert_eq!(sel(&d), Some((5, 8)));
    d.drag_to(3);
    assert_eq!(sel(&d), Some((5, 3)), "the start stays where the press was");
    d.release();
    assert_eq!(sel(&d), Some((5, 3)));
    assert_eq!(d.selected_text().as_deref(), Some("line 3\nline 4\nline 5"), "copied in reading order");
}

#[test]
fn editor_doc_a_drag_by_an_offset_finds_the_line_under_the_pointer() {
    let mut d = doc(20);
    d.press(5, false);
    d.drag_by(5, 24.0 * 3.0 + 1.0);
    assert_eq!(sel(&d), Some((5, 8)));
    d.heights.borrow_mut().insert(6, 72.0);
    d.drag_by(5, 24.0 + 71.0);
    assert_eq!(sel(&d), Some((5, 6)), "a wrapped row 6 is taller");
    d.drag_by(5, 24.0 + 72.0);
    assert_eq!(sel(&d), Some((5, 7)));
}

#[test]
fn editor_doc_cancel_puts_back_the_selection_from_before_the_press() {
    let mut d = doc(20);
    d.press(2, false);
    d.drag_to(4);
    d.release();
    assert_eq!(sel(&d), Some((2, 4)));
    d.press(10, false);
    d.drag_to(12);
    assert_eq!(sel(&d), Some((10, 12)));
    d.cancel();
    assert_eq!(sel(&d), Some((2, 4)), "restored");
    assert!(!d.tracking());
    let mut empty = doc(5);
    empty.press(3, false);
    empty.drag_to(4);
    empty.cancel();
    assert_eq!(sel(&empty), None, "nothing before it, nothing after");
}

#[test]
fn editor_doc_a_press_on_the_one_selected_line_clears_it_on_release_unless_it_drags() {
    let mut d = doc(10);
    d.press(3, false);
    d.release();
    d.press(3, false);
    assert_eq!(sel(&d), Some((3, 3)), "while held it is still selected");
    d.release();
    assert_eq!(sel(&d), None, "released in place: cleared");
    d.press(3, false);
    d.release();
    d.press(3, false);
    d.drag_to(6);
    d.release();
    assert_eq!(sel(&d), Some((3, 6)), "dragged: it selects on");
}

#[test]
fn editor_doc_selection_is_kept_inside_the_file_and_set_by_the_app() {
    let mut d = doc(10);
    d.press(99, false);
    d.release();
    assert_eq!(sel(&d), Some((10, 10)), "a press past the end is the last line");
    d.set_selection(Some(LineRange { start: 0, end: 50 }));
    assert_eq!(sel(&d), Some((1, 10)));
    d.press(2, false);
    d.set_selection(Some(LineRange::line(4)));
    assert!(!d.tracking(), "the app's selection ends a held press");
    d.clear_selection();
    assert_eq!(sel(&d), None);
    let mut none = CodeDoc::new("a.txt");
    none.press(1, false);
    none.drag_to(2);
    none.set_selection(Some(LineRange::line(1)));
    assert_eq!(sel(&none), None, "a doc with no lines selects none");
    assert_eq!(none.selected_text(), None);
}

#[test]
fn editor_doc_selected_text_is_the_lines_joined_by_newlines() {
    let mut d = CodeDoc::with_text("a.rs", "one\r\ntwo\r\n\r\nfour\n");
    assert_eq!(d.selected_text(), None, "nothing selected");
    d.set_selection(Some(LineRange { start: 2, end: 4 }));
    assert_eq!(d.selected_text().as_deref(), Some("two\n\nfour"), "CRLF becomes LF, an empty line stays");
    d.set_selection(Some(LineRange { start: 5, end: 5 }));
    assert_eq!(d.selected_text().as_deref(), Some(""), "the empty line after the last newline");
    d.set_selection(Some(LineRange::line(1)));
    assert_eq!(d.selected_text().as_deref(), Some("one"));
}
