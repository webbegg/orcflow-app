use super::*;
use crate::DEF;
use orcflow_editor::diff::DiffMode;
use orcflow_shell::testing::{click, has_text, press, primary, runtime_for, shown, type_text};
use orcflow_shell::views;
use rune::{ElementInfo, Key, Runtime};

/// Frames for the page to open and everything on it to rest.
const SETTLE: usize = 90;
const FRAME: f64 = 1.0 / 60.0;

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..SETTLE {
        rt.frame(FRAME);
    }
}

fn opened(dark: bool) -> Runtime<App> {
    let mut rt = runtime_for(App::new(&DEF), dark);
    rt.update(|s, _| views::open(s, "editor-diff"));
    settle(&mut rt);
    rt
}

fn of(rt: &Runtime<App>, key: &str) -> ElementInfo {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap_or_else(|| panic!("no element keyed {key}"))
}

fn all(rt: &Runtime<App>, key: &str) -> Vec<ElementInfo> {
    rt.elements().into_iter().filter(|e| e.key.as_deref() == Some(key) && !e.exiting).collect()
}

#[test]
fn gallery_editor_diff_starts_with_three_files_and_one_comment_under_its_line() {
    for dark in [true, false] {
        let rt = opened(dark);
        assert_eq!(state(&rt.state).diff.files().len(), 3);
        assert!(shown(&rt, "diff-view") && shown(&rt, "diff-bar"));
        assert_eq!(of(&rt, "diff-bar-position").text.as_deref(), Some("File 1 of 3"));
        assert!(shown(&rt, "diff-comment-c1"), "the saved comment shows as a card");
        assert!(has_text(&rt, COMMENT));
        assert!(!shown(&rt, "diff-composer"), "no draft at the start");
    }
}

#[test]
fn gallery_editor_diff_the_toolbar_lays_out_wraps_and_folds_the_diff() {
    let mut rt = opened(true);
    click(&mut rt, "diff-bar-split");
    settle(&mut rt);
    assert_eq!(state(&rt.state).diff.mode(), DiffMode::Split);
    click(&mut rt, "diff-bar-wrap");
    settle(&mut rt);
    assert!(state(&rt.state).diff.wrap());
    click(&mut rt, "diff-bar-fold");
    settle(&mut rt);
    assert!(all_collapsed(&state(&rt.state).diff), "Collapse all folds every file");
    assert_eq!(of(&rt, "diff-bar-fold").label.as_deref(), Some("Expand all"));
}

#[test]
fn gallery_editor_diff_next_file_steps_to_the_next_and_wraps() {
    let mut rt = opened(true);
    click(&mut rt, "diff-bar-next");
    settle(&mut rt);
    assert_eq!(state(&rt.state).visible, 1);
    assert_eq!(of(&rt, "diff-bar-position").text.as_deref(), Some("File 2 of 3"));
    click(&mut rt, "diff-bar-previous");
    settle(&mut rt);
    click(&mut rt, "diff-bar-previous");
    settle(&mut rt);
    assert_eq!(state(&rt.state).visible, 2, "Previous from the first wraps to the last");
}

/// Presses the `n`th "+" (hovering its line first, which shows it).
fn comment_on(rt: &mut Runtime<App>, n: usize) {
    let plus = all(rt, "plus")[n].clone();
    let (x, y) = (plus.rect[0] + plus.rect[2] / 2.0, plus.rect[1] + plus.rect[3] / 2.0);
    rt.pointer_move(x - plus.rect[2], y);
    settle(rt);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

/// The diff holds the comments' annotations: what the viewer shows is what was saved.
fn in_sync(rt: &Runtime<App>) -> bool {
    let st = state(&rt.state);
    st.diff.annotations() == st.comments.annotations().as_slice()
}

fn diff_focused(rt: &Runtime<App>) -> bool {
    of(rt, "diff-view").focused
}

#[test]
fn gallery_editor_diff_plus_on_other_lines_moves_the_open_draft_and_keeps_its_text() {
    let mut rt = opened(true);
    comment_on(&mut rt, 0);
    type_text(&mut rt, "half a thought");
    settle(&mut rt);
    comment_on(&mut rt, 2);
    assert_eq!(state(&rt.state).draft.text, "half a thought", "the text moves with the draft");
    assert!(in_sync(&rt));
    press(&mut rt, Key::Escape, rune::Mods::default());
    settle(&mut rt);
    assert!(!shown(&rt, "diff-composer") && in_sync(&rt), "Escape cancels");
    assert!(diff_focused(&rt), "and focus is back on the diff");
}

#[test]
fn gallery_editor_diff_plus_opens_a_composer_and_saving_adds_a_card() {
    let mut rt = opened(true);
    assert!(in_sync(&rt), "the starting comment is in the diff");
    comment_on(&mut rt, 0);
    assert!(in_sync(&rt), "and the draft");
    assert!(shown(&rt, "diff-composer"), "the composer opens under the line");
    let field = of(&rt, "diff-composer-field").path;
    let focused = rt.elements().into_iter().find(|e| e.focused).map(|e| e.path);
    assert!(focused.is_some_and(|p| p.starts_with(&field)), "its field has the focus");
    type_text(&mut rt, "Why four?");
    press(&mut rt, Key::Enter, primary());
    settle(&mut rt);
    assert!(!shown(&rt, "diff-composer"), "saving closes it");
    assert!(diff_focused(&rt), "and gives focus back to the diff");
    assert!(in_sync(&rt));
    assert_eq!(state(&rt.state).comments.len(), 2);
    assert!(shown(&rt, "diff-comment-c2") && has_text(&rt, "Why four?"));
    click(&mut rt, "diff-comment-c2-delete");
    settle(&mut rt);
    assert_eq!(state(&rt.state).comments.len(), 1, "Delete removes it");
    assert!(in_sync(&rt) && diff_focused(&rt));
    assert!(!shown(&rt, "diff-comment-c2"));
}
