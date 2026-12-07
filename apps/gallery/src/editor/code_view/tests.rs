use super::*;
use crate::DEF;
use orcflow_shell::testing::{click, press, primary, runtime_for, shown, type_text};
use orcflow_shell::views;
use rune::{ElementInfo, Key, Mods, Runtime};

/// Frames for the page to open and everything on it to rest.
const SETTLE: usize = 90;
const FRAME: f64 = 1.0 / 60.0;

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..SETTLE {
        rt.frame(FRAME);
    }
}

fn opened() -> Runtime<App> {
    let mut rt = runtime_for(App::new(&DEF), true);
    rt.update(|s, _| views::open(s, "editor-code-view"));
    settle(&mut rt);
    rt
}

fn of(rt: &Runtime<App>, key: &str) -> ElementInfo {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap_or_else(|| panic!("no element keyed {key}"))
}

fn key(rt: &mut Runtime<App>, key: Key, mods: Mods) {
    press(rt, key, mods);
    settle(rt);
}

fn shift() -> Mods {
    Mods { shift: true, ..Mods::default() }
}

fn selection(rt: &Runtime<App>) -> Option<(u32, u32)> {
    let doc = match rt.state.kernel.slots.try_get(&CODE_VIEW) {
        Some(st) => st.doc.selection(),
        None => CodeViewPage::default().doc.selection(),
    };
    doc.map(|s| (s.start, s.end))
}

fn said(rt: &Runtime<App>) -> String {
    of(rt, "code-view-selection").text.unwrap_or_default()
}

fn fill(rt: &Runtime<App>, line: u32) -> rune::Color {
    of(rt, &format!("code-view-line-{line}")).fill
}

#[test]
fn gallery_editor_code_view_the_sample_is_a_rust_file_of_about_150_lines() {
    let lines = SAMPLE.lines().count();
    assert!((140..=180).contains(&lines), "{lines} lines");
    assert!(SAMPLE.contains("pub fn backoff") && SAMPLE.contains("#[cfg(test)]"), "a real-looking file");
    assert_eq!(line_of(SAMPLE, SELECTED_FROM).map(|n| SAMPLE.lines().nth(n as usize - 1).unwrap_or("")), Some("use std::collections::VecDeque;"));
}

#[test]
fn gallery_editor_code_view_starts_with_the_imports_selected_and_the_states_small() {
    let rt = opened();
    for key in [
        "code-view-wrap",
        "code-view-selection",
        "code-view-host",
        "code-view",
        "code-view-rows",
        "code-view-line-1",
        "code-view-loading-message",
        "code-view-binary-message",
        "code-view-missing-message",
        "code-view-failed-message",
    ] {
        assert!(shown(&rt, key), "{key} on the page");
    }
    let from = line_of(SAMPLE, SELECTED_FROM).expect("the imports are in the file");
    let to = from + SELECTED_LINES - 1;
    assert_eq!(selection(&rt), Some((from, to)));
    assert_eq!(said(&rt), format!("Lines {from} to {to} selected ({SELECTED_LINES})"));
    assert!(rt.state.kernel.slots.try_get(&CODE_VIEW).is_none(), "no slot until the first press");
}

#[test]
fn gallery_editor_code_view_the_starting_selection_is_filled_and_the_rest_is_on_the_ground() {
    let rt = opened();
    let look = CodeLook::new(Theme::new(orcflow_ui::palette::pal(true), 1.0));
    let from = line_of(SAMPLE, SELECTED_FROM).expect("the imports");
    assert!(shown(&rt, &format!("code-view-line-{from}")), "the selection is in sight as the page opens");
    assert_eq!(fill(&rt, from), look.selected);
    assert_eq!(fill(&rt, 1), look.ground);
}

#[test]
fn gallery_editor_code_view_each_state_says_its_one_line() {
    let rt = opened();
    for (key, said) in [
        ("code-view-loading-message", "Loading…"),
        ("code-view-binary-message", "A binary file (2.4 MB) is not shown"),
        ("code-view-missing-message", "queue.rs was not found"),
        ("code-view-failed-message", "Could not read queue.rs: Permission denied"),
    ] {
        assert_eq!(of(&rt, key).text.as_deref(), Some(said), "{key}");
    }
}

#[test]
fn gallery_editor_code_view_the_rows_are_named_and_the_list_is_named_for_the_file() {
    let rt = opened();
    let json = rt.accessibility_json().to_string();
    assert!(json.contains("Contents of queue.rs"), "the list is named");
    assert!(json.contains("Line 1: //! A queue of jobs that retries the ones that fail."), "a row is named by its line");
}

#[test]
fn gallery_editor_code_view_a_press_on_a_number_selects_its_line_and_says_so() {
    let mut rt = opened();
    click(&mut rt, "code-view-gutter-2");
    settle(&mut rt);
    assert_eq!(selection(&rt), Some((2, 2)));
    assert_eq!(said(&rt), "Line 2 selected");
    assert!(rt.state.kernel.slots.try_get(&CODE_VIEW).is_some(), "the press filled the slot");
    assert_eq!(fill(&rt, 2), CodeLook::new(Theme::new(orcflow_ui::palette::pal(true), 1.0)).selected);
    click(&mut rt, "code-view-gutter-2");
    settle(&mut rt);
    assert_eq!(said(&rt), "No lines selected", "a second press clears it");
}

#[test]
fn gallery_editor_code_view_the_line_keys_move_extend_and_clear() {
    let mut rt = opened();
    click(&mut rt, "code-view-gutter-3");
    key(&mut rt, Key::Down, shift());
    key(&mut rt, Key::Down, shift());
    assert_eq!(selection(&rt), Some((3, 5)));
    assert_eq!(said(&rt), "Lines 3 to 5 selected (3)");
    key(&mut rt, Key::Down, Mods::default());
    assert!(of(&rt, "code-view-line-6").focused, "a plain move takes the focus to the next line");
    key(&mut rt, Key::Escape, Mods::default());
    assert_eq!(said(&rt), "No lines selected");
}

/// The text fields holding focus inside the element keyed `within`.
fn field_focused_in(rt: &Runtime<App>, within: &str) -> bool {
    let at = of(rt, within).path;
    rt.elements().into_iter().any(|e| e.key.as_deref() == Some("input") && e.focused && e.path.starts_with(&at))
}

fn page_state(rt: &Runtime<App>) -> &CodeViewPage {
    rt.state.kernel.slots.try_get(&CODE_VIEW).expect("a key filled the slot")
}

#[test]
fn gallery_editor_code_view_finds_in_the_file_and_scrolls_to_the_active_match() {
    let mut rt = opened();
    click(&mut rt, "code-view-gutter-1");
    assert!(!shown(&rt, FIND_BAR), "no bar until asked for");
    key(&mut rt, Key::Command('f'), primary());
    assert!(shown(&rt, FIND_BAR), "the primary modifier with F opens the bar");
    assert!(field_focused_in(&rt, FIND_BAR), "its field takes focus");
    for ch in "#[test]".chars() {
        type_text(&mut rt, &ch.to_string());
    }
    settle(&mut rt);
    let lines: Vec<u32> = SAMPLE.lines().enumerate().filter(|(_, l)| l.contains("#[test]")).map(|(i, _)| i as u32 + 1).collect();
    assert!(lines.len() >= 2, "the sample has tests to find: {lines:?}");
    let st = page_state(&rt);
    assert_eq!(st.find.total(), lines.len(), "every match in the file");
    assert_eq!(st.doc.cursor(), lines[0], "typing scrolls to the first match's line");
    assert!(shown(&rt, &format!("code-view-line-{}", lines[0])), "and it is built");
    key(&mut rt, Key::Enter, Mods::default());
    assert_eq!(page_state(&rt).doc.cursor(), lines[1], "Enter steps to the next match's line");
    key(&mut rt, Key::Enter, shift());
    assert_eq!(page_state(&rt).doc.cursor(), lines[0], "Shift+Enter steps back");
    key(&mut rt, Key::Escape, Mods::default());
    assert!(!shown(&rt, FIND_BAR), "Escape closes the bar");
    assert!(of(&rt, &format!("code-view-line-{}", lines[0])).focused, "focus is back on the view's line");
}

#[test]
fn gallery_editor_code_view_the_primary_modifier_with_f_again_takes_focus_back_to_the_bar() {
    let mut rt = opened();
    click(&mut rt, "code-view-gutter-1");
    key(&mut rt, Key::Command('f'), primary());
    type_text(&mut rt, "fn");
    settle(&mut rt);
    // Typing scrolled the view to the first match: press a number in sight, the match's line.
    let line = page_state(&rt).doc.cursor();
    click(&mut rt, &format!("code-view-gutter-{line}"));
    settle(&mut rt);
    assert!(of(&rt, &format!("code-view-line-{line}")).focused, "a press on a number in the view took focus");
    key(&mut rt, Key::Command('f'), primary());
    assert!(shown(&rt, FIND_BAR) && field_focused_in(&rt, FIND_BAR), "the open bar takes focus back");
    assert_eq!(page_state(&rt).query.text, "fn", "with what it held");
}

#[test]
fn gallery_editor_code_view_the_primary_modifier_with_c_copies_the_selected_lines() {
    let mut rt = opened();
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    click(&mut rt, "code-view-gutter-1");
    key(&mut rt, Key::Down, shift());
    key(&mut rt, Key::Command('c'), primary());
    let first = SAMPLE.lines().take(2).collect::<Vec<_>>().join("\n");
    assert_eq!(board.text().unwrap_or_default().as_str(), first);
}

#[test]
fn gallery_editor_code_view_the_switch_wraps_long_lines_and_unwraps_them() {
    let mut rt = opened();
    assert_eq!(of(&rt, "code-view-scroll").scroll_axes, [true, true], "unwrapped: both ways");
    click(&mut rt, "code-view-wrap");
    settle(&mut rt);
    assert!(rt.state.kernel.slots.try_get(&CODE_VIEW).is_some_and(|st| st.doc.wrap()));
    assert_eq!(of(&rt, "code-view-scroll").scroll_axes, [false, true], "wrapped: down only");
    click(&mut rt, "code-view-wrap");
    settle(&mut rt);
    assert_eq!(of(&rt, "code-view-scroll").scroll_axes, [true, true]);
}

#[test]
fn gallery_editor_code_view_comes_to_rest_with_nothing_ticking() {
    let mut rt = opened();
    rt.set_system_reduced_motion(true);
    click(&mut rt, "code-view-gutter-4");
    let frames = (0..SETTLE).position(|_| !rt.frame(FRAME)).expect("at rest");
    assert!(frames < SETTLE / 2, "{frames} frames to rest");
    assert!(!rt.frame(FRAME), "and it stays at rest");
}
