use super::*;
use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, el};
use sleipnir_ui::content::diff::FileStatus;
use sleipnir_ui::elements::testing::{a11y, both, click, info};

const FRAME: f64 = 1.0 / 60.0;
const WINDOW: (f32, f32) = (480.0, 640.0);
const WIDTH: f32 = 420.0;

/// What a test window holds: how many files the turn changed, the app's flags and what its
/// presses did.
struct Demo {
    t: Theme<'static>,
    count: usize,
    show_all: bool,
    open: Vec<usize>,
    log: Vec<String>,
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let rows = (0..s.count)
        .map(|i| {
            let row = FileRow::new(format!("src/file{i}.rs"), FileStatus::Modified).lines(i + 1, 1);
            if s.open.contains(&i) { row.diff(el().key(format!("body{i}")).w_full().h(40.0)) } else { row }
        })
        .collect();
    let diff = TurnDiff::new("td", rows)
        .show_all(s.show_all)
        .on_show_all(|s: &mut Demo, _: &mut Tx| {
            s.log.push("all".into());
            s.show_all = !s.show_all;
        })
        .on_toggle(|s: &mut Demo, i, _| {
            s.log.push(format!("file {i}"));
            s.open.push(i);
        });
    col().items_start().child(col().w(WIDTH).child(diff.build(s.t)))
}

fn mount_with(t: Theme<'static>, count: usize) -> Runtime<Demo> {
    let state = Demo { t, count, show_all: false, open: Vec::new(), log: Vec::new() };
    let mut rt = Runtime::new(state, view, WINDOW, Env::new(t.dark(), 2.0));
    settle(&mut rt);
    rt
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

fn rows(rt: &Runtime<Demo>) -> usize {
    (0..20).filter(|i| has(rt, &format!("td-files-file-{i}"))).count()
}

#[test]
fn chat_cards_turn_diff_shown_is_the_first_five_until_all_are_asked_for() {
    assert_eq!(FILES_SHOWN, 5);
    for (total, all, want) in [(0, false, 0), (3, false, 3), (5, false, 5), (6, false, 5), (7, false, 5), (7, true, 7), (3, true, 3)] {
        assert_eq!(TurnDiff::shown(total, all), want, "{total} files, all {all}");
    }
    assert_eq!([4, 5, 6].map(TurnDiff::has_more), [false, false, true]);
}

#[test]
fn chat_cards_turn_diff_title_counts_the_files() {
    assert_eq!(TurnDiff::title(1), "1 changed file");
    assert_eq!(TurnDiff::title(2), "2 changed files");
    assert_eq!(TurnDiff::title(7), "7 changed files");
}

#[test]
fn chat_cards_turn_diff_says_n_changed_files_with_the_sums_of_all_of_them() {
    for t in both() {
        let rt = mount_with(t, 7);
        let title = info(&rt, "td-title");
        assert_eq!((title.text.as_deref(), title.text_color), (Some("7 changed files"), Some(t.text())));
        assert_eq!(title.text_style.map(|s| s.weight), Some(t.font(TextRole::Strong).weight));
        // File i adds i + 1 lines and removes 1: all seven, though only five show.
        let (added, removed) = ((1..=7).sum::<usize>(), 7);
        assert_eq!(info(&rt, "td-stat-added").text.as_deref(), Some(format!("+{added}").as_str()));
        assert_eq!(info(&rt, "td-stat-removed").text.as_deref(), Some(format!("\u{2212}{removed}").as_str()));
        assert_eq!(a11y(&rt, "td-stat").unwrap_or_default()["name"], format!("{added} lines added, {removed} removed"));
        let group = a11y(&rt, "td").unwrap_or_default();
        assert_eq!((group["role"].as_str(), group["name"].as_str()), (Some("group"), Some("7 changed files")), "{group}");
        assert!(info(&rt, "td-title").rect[0] < info(&rt, "td-stat").rect[0], "the title, then the sums");
    }
}

#[test]
fn chat_cards_turn_diff_one_file_is_singular() {
    let rt = mount_with(both()[0], 1);
    assert_eq!(info(&rt, "td-title").text.as_deref(), Some("1 changed file"));
}

#[test]
fn chat_cards_turn_diff_seven_files_show_five_and_a_link_for_all() {
    for t in both() {
        let rt = mount_with(t, 7);
        assert_eq!(rows(&rt), FILES_SHOWN);
        assert!(!has(&rt, "td-files-file-5") && !has(&rt, "td-files-file-6"));
        let link = info(&rt, "td-all");
        assert_eq!((link.role, link.label.as_deref()), ("link", Some("Show all 7")));
        assert!(link.focusable);
        let (title, files) = (info(&rt, "td-title").rect, info(&rt, "td-files").rect);
        assert!(link.rect[0] > title[0] && link.rect[0] + link.rect[2] <= title[0] + WIDTH, "the link at the end of the header");
        assert!(link.rect[1] + link.rect[3] <= files[1], "above the card");
        assert_eq!(files[2], WIDTH, "the card spans the width");
    }
}

#[test]
fn chat_cards_turn_diff_show_all_asks_the_app_and_the_flag_shows_the_rest_then_show_less() {
    let mut rt = mount_with(both()[0], 7);
    click(&mut rt, "td-all");
    settle(&mut rt);
    assert_eq!(rt.state.log, ["all"]);
    assert_eq!(rows(&rt), 7, "all of them");
    assert_eq!(info(&rt, "td-all").label.as_deref(), Some("Show less"));
    click(&mut rt, "td-all");
    settle(&mut rt);
    assert_eq!((rows(&rt), info(&rt, "td-all").label.clone()), (5, Some("Show all 7".to_owned())));
}

#[test]
fn chat_cards_turn_diff_five_files_or_fewer_have_no_link() {
    for count in [1, 3, 5] {
        let rt = mount_with(both()[0], count);
        assert!(!has(&rt, "td-all"), "{count} files");
        assert_eq!(rows(&rt), count);
    }
}

#[test]
fn chat_cards_turn_diff_a_header_press_says_which_file_among_all() {
    let mut rt = mount_with(both()[0], 7);
    click(&mut rt, "td-files-file-3");
    assert_eq!(rt.state.log, ["file 3"]);
    assert!(has(&rt, "body3"), "the app opened it");
    rt.update(|s, _| s.show_all = true);
    settle(&mut rt);
    click(&mut rt, "td-files-file-6");
    assert_eq!(rt.state.log, ["file 3", "file 6"], "an index past the first five once all show");
}

#[test]
fn chat_cards_turn_diff_show_all_by_keyboard() {
    let mut rt = mount_with(both()[0], 7);
    rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
    settle(&mut rt);
    assert!(info(&rt, "td-all").focused, "the link comes first, above the card");
    rt.key(KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() });
    settle(&mut rt);
    assert_eq!(rt.state.log, ["all"]);
    assert_eq!(rows(&rt), 7);
}

#[test]
fn chat_cards_turn_diff_with_no_files_says_nothing() {
    let rt = mount_with(both()[0], 0);
    assert!(has(&rt, "td") && !has(&rt, "td-title") && !has(&rt, "td-files") && !has(&rt, "td-all"));
}
