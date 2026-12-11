use super::*;
use rune::{Cx, Env, Runtime, col};
use sleipnir_ui::content::diff::FileDiff;
use sleipnir_ui::elements::testing::{a11y, both, click, info, states};

/// The window the toolbar sits in.
const WIN: (f32, f32) = (640.0, 120.0);
/// Frames of 1/60 s the rest check allows.
const FRAME: f64 = 1.0 / 60.0;
const SETTLE: usize = 120;

/// The window's state: the theme, what the toolbar is given, and what its callbacks did.
struct Demo {
    t: Theme<'static>,
    mode: DiffMode,
    wrap: bool,
    visible: usize,
    count: usize,
    folded: bool,
    wired: bool,
    rtl: bool,
    log: Vec<String>,
}

fn demo(t: Theme<'static>) -> Demo {
    Demo { t, mode: DiffMode::Unified, wrap: false, visible: 1, count: 5, folded: false, wired: true, rtl: false, log: Vec::new() }
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let mut bar = DiffToolbar::new("tb").mode(s.mode).wrap(s.wrap).file(s.visible, s.count).all_collapsed(s.folded);
    if s.wired {
        bar = bar
            .on_mode(|s: &mut Demo, mode, _: &mut Tx| s.log.push(format!("mode {mode:?}")))
            .on_wrap(|s: &mut Demo, wrap, _: &mut Tx| s.log.push(format!("wrap {wrap}")))
            .on_file(|s: &mut Demo, forward, _: &mut Tx| s.log.push(format!("file {forward}")))
            .on_fold_all(|s: &mut Demo, collapse, _: &mut Tx| s.log.push(format!("fold {collapse}")));
    }
    col().key("window").w_full().h_full().child(bar.build_in(s.t, s.rtl))
}

fn mount(state: Demo) -> Runtime<Demo> {
    let t = state.t;
    let mut rt = Runtime::new(state, view, WIN, Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn has<S>(rt: &Runtime<S>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

/// A diff of `n` files, each changed.
fn diff(n: usize) -> DiffState {
    DiffState::new((0..n).map(|i| FileDiff::from_texts(format!("f{i}.rs"), "a\n", "b\n")).collect())
}

#[test]
fn editor_diff_toolbar_file_position_counts_from_one_and_clamps() {
    let cases = [
        (0, 0, None),
        (3, 0, None),
        (0, 1, Some((1, 1))),
        (5, 1, Some((1, 1))),
        (0, 5, Some((1, 5))),
        (1, 5, Some((2, 5))),
        (4, 5, Some((5, 5))),
        (9, 5, Some((5, 5))),
    ];
    for (visible, count, want) in cases {
        assert_eq!(file_position(visible, count), want, "{visible} of {count}");
    }
}

#[test]
fn editor_diff_toolbar_step_file_wraps_and_goes_nowhere_with_fewer_than_two() {
    let cases = [
        (0, 0, true, None),
        (0, 0, false, None),
        (0, 1, true, None),
        (0, 1, false, None),
        (0, 2, true, Some(1)),
        (0, 2, false, Some(1)),
        (1, 5, true, Some(2)),
        (1, 5, false, Some(0)),
        (4, 5, true, Some(0)),
        (0, 5, false, Some(4)),
        (9, 5, true, Some(0)),
        (9, 5, false, Some(3)),
    ];
    for (visible, count, forward, want) in cases {
        assert_eq!(step_file(visible, count, forward), want, "{visible} of {count} forward {forward}");
    }
}

/// A `FileInSight` at `file`, at rest.
fn spot_at(file: usize) -> FileInSight {
    let mut spot = FileInSight::default();
    spot.seen(file);
    spot
}

#[test]
fn editor_diff_toolbar_file_in_sight_follows_reports_at_rest() {
    let mut spot = FileInSight::default();
    assert_eq!(spot.file(), 0);
    for f in [3, 1, 4] {
        spot.seen(f);
        assert_eq!(spot.file(), f);
    }
}

#[test]
fn editor_diff_toolbar_file_in_sight_keeps_a_jumps_file_through_reports_on_the_way() {
    for (from, to, way) in [(0, 5, [1, 3, 4]), (5, 0, [4, 2, 1])] {
        let mut spot = spot_at(from);
        spot.jump(to);
        for f in way {
            spot.seen(f);
            assert_eq!(spot.file(), to, "{from} to {to}, past {f}");
        }
        // Back the way it came: the reader scrolls, and what is in sight shows again.
        spot.seen(way[1]);
        assert_eq!(spot.file(), way[1], "{from} to {to}, back to {}", way[1]);
    }
}

#[test]
fn editor_diff_toolbar_file_in_sight_lets_go_of_a_jump_that_arrives_or_is_left() {
    let mut spot = spot_at(1);
    spot.jump(4);
    spot.seen(4);
    spot.seen(3);
    assert_eq!(spot.file(), 3, "once arrived, a report is the reader's");
    let mut spot = spot_at(1);
    spot.jump(4);
    spot.seen(0);
    assert_eq!(spot.file(), 0, "a report outside the way is the reader's");
    let mut spot = spot_at(2);
    spot.jump(2);
    spot.seen(3);
    assert_eq!(spot.file(), 3, "a jump to the file already in sight holds nothing");
}

#[test]
fn editor_diff_toolbar_file_in_sight_counts_a_jump_from_the_file_reported_at_the_top() {
    // The last two files too short to reach the top: a jump to 5 leaves 3 at the top. Back to
    // 3, which rune-kit does not report again (it is still at the top): nothing is held, and the
    // reader scrolling to 4 shows.
    let mut spot = spot_at(0);
    spot.jump(5);
    spot.seen(3);
    assert_eq!(spot.file(), 5);
    spot.jump(3);
    spot.seen(4);
    assert_eq!(spot.file(), 4, "the reader's scroll, not a report on the way");

    // A second jump on the way of the first starts from the file at the top, not from the
    // first jump's file: the glide's reports are on its way too.
    let mut spot = spot_at(0);
    spot.jump(4);
    spot.seen(1);
    spot.jump(3);
    spot.seen(2);
    assert_eq!(spot.file(), 3, "0 to 4, then 3 from 1: 2 is on the way");
    spot.seen(3);
    spot.seen(2);
    assert_eq!(spot.file(), 2, "arrived, then the reader's");
}

#[test]
fn editor_diff_toolbar_file_in_sight_holds_a_jump_to_the_next_file_through_a_report_of_the_one_it_left() {
    // The last file too short to reach the top: a jump to it from the one before may report
    // the one before (as it was).
    let mut spot = spot_at(4);
    spot.jump(5);
    spot.seen(4);
    assert_eq!(spot.file(), 5);
    spot.seen(3);
    assert_eq!(spot.file(), 3, "away from it: the reader's");
}

#[test]
fn editor_diff_toolbar_all_collapsed_is_true_only_with_a_file_and_every_file_folded() {
    assert!(!all_collapsed(&diff(0)), "no files folds nothing");
    let mut state = diff(3);
    assert!(!all_collapsed(&state));
    state.set_collapsed(0, true);
    state.set_collapsed(1, true);
    assert!(!all_collapsed(&state), "two of three");
    state.set_collapsed(2, true);
    assert!(all_collapsed(&state));
    state.set_collapsed(1, false);
    assert!(!all_collapsed(&state));
}

#[test]
fn editor_diff_toolbar_set_all_collapsed_folds_and_opens_every_file() {
    let mut state = diff(3);
    state.set_collapsed(1, true);
    set_all_collapsed(&mut state, true);
    assert!((0..3).all(|i| state.collapsed(i)));
    assert!(all_collapsed(&state));
    set_all_collapsed(&mut state, false);
    assert!((0..3).all(|i| !state.collapsed(i)));
    let mut none = diff(0);
    set_all_collapsed(&mut none, true);
    assert!(!all_collapsed(&none));
}

#[test]
fn editor_diff_toolbar_is_a_named_toolbar_and_each_control_is_named_once() {
    let controls = [
        ("tb-unified", "button", "Unified"),
        ("tb-split", "button", "Split"),
        ("tb-wrap", "button", "Wrap lines"),
        ("tb-previous", "button", "Previous file"),
        ("tb-next", "button", "Next file"),
        ("tb-fold", "button", "Collapse all"),
    ];
    for t in both() {
        let rt = mount(demo(t));
        let bar = info(&rt, "tb");
        assert_eq!((bar.role, bar.label.as_deref()), ("toolbar", Some("Diff options")));
        assert!(a11y(&rt, "tb").is_some());
        let layout = info(&rt, "tb-layout");
        assert_eq!((layout.role, layout.label.as_deref()), ("group", Some("Layout")));
        for (key, role, name) in controls {
            let b = info(&rt, key);
            assert_eq!((b.role, b.label.as_deref(), b.focusable), (role, Some(name), true), "{key}");
            assert!(a11y(&rt, key).is_some(), "{key} is in the accessibility tree");
            let named = rt.elements().iter().filter(|e| e.label.as_deref() == Some(name) && !e.exiting).count();
            assert_eq!(named, 1, "{name} is one name: {named}");
        }
        assert!(has(&rt, "tb-position"));
    }
}

#[test]
fn editor_diff_toolbar_is_a_32_pt_row_across_its_parent() {
    for t in both() {
        let rt = mount(demo(t));
        let (window, bar) = (info(&rt, "window").rect, info(&rt, "tb").rect);
        assert_eq!(bar[3], 32.0);
        assert_eq!(TOOLBAR_H, 32.0);
        assert_eq!(bar[2], window[2], "the row spans the window");
        for key in ["tb-layout", "tb-wrap", "tb-position", "tb-previous", "tb-next", "tb-fold"] {
            let r = info(&rt, key).rect;
            assert!(r[1] >= bar[1] && r[1] + r[3] <= bar[1] + bar[3], "{key} sits inside the row: {r:?} in {bar:?}");
        }
    }
}

#[test]
fn editor_diff_toolbar_pressing_a_layout_button_runs_on_mode_with_its_mode_once() {
    for t in both() {
        let mut rt = mount(demo(t));
        click(&mut rt, "tb-split");
        assert_eq!(rt.state.log, ["mode Split"]);
        rt.update(|s, _| s.mode = DiffMode::Split);
        rt.frame(0.0);
        click(&mut rt, "tb-unified");
        assert_eq!(rt.state.log, ["mode Split", "mode Unified"]);
    }
}

#[test]
fn editor_diff_toolbar_the_current_layout_reads_as_pressed() {
    for mode in [DiffMode::Unified, DiffMode::Split] {
        let rt = mount(Demo { mode, ..demo(both()[0]) });
        let (unified, split) = (states(&rt, "tb-unified"), states(&rt, "tb-split"));
        assert_eq!(unified.contains("unchecked"), mode != DiffMode::Unified, "{unified}");
        assert_eq!(split.contains("unchecked"), mode != DiffMode::Split, "{split}");
    }
}

#[test]
fn editor_diff_toolbar_wrap_toggles_to_the_opposite_value_and_reads_as_pressed() {
    for t in both() {
        let mut rt = mount(demo(t));
        assert!(states(&rt, "tb-wrap").contains("unchecked"), "{}", states(&rt, "tb-wrap"));
        click(&mut rt, "tb-wrap");
        assert_eq!(rt.state.log, ["wrap true"]);
        rt.update(|s, _| s.wrap = true);
        rt.frame(0.0);
        assert!(!states(&rt, "tb-wrap").contains("unchecked") && states(&rt, "tb-wrap").contains("checked"), "{}", states(&rt, "tb-wrap"));
        click(&mut rt, "tb-wrap");
        assert_eq!(rt.state.log, ["wrap true", "wrap false"]);
    }
}

#[test]
fn editor_diff_toolbar_previous_and_next_run_on_file_with_the_direction() {
    for t in both() {
        let mut rt = mount(demo(t));
        click(&mut rt, "tb-next");
        click(&mut rt, "tb-previous");
        assert_eq!(rt.state.log, ["file true", "file false"]);
    }
}

#[test]
fn editor_diff_toolbar_fold_all_flips_with_what_the_files_are() {
    for t in both() {
        let mut rt = mount(demo(t));
        assert_eq!(info(&rt, "tb-fold").label.as_deref(), Some("Collapse all"));
        click(&mut rt, "tb-fold");
        rt.update(|s, _| s.folded = true);
        rt.frame(0.0);
        assert_eq!(info(&rt, "tb-fold").label.as_deref(), Some("Expand all"));
        click(&mut rt, "tb-fold");
        assert_eq!(rt.state.log, ["fold true", "fold false"]);
    }
}

#[test]
fn editor_diff_toolbar_the_position_reads_file_n_of_total() {
    let rt = mount(demo(both()[0]));
    assert_eq!(info(&rt, "tb-position").text.as_deref(), Some("File 2 of 5"));
    let last = mount(Demo { visible: 40, ..demo(both()[1]) });
    assert_eq!(info(&last, "tb-position").text.as_deref(), Some("File 5 of 5"), "past the end is the last file");
}

#[test]
fn editor_diff_toolbar_with_one_file_the_position_shows_and_previous_and_next_are_off() {
    let mut rt = mount(Demo { visible: 0, count: 1, ..demo(both()[0]) });
    assert_eq!(info(&rt, "tb-position").text.as_deref(), Some("File 1 of 1"));
    for key in ["tb-previous", "tb-next"] {
        assert!(!info(&rt, key).focusable, "{key} is not a Tab stop");
        click(&mut rt, key);
    }
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
    click(&mut rt, "tb-fold");
    assert_eq!(rt.state.log, ["fold true"], "one file can still fold");
}

#[test]
fn editor_diff_toolbar_with_no_files_the_position_hides_and_the_file_and_fold_buttons_are_off() {
    let mut rt = mount(Demo { visible: 0, count: 0, ..demo(both()[0]) });
    assert!(!has(&rt, "tb-position"));
    for key in ["tb-previous", "tb-next", "tb-fold"] {
        assert!(!info(&rt, key).focusable, "{key}");
        click(&mut rt, key);
    }
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
    for key in ["tb-unified", "tb-split", "tb-wrap"] {
        assert!(info(&rt, key).focusable, "{key} still works with no files");
    }
}

#[test]
fn editor_diff_toolbar_a_control_without_a_callback_is_off_and_does_nothing() {
    for t in both() {
        let mut rt = mount(Demo { wired: false, ..demo(t) });
        for key in ["tb-unified", "tb-split", "tb-wrap", "tb-previous", "tb-next", "tb-fold"] {
            assert!(!info(&rt, key).focusable, "{key} is not a Tab stop");
            click(&mut rt, key);
        }
        assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
        assert_eq!(info(&rt, "tb-position").text.as_deref(), Some("File 2 of 5"), "it still says where it is");
    }
}

#[test]
fn editor_diff_toolbar_a_right_to_left_locale_mirrors_the_row() {
    let order = ["tb-layout", "tb-wrap", "tb-position", "tb-previous", "tb-next", "tb-fold"];
    for t in both() {
        let ltr = mount(Demo { rtl: false, ..demo(t) });
        let rtl = mount(Demo { rtl: true, ..demo(t) });
        let xs = |rt: &Runtime<Demo>| order.map(|k| info(rt, k).rect[0]);
        let (a, b) = (xs(&ltr), xs(&rtl));
        assert!(a.windows(2).all(|w| w[0] < w[1]), "left to right: {a:?}");
        assert!(b.windows(2).all(|w| w[0] > w[1]), "right to left: {b:?}");
        assert_eq!(info(&ltr, "tb").rect, info(&rtl, "tb").rect, "the row itself does not move");
    }
}

#[test]
fn editor_diff_toolbar_builds_for_the_locale_it_is_in() {
    assert!(!rtl());
    let rt = mount(demo(both()[0]));
    assert!(info(&rt, "tb-layout").rect[0] < info(&rt, "tb-fold").rect[0]);
}

#[test]
fn editor_diff_toolbar_under_reduce_motion_comes_to_rest_at_once() {
    for wired in [false, true] {
        for t in both() {
            let mut rt = mount(Demo { wired, ..demo(t) });
            rt.set_system_reduced_motion(true);
            let moving = (0..SETTLE).map(|_| rt.frame(FRAME)).filter(|&drew| drew).count();
            assert!(moving < 30, "wired {wired}: {moving} of {SETTLE} frames moved");
        }
    }
}
