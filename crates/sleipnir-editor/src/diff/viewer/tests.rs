use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, col};
use rune_kit::diff::{DiffMode, FileDiff, Side};
use sleipnir_ui::elements::testing::{a11y, both, info};

use super::*;
use crate::diff::toolbar::FileInSight;

/// What the window holds: the theme, the diff, and what the viewer's callbacks and the window's
/// own key handler were told.
struct Demo {
    t: Theme<'static>,
    diff: DiffState,
    commented: Vec<LineRange>,
    selected: Vec<Option<LineRange>>,
    seen: Vec<usize>,
    /// The keys the window's handler heard: the ones the viewer passed on.
    bubbled: Vec<Key>,
    /// The one file whose lines may be commented on, when set.
    only_file: Option<usize>,
    /// Notes are focusable (a control inside an annotation).
    focusable_notes: bool,
    /// What a find bar would search for, and its matches.
    find: DiffFind,
}

const WIN: (f32, f32) = (640.0, 420.0);
const FRAME: f64 = 1.0 / 60.0;
/// Frames rune-kit's rows take to rest after a selection or a jump under Reduce Motion.
const DIFF_REST: usize = 12;
/// How far from the view's top a file's header lands when a jump puts it first: the header row
/// is our header's own height.
const TOP_BAND: f32 = sleipnir_ui::content::diff::HEIGHT;
/// The most frames a window may take to come to rest.
const REST: usize = 600;
/// Lines of the long file.
const LONG: u32 = 120;

/// 120 lines, `line 1` to `line 120`.
fn numbered() -> String {
    (1..=LONG).map(|i| format!("line {i}\n")).collect()
}

/// Lines of the added file.
const ADDED: u32 = 60;

/// Two files: a long one changed at lines 10 and 100 (so unchanged lines fold between and after
/// the hunks), then a new one of `ADDED` lines (long enough to scroll its header to the top).
fn files() -> Vec<FileDiff> {
    let old = numbered();
    let new = old.replace("line 10\n", "line ten\n").replace("line 100\n", "line hundred\n");
    vec![
        FileDiff::from_texts("src/long.txt", &old, &new),
        FileDiff::between(None, Some("src/new.rs".into()), "", &(1..=ADDED).map(|i| format!("fn f{i}() {{}}\n")).collect::<String>()),
    ]
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let only = s.only_file;
    let viewer = DiffViewer::new("diff", |s: &Demo| &s.diff, |s: &mut Demo| &mut s.diff)
        .on_select(|s: &mut Demo, sel, _| s.selected.push(sel))
        .on_comment(|s: &mut Demo, lines, _| s.commented.push(lines))
        .comment_filter(move |file, _| only.is_none_or(|o| o == file))
        .annotation(|s: &Demo, a: &Annotation| rune::text(format!("note {}", a.id)).key(format!("note-{}", a.id)).focusable(s.focusable_notes))
        .on_visible_file(|s: &mut Demo, f| s.seen.push(f))
        .find(|s: &Demo| &s.find);
    // Something to Tab to once the viewer is left, under a window that listens for keys.
    let after = rune::el().key("after").size(10.0, 10.0).focusable(true);
    col()
        .key("window")
        .w_full()
        .h_full()
        .on_key(|s: &mut Demo, ev: &KeyEvent, _| {
            s.bubbled.push(ev.key.clone());
            false
        })
        .child(viewer.build(s, s.t))
        .child(after)
}

fn demo(t: Theme<'static>) -> Runtime<Demo> {
    demo_of(t, files(), None)
}

fn demo_of(t: Theme<'static>, files: Vec<FileDiff>, only_file: Option<usize>) -> Runtime<Demo> {
    let state = Demo {
        t,
        diff: DiffState::new(files),
        commented: Vec::new(),
        selected: Vec::new(),
        seen: Vec::new(),
        bubbled: Vec::new(),
        only_file,
        focusable_notes: false,
        find: DiffFind::default(),
    };
    let mut rt = Runtime::new(state, view, WIN, Env::new(t.dark(), 2.0));
    settle(&mut rt);
    rt
}

fn settle<S: 'static>(rt: &mut Runtime<S>) -> usize {
    (0..REST).position(|_| !rt.frame(FRAME)).expect("it comes to rest")
}

fn press_with(rt: &mut Runtime<Demo>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    settle(rt);
}

fn press(rt: &mut Runtime<Demo>, key: Key) {
    press_with(rt, key, Mods::default());
}

fn typed(rt: &mut Runtime<Demo>, text: &str) {
    press(rt, Key::Text(text.into()));
}

fn primary() -> Mods {
    Mods { cmd: true, ..Mods::default() }
}

fn focused(rt: &Runtime<Demo>) -> Option<String> {
    rt.elements().into_iter().filter(|e| e.focused).find_map(|e| e.key)
}

/// The first changed line (line 10, `line ten`): one a hunk shows, so it can be selected.
fn first_line() -> LineRange {
    LineRange::line(0, LineRef::new(Side::New, 10))
}

#[test]
fn editor_diff_viewer_every_label_is_the_apps_text_with_counts_in_their_form() {
    let line = |kind, number, text| DiffLabel::Line { kind, number, text };
    let table: Vec<(DiffLabel<'_>, &str)> = vec![
        (DiffLabel::List, "Diff"),
        (line(LineKind::Added, 12, "let x = 1;"), "Added line 12: let x = 1;"),
        (line(LineKind::Removed, 7, ""), "Removed line 7: "),
        (line(LineKind::Context, 3, "}"), "Unchanged line 3: }"),
        (DiffLabel::CommentLine, "Comment on this line"),
        (DiffLabel::NoNewlineAtEndOfFile, "No newline at end of file"),
        (DiffLabel::UnchangedLines(1), "1 unchanged line"),
        (DiffLabel::UnchangedLines(2), "2 unchanged lines"),
        (DiffLabel::UnchangedLines(0), "0 unchanged lines"),
        (DiffLabel::UnmodifiedLines(1), "1 unmodified line"),
        (DiffLabel::UnmodifiedLines(47), "47 unmodified lines"),
        (DiffLabel::UnchangedLinesBefore { count: 1, header: "@@ -1 +1 @@" }, "1 unchanged line, then @@ -1 +1 @@"),
        (DiffLabel::UnchangedLinesBefore { count: 9, header: "@@ -9 +9 @@" }, "9 unchanged lines, then @@ -9 +9 @@"),
        (DiffLabel::ShowHiddenLines(1), "Show 1 hidden line"),
        (DiffLabel::ShowHiddenLines(8), "Show 8 hidden lines"),
        (DiffLabel::ShowMoreLinesAbove(1), "Show 1 more line above"),
        (DiffLabel::ShowMoreLinesAbove(20), "Show 20 more lines above"),
        (DiffLabel::ShowMoreLinesBelow(1), "Show 1 more line below"),
        (DiffLabel::ShowMoreLinesBelow(20), "Show 20 more lines below"),
        (DiffLabel::ShowAllLines(1), "Show all 1 line"),
        (DiffLabel::ShowAllLines(300), "Show all 300 lines"),
        (DiffLabel::ExpandFile, "Expand file"),
        (DiffLabel::CollapseFile, "Collapse file"),
        (DiffLabel::FileStatus(FileStatus::Added), "Added"),
        (DiffLabel::FileStatus(FileStatus::Deleted), "Deleted"),
        (DiffLabel::FileStatus(FileStatus::Renamed), "Renamed"),
        (DiffLabel::FileStatus(FileStatus::Copied), "Copied"),
        (DiffLabel::FileStatus(FileStatus::Modified), "Modified"),
        (DiffLabel::FileSummary { path: "a.rs", renamed_from: None, additions: 3, deletions: 1 }, "a.rs, 3 added, 1 removed"),
        (
            DiffLabel::FileSummary { path: "b.rs", renamed_from: Some("a.rs"), additions: 0, deletions: 0 },
            "b.rs, renamed from a.rs, 0 added, 0 removed",
        ),
        (DiffLabel::BinaryFile, "Binary file not shown"),
        (DiffLabel::MovedWithoutChanges, "File moved without changes"),
        (DiffLabel::ModeChanged, "File mode changed"),
        (DiffLabel::EmptyFile, "Empty file"),
        (DiffLabel::NoChanges, "No changes"),
    ];
    for (what, want) in table {
        assert_eq!(label(what).as_deref(), Some(want), "{what:?}");
    }
}

#[test]
fn editor_diff_viewer_a_label_text_that_holds_a_placeholder_is_kept_whole() {
    let kind = LineKind::Added;
    let said = label(DiffLabel::Line { kind, number: 1, text: "{{n}} and {{text}}" });
    assert_eq!(said.as_deref(), Some("Added line 1: {{n}} and {{text}}"));
}

#[test]
fn editor_diff_viewer_the_stop_is_one_group_named_changes_and_tab_reaches_it() {
    for t in both() {
        let mut rt = demo(t);
        let stop = info(&rt, "diff");
        assert_eq!((stop.role, stop.focusable, stop.label.as_deref()), ("group", true, Some("Changes")));
        let n = a11y(&rt, "diff").unwrap_or_default();
        assert_eq!((n["role"].as_str(), n["name"].as_str()), (Some("group"), Some("Changes")), "{n}");
        let rows = info(&rt, "diff-rows");
        assert!(!rows.focusable, "the view inside is not a second stop");
        assert!(rows.rect[2] > 0.0 && rows.rect[3] > 0.0 && stop.rect[2] == rows.rect[2], "the view fills the stop");
        press(&mut rt, Key::Tab);
        assert_eq!(focused(&rt).as_deref(), Some("diff"), "the first Tab lands on the group");
        assert!(info(&rt, "diff").focus_visible, "and shows the ring");
    }
}

#[test]
fn editor_diff_viewer_the_file_headers_are_ours_and_keyed_by_file() {
    for t in both() {
        let rt = demo(t);
        let head = a11y(&rt, "diff-file-0").unwrap_or_default();
        assert_eq!(head["role"].as_str(), Some("button"), "{head}");
        assert_eq!(head["name"].as_str(), Some("Modified src/long.txt, 2 lines added, 2 removed"), "{head}");
        assert_eq!(info(&rt, "diff-file-0-letter").text.as_deref(), Some("M"));
        assert_eq!(info(&rt, "diff-file-0").rect[3], sleipnir_ui::content::diff::HEIGHT);
        let band = info(&rt, "diff-file-0-band").rect;
        assert_eq!(band[3], sleipnir_ui::content::diff::HEIGHT, "the header row is the header's height, no taller");
        // rune-kit keys a file's first row (here the folded lines above its hunk) `df0.g0`.
        let next = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("df0.g0")).map(|e| e.rect[1]);
        assert_eq!(next, Some(band[1] + band[3]), "the next row follows the header");
    }
}

/// The header pinned at the top while the code scrolls is opaque across its whole band, so no
/// line shows through it (rune-kit leaves a custom header's band to the app since
/// anomalyco/rune#4321).
#[test]
fn editor_diff_viewer_the_sticky_header_is_opaque_while_scrolling() {
    for t in both() {
        let mut rt = demo(t);
        for _ in 0..DIFF_REST {
            rt.wheel(WIN.0 / 2.0, WIN.1 / 2.0, -TOP_BAND);
            rt.frame(FRAME);
        }
        settle(&mut rt);
        let sticky = rt.elements().into_iter().filter(|e| e.path.contains("/sticky")).collect::<Vec<_>>();
        assert!(!sticky.is_empty(), "a header is pinned once the code scrolls");
        let band = sticky.iter().find(|e| e.fill.a >= 1.0 && e.rect[3] >= TOP_BAND);
        assert!(
            band.is_some(),
            "an opaque fill covers the pinned band: {:?}",
            sticky.iter().map(|e| (&e.path, e.fill.a, e.rect)).collect::<Vec<_>>()
        );
    }
}

#[test]
fn editor_diff_viewer_the_primary_modifier_with_c_copies_the_selected_lines() {
    let mut rt = demo(both()[0]);
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    rt.state.diff.set_selection(Some(first_line()));
    press(&mut rt, Key::Tab);
    press_with(&mut rt, Key::Command('c'), primary());
    assert_eq!(board.text().unwrap_or_default().as_str(), "line ten");
    assert!(rt.state.bubbled.is_empty(), "the viewer took it");
}

#[test]
fn editor_diff_viewer_a_key_it_does_not_take_bubbles_to_the_window() {
    let mut rt = demo(both()[0]);
    press(&mut rt, Key::Tab);
    typed(&mut rt, "x");
    press(&mut rt, Key::Command('c'));
    assert_eq!(rt.state.bubbled, [Key::Text("x".into()), Key::Command('c')], "x is not the diff's, and Cmd-C has no selection to copy");
}

/// With the stop focused, the diff's keys drive it (rune-kit takes them from its own view's
/// stop since anomalyco/rune#4302).
#[test]
fn editor_diff_viewer_with_the_stop_focused_hunk_file_and_escape_keys_drive_the_diff() {
    let mut rt = demo(both()[0]);
    rt.state.diff.set_selection(Some(first_line()));
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.diff.selection(), None, "Escape clears the selection");
    typed(&mut rt, "]");
    for _ in 0..DIFF_REST {
        rt.frame(0.0);
    }
    assert_eq!(rt.state.diff.visible_file(), 1, "] goes to the next file");
    typed(&mut rt, "[");
    for _ in 0..DIFF_REST {
        rt.frame(0.0);
    }
    assert_eq!(rt.state.diff.visible_file(), 0, "[ back");
    typed(&mut rt, "k");
    assert_eq!(rt.state.bubbled, [Key::Text("k".into())], "at the top k has nowhere to go: it is the app's");
    rt.state.bubbled.clear();
    typed(&mut rt, "j");
    assert!(rt.state.bubbled.is_empty(), "j goes to the next hunk: {:?}", rt.state.bubbled);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.bubbled, [Key::Escape], "with nothing selected, Escape is the app's");
}

/// rune-kit scopes the keys to its view: a control inside that passes them on (a file's
/// header) drives the diff too, while one inside an annotation (a comment's card or composer)
/// leaves them to the app.
#[test]
fn editor_diff_viewer_keys_from_a_header_drive_the_diff_and_from_an_annotation_are_the_apps() {
    let mut rt = demo(both()[0]);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Tab);
    assert!(info(&rt, "diff-file-0").focused, "the second Tab is on the first file's header");
    rt.state.bubbled.clear();
    typed(&mut rt, "]");
    for _ in 0..DIFF_REST {
        rt.frame(0.0);
    }
    assert_eq!(rt.state.diff.visible_file(), 1, "] on a header inside goes to the next file");
    assert!(rt.state.bubbled.is_empty(), "{:?}", rt.state.bubbled);

    let mut rt = demo(both()[0]);
    rt.state.focusable_notes = true;
    rt.update(|s, _| s.diff.set_annotations(vec![Annotation::new(0, first_line().start, "a")]));
    settle(&mut rt);
    rt.state.diff.set_selection(Some(first_line()));
    rt.update(|_, tx| tx.focus("note-a", false));
    settle(&mut rt);
    assert!(info(&rt, "note-a").focused, "the note's control has the focus");
    rt.state.bubbled.clear();
    typed(&mut rt, "]");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.diff.visible_file(), 0, "] in a note does not move the diff");
    assert_eq!(rt.state.diff.selection(), Some(first_line()), "nor does Escape clear its selection");
    assert_eq!(rt.state.bubbled, [Key::Text("]".into()), Key::Escape], "both are the app's");
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    press_with(&mut rt, Key::Command('c'), primary());
    assert_eq!(board.text().unwrap_or_default().as_str(), "line ten", "the copy still works from a note");
}

fn shift() -> Mods {
    Mods { shift: true, ..Mods::default() }
}

/// The line the cursor is on, which must be set.
fn cursor(rt: &Runtime<Demo>) -> rune_kit::diff::DiffLine {
    rt.state.diff.cursor().expect("a line cursor")
}

/// With the stop focused the arrows move a line cursor (anomalyco/rune#4322), which the stop
/// names as its active descendant; a key from a header inside moves the focus to the stop.
#[test]
fn editor_diff_viewer_arrow_keys_move_a_line_cursor_the_stop_names() {
    let mut rt = demo(both()[0]);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Down);
    let first = cursor(&rt);
    assert_eq!(first.file, 0, "the first Down lands on the first line in sight");
    press(&mut rt, Key::Down);
    assert_eq!(cursor(&rt).at.line, first.at.line + 1, "the next Down goes one line on");
    press(&mut rt, Key::Up);
    assert_eq!(cursor(&rt), first, "Up back");
    assert!(rt.state.bubbled.is_empty(), "the diff took them: {:?}", rt.state.bubbled);
    let named = rt.state.diff.cursor_key().expect("the cursor's row");
    let n = a11y(&rt, "diff").unwrap_or_default();
    assert_eq!(n["activeDescendant"].as_str(), named.rsplit('/').next(), "the stop names the cursor's row");

    let mut rt = demo(both()[0]);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Tab);
    assert!(info(&rt, "diff-file-0").focused, "a header has the focus");
    press(&mut rt, Key::Down);
    assert!(rt.state.diff.cursor().is_some(), "Down from a header moves the cursor");
    assert_eq!(focused(&rt).as_deref(), Some("diff"), "and the focus to the stop, which shows it");
}

#[test]
fn editor_diff_viewer_shift_arrows_space_and_escape_select_lines_and_say_so() {
    let mut rt = demo(both()[0]);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Down);
    let from = cursor(&rt);
    press_with(&mut rt, Key::Down, shift());
    let to = cursor(&rt);
    let range = LineRange { file: 0, start: from.at, end: to.at };
    assert_eq!(rt.state.diff.selection(), Some(range));
    assert_eq!(rt.state.selected.last(), Some(&Some(range)), "Shift+Down says what it selected");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.selected.last(), Some(&None), "Escape says the selection is gone");
    typed(&mut rt, " ");
    assert_eq!(rt.state.selected.last(), Some(&Some(LineRange::line(0, to.at))), "Space selects the cursor's line");
    assert!(rt.state.bubbled.is_empty(), "{:?}", rt.state.bubbled);
}

#[test]
fn editor_diff_viewer_enter_comments_on_the_cursor_line_or_the_selection_holding_it() {
    let mut rt = demo(both()[0]);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Down);
    let at = cursor(&rt).at;
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.commented, [LineRange::line(0, at)], "Enter comments on the cursor's line");
    press_with(&mut rt, Key::Down, shift());
    press(&mut rt, Key::Enter);
    let range = LineRange { file: 0, start: at, end: cursor(&rt).at };
    assert_eq!(rt.state.commented.last(), Some(&range), "and on the selection that holds it");
    assert!(rt.state.bubbled.is_empty(), "{:?}", rt.state.bubbled);
}

#[test]
fn editor_diff_viewer_enter_where_the_comment_filter_says_no_is_the_apps() {
    let mut rt = demo_of(both()[0], files(), Some(1));
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Down);
    assert_eq!(cursor(&rt).file, 0, "on a file whose lines can't be commented on");
    press(&mut rt, Key::Enter);
    assert!(rt.state.commented.is_empty(), "{:?}", rt.state.commented);
    assert_eq!(rt.state.bubbled, [Key::Enter], "Enter goes on to the app");
}

/// What the stop names as its active descendant: the last part of the cursor's key.
fn named(rt: &Runtime<Demo>) -> Option<String> {
    a11y(rt, "diff").and_then(|n| n["activeDescendant"].as_str().map(str::to_owned))
}

#[test]
fn editor_diff_viewer_in_split_left_and_right_move_between_halves_the_stop_names() {
    let mut rt = demo(both()[0]);
    rt.update(|s, _| s.diff.set_mode(DiffMode::Split));
    settle(&mut rt);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Left);
    assert_eq!(cursor(&rt).at.side, Side::Old, "Left to the old half");
    assert_eq!(named(&rt).as_deref(), Some("old"), "the stop names that half");
    press(&mut rt, Key::Right);
    assert_eq!(cursor(&rt).at.side, Side::New, "Right to the new half");
    assert_eq!(named(&rt).as_deref(), Some("new"));
    assert!(rt.state.diff.cursor_key().is_some_and(|k| k.ends_with("/new")), "{:?}", rt.state.diff.cursor_key());
}

#[test]
fn editor_diff_viewer_the_stop_names_an_annotated_row_by_its_line() {
    let mut rt = demo(both()[0]);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Down);
    let at = cursor(&rt).at;
    rt.update(|s, _| s.diff.set_annotations(vec![Annotation::new(0, at, "a")]));
    settle(&mut rt);
    assert!(rt.state.diff.cursor_key().is_some_and(|k| k.ends_with("/line")), "{:?}", rt.state.diff.cursor_key());
    assert_eq!(named(&rt).as_deref(), Some("line"), "the annotated row's line, not its note");
}

/// Enter is the diff's only on the stop: on a header it is the header's, in a note the note's.
#[test]
fn editor_diff_viewer_enter_on_a_header_or_in_a_note_does_not_comment() {
    let mut rt = demo(both()[0]);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Tab);
    assert!(info(&rt, "diff-file-0").focused, "a header has the focus");
    press(&mut rt, Key::Enter);
    assert!(rt.state.commented.is_empty(), "{:?}", rt.state.commented);

    let mut rt = demo(both()[0]);
    rt.state.focusable_notes = true;
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Down);
    let at = cursor(&rt).at;
    rt.update(|s, _| s.diff.set_annotations(vec![Annotation::new(0, at, "a")]));
    settle(&mut rt);
    rt.update(|_, tx| tx.focus("note-a", false));
    settle(&mut rt);
    rt.state.bubbled.clear();
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Down);
    assert!(rt.state.commented.is_empty(), "{:?}", rt.state.commented);
    assert_eq!(cursor(&rt).at, at, "Down in a note leaves the cursor");
    assert_eq!(rt.state.bubbled, [Key::Enter, Key::Down], "both are the app's");
}

/// The elements keyed `key`, in tree order.
fn all(rt: &Runtime<Demo>, key: &str) -> Vec<rune::ElementInfo> {
    rt.elements().into_iter().filter(|e| e.key.as_deref() == Some(key) && !e.exiting).collect()
}

fn centre(e: &rune::ElementInfo) -> (f32, f32) {
    (e.rect[0] + e.rect[2] / 2.0, e.rect[1] + e.rect[3] / 2.0)
}

#[test]
fn editor_diff_viewer_folded_lines_draw_as_line_info_rows_in_the_apps_words() {
    for t in both() {
        let rt = demo(t);
        let counts: Vec<_> = all(&rt, "count").into_iter().filter_map(|e| e.text).collect();
        assert_eq!(counts[..3], ["6 unmodified lines", "83 unmodified lines", "17 unmodified lines"], "{counts:?}");
        assert!(rt.elements().iter().all(|e| !e.text.as_deref().is_some_and(|s| s.contains("unchanged lines"))), "not the Summary look");
        let (words, up) = (&all(&rt, "words")[0], &all(&rt, "Up")[0]);
        assert_eq!((words.role, words.label.as_deref()), ("button", Some("6 unmodified lines")));
        assert_eq!(up.label.as_deref(), Some("Show 6 more lines above"));
        // A range between two hunks opens from either end: two half-height buttons.
        let (down, up) = (&all(&rt, "Down")[0], &all(&rt, "Up")[1]);
        assert_eq!((down.label.as_deref(), up.label.as_deref()), (Some("Show 20 more lines below"), Some("Show 20 more lines above")));
        assert!(down.rect[3] < all(&rt, "words")[1].rect[3], "half the row each");
    }
}

#[test]
fn editor_diff_viewer_one_folded_line_is_said_in_the_singular() {
    let old = "a\nb\nc\nd\ne\n";
    let files = vec![FileDiff::from_texts("a.txt", old, "a\nb\nc\nd\nE\n")];
    let rt = demo_of(both()[0], files, None);
    let count = all(&rt, "count");
    assert_eq!(count.first().and_then(|e| e.text.as_deref()), Some("1 unmodified line"));
    assert_eq!(all(&rt, "Up")[0].label.as_deref(), Some("Show 1 more line above"));
}

#[test]
fn editor_diff_viewer_the_lines_are_named_in_the_apps_words() {
    let rt = demo(both()[0]);
    let names: Vec<_> = rt.elements().into_iter().filter(|e| e.role == "listitem").filter_map(|e| e.label).collect();
    assert_eq!(names[0], "Unchanged line 7: line 7");
    assert!(names.contains(&"Removed line 10: line 10".to_owned()) && names.contains(&"Added line 10: line ten".to_owned()), "{names:?}");
    assert!(rt.elements().iter().any(|e| e.role == "list" && e.label.as_deref() == Some("Diff")), "the list is named");
}

#[test]
fn editor_diff_viewer_a_press_on_the_plus_comments_once_on_the_hovered_line() {
    for t in both() {
        let mut rt = demo(t);
        let plus = &all(&rt, "plus")[0];
        assert_eq!((plus.role, plus.label.as_deref(), plus.opacity), ("button", Some("Comment on this line"), 0.0), "hidden until hovered");
        let (x, y) = centre(plus);
        rt.pointer_move(x - plus.rect[2], y);
        settle(&mut rt);
        assert!(all(&rt, "plus")[0].opacity > 0.0, "the hover shows it");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(&mut rt);
        assert_eq!(rt.state.commented, [LineRange::line(0, LineRef::new(Side::New, 7))], "once, for the line");
    }
}

#[test]
fn editor_diff_viewer_the_comment_filter_hides_the_plus_where_it_says_no() {
    let rt = demo_of(both()[0], files(), Some(1));
    let file_one = info(&rt, "diff-file-1").rect[1];
    let pluses = all(&rt, "plus");
    assert!(!pluses.is_empty(), "the second file's lines have one");
    assert!(pluses.iter().all(|p| p.rect[1] > file_one), "the first file's have none");
}

#[test]
fn editor_diff_viewer_a_press_on_a_line_number_selects_it_and_says_so() {
    for t in both() {
        let mut rt = demo(t);
        let number = all(&rt, "nn")[0].clone();
        let (x, y) = centre(&number);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(&mut rt);
        let line = LineRange::line(0, LineRef::new(Side::New, 7));
        assert_eq!(rt.state.diff.selection(), Some(line));
        assert_eq!(rt.state.selected.last(), Some(&Some(line)), "{:?}", rt.state.selected);
    }
}

#[test]
fn editor_diff_viewer_an_annotation_is_built_under_its_line() {
    let mut rt = demo(both()[0]);
    let at = LineRef::new(Side::New, 10);
    rt.update(|s, _| s.diff.set_annotations(vec![Annotation::new(0, at, "a")]));
    settle(&mut rt);
    assert_eq!(info(&rt, "note-a").text.as_deref(), Some("note a"));
}

#[test]
fn editor_diff_viewer_the_visible_file_is_reported_as_the_list_scrolls() {
    let mut rt = demo(both()[0]);
    assert_eq!(rt.state.seen, [0], "the first file at the start");
    rt.update(|s, tx| s.diff.scroll_to_file(1, tx));
    settle(&mut rt);
    assert_eq!(rt.state.seen.last(), Some(&1), "{:?}", rt.state.seen);
}

#[test]
fn editor_diff_viewer_comes_to_rest_under_reduce_motion_with_a_selection_and_a_jump() {
    for t in both() {
        let jump = |reduced: bool| {
            let mut rt = demo(t);
            rt.set_system_reduced_motion(reduced);
            rt.state.diff.set_selection(Some(first_line()));
            rt.update(|s, tx| s.diff.scroll_to_file(1, tx));
            let frames = settle(&mut rt);
            let top = info(&rt, "diff-file-1").rect[1] - info(&rt, "diff").rect[1];
            (frames, top, rt.state.diff.selection())
        };
        let (calm, top, selection) = jump(true);
        assert_eq!(selection, Some(first_line()), "the selection stays");
        assert!(top.abs() < 0.5, "the jump lands the file's header at the top, no {TOP_BAND} pt band off: {top}");
        // rune-kit's rows ease for about ten frames after a change whatever the setting (its
        // `diff_view` alone does, without this viewer): bounded, and the jump itself is instant.
        assert!(calm <= DIFF_REST, "at rest within {DIFF_REST} frames: {calm}");
        assert!(calm < jump(false).0, "the scroll glides when motion is on, and does not when it is off");
    }
}

/// The rect instances painted in `fill`.
fn painted(rt: &Runtime<Demo>, fill: rune::Color) -> usize {
    // The test runtime paints for a gamma-space target: sRGB-encoded, premultiplied.
    let want = fill.premul_srgb(1.0);
    rt.instances.iter().filter(|i| i.params[1] == rune::render::KIND_RECT && (0..4).all(|c| (i.fill[c] - want[c]).abs() < 1e-3)).count()
}

#[test]
fn editor_diff_viewer_find_washes_its_matches_the_active_one_stronger_and_keyed() {
    for t in both() {
        let look = CodeLook::new(t);
        let mut rt = demo(t);
        assert_eq!((painted(&rt, look.found), painted(&rt, look.found_active)), (0, 0), "no query, no wash");
        // `line 9` is in the first hunk's context, and in its second's (`line 97` to `line 99`),
        // both in sight.
        rt.update(|s, _| s.find.set_query("line 9", &s.diff));
        settle(&mut rt);
        assert_eq!(rt.state.find.find().total(), 4);
        assert_eq!((painted(&rt, look.found), painted(&rt, look.found_active)), (3, 1), "one strong, the others quiet");
        let (_, first) = rt.find("diff-found").expect("the active match is keyed");
        rt.update(|s, _| {
            s.find.step(true);
        });
        settle(&mut rt);
        assert_eq!((painted(&rt, look.found), painted(&rt, look.found_active)), (3, 1));
        assert!(rt.find("diff-found").is_some_and(|(_, y)| y > first), "the strong wash and its key move to the next");
        // `f59`: one match, in the added file far below.
        rt.update(|s, _| s.find.set_query("f59", &s.diff));
        settle(&mut rt);
        assert_eq!((painted(&rt, look.found), painted(&rt, look.found_active)), (0, 0), "not in sight, not built");
        rt.update(|s, tx| {
            if let Some((file, at)) = s.find.active_line() {
                s.diff.scroll_to_line(file, at, tx);
            }
        });
        settle(&mut rt);
        let (_, y) = rt.find("diff-found").expect("the active match, scrolled to");
        let view = info(&rt, "diff").rect;
        assert!(y > view[1] + TOP_BAND && y < view[1] + view[3], "in sight below the header: {y}");
        assert_eq!(painted(&rt, look.found_active), 1);
    }
}

#[test]
fn editor_diff_viewer_find_keys_the_active_match_on_the_side_unified_view_asks_for() {
    let t = both()[0];
    // A removed line (`line 10`, old side only), an added one (`line ten`, new side only) and an
    // unchanged one (`line 9`, both: unified asks for its new side first).
    for (query, at) in [("line 10", LineRef::new(Side::Old, 10)), ("ten", LineRef::new(Side::New, 10)), ("line 9", LineRef::new(Side::New, 9))] {
        let mut rt = demo(t);
        rt.update(|s, _| s.find.set_query(query, &s.diff));
        settle(&mut rt);
        assert_eq!(rt.state.find.active_line(), Some((0, at)), "{query}");
        assert!(rt.find("diff-found").is_some(), "{query}: the active match is keyed");
    }
}

#[test]
fn editor_diff_viewer_find_washes_an_unchanged_line_on_both_sides_in_split_keyed_once() {
    let t = both()[0];
    let look = CodeLook::new(t);
    let mut rt = demo(t);
    rt.update(|s, _| {
        s.diff.set_mode(DiffMode::Split);
        s.find.set_query("line 9", &s.diff);
    });
    settle(&mut rt);
    assert_eq!(painted(&rt, look.found_active), 2, "the old side's copy and the new side's");
    assert!(rt.find("diff-found").is_some());
}

#[test]
fn editor_diff_viewer_a_jump_to_a_last_file_that_cannot_reach_the_top_still_names_that_file() {
    const FILES: usize = 6;
    let lines = |n: usize| (1..=n).map(|n| format!("x{n}\n")).collect::<String>();
    let last = FILES - 1;
    // 30 lines are taller than the viewport; the last file's 10 are not, so it stops below the top.
    let count = |i: usize| if i == last { 10 } else { 30 };
    let many = (0..FILES).map(|i| FileDiff::between(None, Some(format!("f{i}.rs")), "", &lines(count(i)))).collect();
    let mut rt = demo_of(both()[0], many, None);
    let mut spot = FileInSight::default();
    spot.jump(last);
    rt.update(|s, tx| s.diff.scroll_to_file(last, tx));
    settle(&mut rt);
    let top = info(&rt, &format!("diff-file-{last}")).rect[1] - info(&rt, "diff").rect[1];
    assert!(top > 0.5, "the last file's header stays below the top: {top}");
    assert_eq!(rt.state.seen, [0, last - 1], "rune-kit reports the file at the top, the one before");
    for &f in &rt.state.seen[1..] {
        spot.seen(f);
    }
    assert_eq!(spot.file(), last, "the file the jump went to, not the one rune-kit reports");
}
