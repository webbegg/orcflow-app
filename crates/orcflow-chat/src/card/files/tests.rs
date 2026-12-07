use super::*;
use orcflow_ui::content::diff::{DiffState, FileDiff, diff_view};
use orcflow_ui::elements::testing::{a11y, both, click, info, inside};
use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};

const FRAME: f64 = 1.0 / 60.0;
const WINDOW: (f32, f32) = (480.0, 640.0);
const WIDTH: f32 = 400.0;
const BODY_H: f32 = 60.0;

type Sample = (&'static str, FileStatus, usize, usize);

const SAMPLE: [Sample; 3] =
    [("src/lib.rs", FileStatus::Modified, 2, 1), ("src/card/new.rs", FileStatus::Added, 12, 0), ("docs/old.md", FileStatus::Deleted, 0, 7)];

/// What a test window holds: the files, which are open, whether the card toggles, what a press
/// did, and the diffs a real view draws.
struct Demo {
    t: Theme<'static>,
    files: Vec<Sample>,
    open: Vec<usize>,
    toggles: bool,
    real: bool,
    log: Vec<usize>,
    diffs: Vec<DiffState>,
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let rows = s.files.iter().enumerate().map(|(i, &(path, status, added, removed))| {
        let row = FileRow::new(path, status).lines(added, removed);
        match (s.open.contains(&i), s.real) {
            (false, _) => row,
            (true, false) => row.diff(el().key(format!("body{i}")).w_full().h(BODY_H)),
            (true, true) => {
                let diff = diff_view(s.t, format!("dv{i}"), move |s: &Demo| &s.diffs[i], move |s: &mut Demo| &mut s.diffs[i])
                    .file_header(|_, _, _| el())
                    .build(s, s.t.k);
                row.diff(diff)
            }
        }
    });
    let mut card = FileChanges::new("c", rows.collect());
    if s.toggles {
        card = card.on_toggle(|s: &mut Demo, i, _| {
            s.log.push(i);
            match s.open.iter().position(|&o| o == i) {
                Some(at) => drop(s.open.remove(at)),
                None => s.open.push(i),
            }
        });
    }
    col().items_start().child(col().w(WIDTH).child(card.build(s.t)))
}

fn demo(t: Theme<'static>) -> Demo {
    let diffs = SAMPLE
        .iter()
        .map(|&(path, ..)| DiffState::new(vec![FileDiff::from_texts(path, "fn a() {}\nfn b() {}\n", "fn a() {}\nfn changed() {}\nfn c() {}\n")]))
        .collect();
    Demo { t, files: SAMPLE.to_vec(), open: Vec::new(), toggles: true, real: false, log: Vec::new(), diffs }
}

fn mount_demo(state: Demo) -> Runtime<Demo> {
    let dark = state.t.dark();
    let mut rt = Runtime::new(state, view, WINDOW, Env::new(dark, 2.0));
    settle(&mut rt);
    rt
}

fn mount(t: Theme<'static>) -> Runtime<Demo> {
    mount_demo(demo(t))
}

fn settle(rt: &mut Runtime<Demo>) {
    rt.frame(0.0);
    for _ in 0..600 {
        if !rt.frame(FRAME) {
            return;
        }
    }
    panic!("it does not come to rest");
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn tab(rt: &mut Runtime<Demo>) {
    rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
    settle(rt);
}

fn press(rt: &mut Runtime<Demo>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    settle(rt);
}

#[test]
fn chat_cards_files_is_a_group_named_changed_files_with_a_header_per_file() {
    for t in both() {
        let rt = mount(t);
        let card = a11y(&rt, "c").unwrap_or_default();
        assert_eq!((card["role"].as_str(), card["name"].as_str()), (Some("group"), Some("Changed files")), "{card}");
        let names = [
            "Modified src/lib.rs, 2 lines added, 1 removed",
            "Added src/card/new.rs, 12 lines added, 0 removed",
            "Deleted docs/old.md, 0 lines added, 7 removed",
        ];
        for (i, name) in names.iter().enumerate() {
            let head = a11y(&rt, &format!("c-file-{i}")).unwrap_or_default();
            assert_eq!(head["name"].as_str(), Some(*name), "{head}");
            assert_eq!(info(&rt, &format!("c-file-{i}")).rect[3], orcflow_ui::content::diff::HEIGHT, "the library's header, whole");
        }
        let card = info(&rt, "c");
        assert_eq!((card.radius, card.border_color, card.fill), (RADIUS.lg, Some(t.border_muted()), t.k.c.bg_base));
        assert!(card.clips && card.rect[2] == WIDTH);
    }
}

#[test]
fn chat_cards_files_rows_stack_in_order_with_a_hairline_between() {
    let t = both()[0];
    let rt = mount(t);
    for i in 1..SAMPLE.len() {
        let (above, rule, below) =
            (info(&rt, &format!("c-file-{}", i - 1)).rect, info(&rt, &format!("c-rule-{i}")), info(&rt, &format!("c-file-{i}")).rect);
        assert_eq!(rule.rect[1], above[1] + above[3], "the hairline under row {}", i - 1);
        assert_eq!((rule.rect[3], rule.fill), (t.hair, t.border_muted()));
        assert_eq!(below[1], rule.rect[1] + rule.rect[3], "row {i} under it");
    }
    assert!(!has(&rt, "c-rule-0"), "none above the first");
}

#[test]
fn chat_cards_files_counts_show_only_the_side_that_changed() {
    let rt = mount(both()[0]);
    assert_eq!(inside(&rt, "c-file-0", "c-file-0-stat-added").text.as_deref(), Some("+2"));
    assert_eq!(inside(&rt, "c-file-0", "c-file-0-stat-removed").text.as_deref(), Some("\u{2212}1"));
    assert!(has(&rt, "c-file-1-stat-added") && !has(&rt, "c-file-1-stat-removed"), "a new file: +N alone");
    assert!(!has(&rt, "c-file-2-stat-added") && has(&rt, "c-file-2-stat-removed"), "a deleted file: \u{2212}M alone");
}

#[test]
fn chat_cards_files_without_a_toggle_the_rows_are_plain_headers() {
    let rt = mount_demo(Demo { toggles: false, ..demo(both()[0]) });
    for i in 0..SAMPLE.len() {
        let head = info(&rt, &format!("c-file-{i}"));
        assert_eq!((head.role, head.focusable, head.expanded), ("group", false, None), "{i}");
        assert!(!has(&rt, &format!("c-file-{i}-arrow")), "no arrow to a fold that is not there");
    }
}

#[test]
fn chat_cards_files_with_a_toggle_each_header_is_a_button_that_reads_expanded_or_collapsed() {
    let mut rt = mount_demo(Demo { open: vec![1], ..demo(both()[0]) });
    for (i, open) in [(0, false), (1, true), (2, false)] {
        let head = info(&rt, &format!("c-file-{i}"));
        assert_eq!((head.role, head.focusable, head.expanded), ("button", true, Some(open)), "{i}");
        assert!(has(&rt, &format!("c-file-{i}-arrow")), "{i}: an arrow");
    }
    click(&mut rt, "c-file-0");
    assert_eq!(info(&rt, "c-file-0").expanded, Some(true));
}

#[test]
fn chat_cards_files_an_open_file_shows_its_diff_flush_beneath_its_header() {
    for t in both() {
        let mut rt = mount(t);
        assert!(!has(&rt, "c-diff-0") && !has(&rt, "body0"), "files start shut");
        click(&mut rt, "c-file-0");
        assert_eq!(rt.state.log, [0], "the press says which file");
        let (head, rule, body, diff) = (info(&rt, "c-file-0").rect, info(&rt, "c-diff-rule-0"), info(&rt, "c-diff-0"), info(&rt, "body0").rect);
        assert_eq!(rule.rect[1], head[1] + head[3], "a hairline right under the header");
        assert_eq!((rule.rect[3], rule.fill), (t.hair, t.border_muted()));
        assert_eq!(body.rect[1], rule.rect[1] + rule.rect[3], "the diff flush under it");
        assert_eq!((body.fill, body.rect[2], diff[3]), (t.k.c.layer_01, WIDTH - 2.0 * t.hair, BODY_H), "on layer 1, the app's diff inside");
        settle(&mut rt);
        let (next_rule, next) = (info(&rt, "c-rule-1").rect, info(&rt, "c-file-1").rect);
        assert_eq!(next_rule[1], body.rect[1] + body.rect[3], "the next row follows the diff");
        assert!(next[1] > next_rule[1]);
        click(&mut rt, "c-file-0");
        assert_eq!(rt.state.log, [0, 0]);
        assert!(!has(&rt, "c-diff-0") && !has(&rt, "body0"), "pressed again, it shuts");
        assert_eq!(info(&rt, "c-file-0").expanded, Some(false));
    }
}

#[test]
fn chat_cards_files_several_files_can_be_open_at_once() {
    let mut rt = mount(both()[0]);
    click(&mut rt, "c-file-2");
    click(&mut rt, "c-file-0");
    settle(&mut rt);
    assert_eq!(rt.state.log, [2, 0]);
    assert!(has(&rt, "body0") && has(&rt, "body2") && !has(&rt, "body1"));
    assert!(info(&rt, "body0").rect[1] < info(&rt, "c-file-1").rect[1] && info(&rt, "c-file-1").rect[1] < info(&rt, "c-file-2").rect[1]);
}

#[test]
fn chat_cards_files_toggle_by_keyboard() {
    let mut rt = mount(both()[0]);
    tab(&mut rt);
    assert!(info(&rt, "c-file-0").focused, "the first header is the first stop");
    press(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.log, [0]);
    assert!(has(&rt, "body0"));
    tab(&mut rt);
    assert!(info(&rt, "c-file-1").focused, "the open diff is no stop of ours: the next header is");
    press(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.log, [0, 1]);
}

#[test]
fn chat_cards_files_an_open_file_draws_the_librarys_diff_view_without_a_second_header() {
    for t in both() {
        let mut rt = mount_demo(Demo { real: true, ..demo(t) });
        click(&mut rt, "c-file-0");
        let view = info(&rt, "dv0");
        assert!(view.rect[3] > 0.0 && view.rect[3] <= DIFF_H, "the view fills the box its diff makes: {}", view.rect[3]);
        assert!(!has(&rt, "dv0-file-0"), "the row is the header: the view's own is left out");
        let words = rt.elements().into_iter().filter(|e| e.path.starts_with(&view.path)).filter_map(|e| e.text).collect::<Vec<_>>().join("\n");
        assert!(words.contains("changed"), "the changed line is drawn: {words:?}");
        let (head, body) = (info(&rt, "c-file-0").rect, info(&rt, "c-diff-0"));
        assert!(
            body.rect[1] >= head[1] + head[3] && view.rect[1] + KIT_HEADER_H == body.rect[1],
            "the view sits in the body, its header row above it"
        );
    }
}

/// A diff of `lines` lines, every one changed: `2 * lines` rows once the old lines are counted.
fn changed(lines: usize) -> FileDiff {
    changed_at("src/big.rs", lines)
}

/// [`changed`], of the file at `path`.
fn changed_at(path: &str, lines: usize) -> FileDiff {
    let old: String = (0..lines).map(|i| format!("let old_{i} = {i};\n")).collect();
    let new: String = (0..lines).map(|i| format!("let new_{i} = {i};\n")).collect();
    FileDiff::from_texts(path, &old, &new)
}

/// The vertical extent `[top, bottom]` of the diff lines drawn inside the box keyed `key`.
fn lines_in(rt: &Runtime<Demo>, key: &str) -> Option<[f32; 2]> {
    let path = info(rt, key).path;
    let rows = rt.elements().into_iter().filter(|e| e.role == "listitem" && e.path.starts_with(&path) && !e.exiting);
    rows.map(|e| [e.rect[1], e.rect[1] + e.rect[3]]).reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
}

/// A window with file 0 holding a diff of `lines` changed lines, open.
fn open_diff(t: Theme<'static>, lines: usize) -> Runtime<Demo> {
    let mut state = Demo { real: true, ..demo(t) };
    state.diffs[0] = DiffState::new(vec![changed(lines)]);
    let mut rt = mount_demo(state);
    click(&mut rt, "c-file-0");
    settle(&mut rt);
    rt
}

#[test]
fn chat_cards_files_a_short_diffs_box_is_its_own_height() {
    for t in both() {
        // Two changed lines are four rows (each old line, then its new one): 80 pt.
        let rt = open_diff(t, 2);
        let body = info(&rt, "c-diff-0").rect;
        assert!(body[3] > 0.0 && body[3] < DIFF_H, "a short diff's box is shorter than {DIFF_H}: {}", body[3]);
        let [top, bottom] = lines_in(&rt, "c-diff-0").expect("its lines are drawn");
        assert_eq!((top, bottom), (body[1], body[1] + body[3]), "its lines fill the box: no blank band above or below them");
        let view = info(&rt, "dv0").rect;
        assert_eq!((view[1], view[3]), (body[1] - KIT_HEADER_H, body[3] + KIT_HEADER_H), "the view's empty header row stands above the box");
        assert!(info(&rt, "c-rule-1").rect[1] == body[1] + body[3], "the next row follows the box");
    }
}

#[test]
fn chat_cards_files_a_diff_holding_two_files_keeps_the_later_files_header_band_and_loses_no_line() {
    for t in both() {
        let one = info(&open_diff(t, 2), "c-diff-0").rect[3];
        let mut state = Demo { real: true, ..demo(t) };
        state.diffs[0] = DiffState::new(vec![changed_at("src/a.rs", 2), changed_at("src/b.rs", 2)]);
        let mut rt = mount_demo(state);
        click(&mut rt, "c-file-0");
        settle(&mut rt);
        let body = info(&rt, "c-diff-0").rect;
        // Only the first file's header row is hidden above the box; the second's stands between the
        // files as the empty band rune-kit lays there (a row's diff is meant to hold one file).
        assert_eq!(body[3], 2.0 * one + KIT_HEADER_H, "two files' lines and one band");
        let [top, bottom] = lines_in(&rt, "c-diff-0").expect("its lines are drawn");
        assert_eq!((top, bottom), (body[1], body[1] + body[3]), "no line is cut off, top or bottom");
    }
}

#[test]
fn chat_cards_files_a_long_diffs_box_stops_at_diff_h_and_scrolls() {
    for t in both() {
        let mut rt = open_diff(t, 200);
        let body = info(&rt, "c-diff-0").rect;
        assert_eq!(body[3], DIFF_H, "a 200-line diff's box is {DIFF_H}");
        assert_eq!(lines_in(&rt, "c-diff-0").map(|l| l[0]), Some(body[1]), "the first line is flush under the row's hairline");
        assert!(info(&rt, "c-diff-0").clips);
        // Wheeling scrolls the lines inside the box; the box stays.
        let first = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("df0.o1")).map(|e| e.rect[1]);
        rt.wheel(body[0] + 50.0, body[1] + 50.0, -120.0);
        settle(&mut rt);
        assert_eq!(info(&rt, "c-diff-0").rect, body, "the box holds");
        let after = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("df0.o1")).map(|e| e.rect[1]);
        assert!(after.is_none() || after < first, "the lines moved up inside it: {first:?} -> {after:?}");
    }
}

#[test]
fn chat_cards_files_the_fit_is_the_rows_without_the_views_header_row_up_to_diff_h() {
    assert_eq!(fit(None), DIFF_H, "until the rows are laid out");
    assert_eq!(fit(Some(KIT_HEADER_H)), 0.0, "a diff with no lines");
    assert_eq!(fit(Some(KIT_HEADER_H + 100.0)), 100.0);
    assert_eq!(fit(Some(KIT_HEADER_H + DIFF_H)), DIFF_H);
    assert_eq!(fit(Some(KIT_HEADER_H + 4000.0)), DIFF_H, "a long diff stops at DIFF_H");
    assert_eq!(fit(Some(10.0)), 0.0, "never negative");
}

#[test]
fn chat_cards_files_with_no_files_the_card_is_empty() {
    let rt = mount_demo(Demo { files: Vec::new(), ..demo(both()[0]) });
    assert!(has(&rt, "c") && !has(&rt, "c-file-0") && !has(&rt, "c-rule-1"));
}

#[test]
fn chat_cards_files_a_row_knows_its_counts_and_whether_it_is_open() {
    let row = FileRow::new("a.rs", FileStatus::Added).lines(3, 1);
    assert_eq!((row.counts(), row.is_open()), ((3, 1), false));
    assert!(row.diff(el()).is_open());
}
