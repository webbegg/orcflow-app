use super::*;
use crate::DEF;
use rune::{ElementInfo, Key, Runtime};
use sleipnir_editor::diff::DiffMode;
use sleipnir_shell::testing::{click, has_text, press, primary, runtime_for, shown, type_text};
use sleipnir_shell::views;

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

/// The file the page says is in sight.
fn in_sight(rt: &Runtime<App>) -> usize {
    state(&rt.state).visible.file()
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
    assert_eq!(in_sight(&rt), 1);
    assert_eq!(of(&rt, "diff-bar-position").text.as_deref(), Some("File 2 of 3"));
    click(&mut rt, "diff-bar-previous");
    settle(&mut rt);
    click(&mut rt, "diff-bar-previous");
    settle(&mut rt);
    assert_eq!(in_sight(&rt), 2, "Previous from the first wraps to the last");
}

#[test]
fn gallery_editor_diff_a_jump_names_its_file_through_the_glide_and_a_quick_second_step_goes_on_from_it() {
    let mut rt = opened(true);
    click(&mut rt, "diff-bar-previous");
    let mut said = Vec::new();
    for _ in 0..SETTLE {
        rt.frame(FRAME);
        said.push(of(&rt, "diff-bar-position").text.unwrap_or_default());
    }
    assert!(said.iter().all(|s| s == "File 3 of 3"), "the file it goes to, not the ones it passes: {said:?}");
    assert_eq!(in_sight(&rt), 2);

    // Back at the first file, Previous and, while that glide is on its way, Next: Next starts
    // from the file the glide goes to.
    click(&mut rt, "diff-bar-next");
    settle(&mut rt);
    click(&mut rt, "diff-bar-previous");
    for _ in 0..4 {
        rt.frame(FRAME);
    }
    click(&mut rt, "diff-bar-next");
    settle(&mut rt);
    assert_eq!(in_sight(&rt), 0, "Next from the last file it was going to wraps to the first");
    assert_eq!(of(&rt, "diff-bar-position").text.as_deref(), Some("File 1 of 3"));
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

/// Focuses the diff and presses the primary modifier with F.
fn open_find_keys(rt: &mut Runtime<App>) {
    rt.update(|_, tx| tx.focus(VIEW, false));
    settle(rt);
    press(rt, Key::Command('f'), primary());
    settle(rt);
}

fn in_field(rt: &Runtime<App>) -> bool {
    let field = of(rt, "diff-find-field").path;
    rt.elements().into_iter().find(|e| e.focused).is_some_and(|e| e.path.starts_with(&field))
}

/// The active match's top, if it is built, and whether it is in the diff's frame below its
/// pinned header.
fn found_in_sight(rt: &Runtime<App>) -> bool {
    let frame = of(rt, "diff-frame").rect;
    rt.find("diff-view-found").is_some_and(|(_, y)| y > frame[1] + sleipnir_ui::content::diff::HEIGHT && y < frame[1] + frame[3])
}

#[test]
fn gallery_editor_diff_find_opens_on_the_primary_modifier_with_f_steps_and_closes() {
    let mut rt = opened(true);
    assert!(!shown(&rt, FIND_BAR), "closed at the start");
    open_find_keys(&mut rt);
    assert!(shown(&rt, FIND_BAR) && in_field(&rt), "the bar opens with its field focused");
    type_text(&mut rt, "workers");
    settle(&mut rt);
    let total = state(&rt.state).find.find().total();
    assert!(total >= 3, "server.rs, then config/server.toml: {total}");
    assert_eq!(of(&rt, "diff-find-count-text").text, Some(format!("1 of {total}")));
    assert!(found_in_sight(&rt), "the first match is washed and in sight");
    for _ in 1..total {
        press(&mut rt, Key::Enter, rune::Mods::default());
        settle(&mut rt);
    }
    assert_eq!(state(&rt.state).find.active_line().map(|(file, _)| file), Some(2), "the last match, in the last file");
    assert!(found_in_sight(&rt), "scrolled to it");
    assert_eq!(of(&rt, "diff-find-count-text").text, Some(format!("{total} of {total}")));
    press(&mut rt, Key::Escape, rune::Mods::default());
    settle(&mut rt);
    assert!(!shown(&rt, FIND_BAR) && diff_focused(&rt), "Escape closes it and focus is back on the diff");
    assert!(rt.find("diff-view-found").is_none(), "and the washes are gone");
}

#[test]
fn gallery_editor_diff_find_opens_a_folded_file_to_show_its_match_and_reopens_selected() {
    let mut rt = opened(false);
    click(&mut rt, "diff-bar-fold");
    settle(&mut rt);
    open_find_keys(&mut rt);
    type_text(&mut rt, "health");
    settle(&mut rt);
    assert_eq!(state(&rt.state).find.active_line().map(|(file, _)| file), Some(1));
    assert!(!state(&rt.state).diff.collapsed(1), "the folded file opens");
    assert!(found_in_sight(&rt));
    rt.update(|_, tx| tx.focus(VIEW, false));
    settle(&mut rt);
    press(&mut rt, Key::Command('f'), primary());
    settle(&mut rt);
    assert!(in_field(&rt), "pressed again, it takes the focus back");
    assert_eq!(state(&rt.state).query.selected(), "health", "with the query selected");
}
