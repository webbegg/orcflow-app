use std::cell::{Cell, RefCell};

use super::*;
use rune::{Mods, Runtime};
use sleipnir_ui::elements::Link;
use sleipnir_ui::elements::testing::{Layered, a11y, both, click, info, mount_layered};

const WIN: [f32; 2] = [480.0, 360.0];

thread_local! {
    /// The app's state: the row lit, how many rows there are, and what the callbacks saw.
    static LIT: RefCell<Option<String>> = const { RefCell::new(None) };
    static COUNT: Cell<usize> = const { Cell::new(3) };
    static ACTIONS: Cell<usize> = const { Cell::new(3) };
    static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CLOSABLE: Cell<bool> = const { Cell::new(true) };
}

fn reset(count: usize, lit: Option<&str>) {
    COUNT.with(|c| c.set(count));
    ACTIONS.with(|c| c.set(3));
    CLOSABLE.with(|c| c.set(true));
    LIT.with(|l| *l.borrow_mut() = lit.map(str::to_owned));
    SEEN.with(|s| s.borrow_mut().clear());
}

fn seen() -> Vec<String> {
    SEEN.with(|s| s.borrow().clone())
}

fn note(what: String) {
    SEEN.with(|s| s.borrow_mut().push(what));
}

fn rows(n: usize) -> Vec<PreviewRow> {
    (0..n)
        .map(|i| {
            let row = PreviewRow::new(format!("r{i}"), format!("Row {i}")).kind("Text").age(format!("{i}m"));
            match i % 3 {
                0 => row.icon(&icons::OUTLINE_TEXT),
                1 => row.thumbnail(el().key(format!("thumb{i}")).size(200.0, 100.0)),
                _ => row.icon(&icons::CODE),
            }
        })
        .collect()
}

fn palette(t: Theme<'static>) -> PreviewPalette {
    let mut p = PreviewPalette::new("pal", "Clipboard")
        .rows(rows(COUNT.with(Cell::get)))
        .highlighted(LIT.with(|l| l.borrow().clone()).as_deref())
        .preview(el().key("body").size(120.0, 40.0))
        .trailing(Link::new("Show all").build(t).key("more"))
        .window(WIN)
        .on_highlight(|_: &mut Layered, id: &str, _: &mut Tx| {
            LIT.with(|l| *l.borrow_mut() = Some(id.to_owned()));
            note(format!("light {id}"));
        });
    for label in ["Paste", "Copy", "Open"].into_iter().take(ACTIONS.with(Cell::get)) {
        p = p.action(label, move |_: &mut Layered, id: &str, _: &mut Tx| note(format!("{label} {id}")));
    }
    if CLOSABLE.with(Cell::get) {
        p = p.on_close(|_: &mut Layered, _: &mut Tx| note("close".into()));
    }
    p
}

fn view(s: &Layered, layer: &mut Vec<El>) -> El {
    if s.open {
        palette(s.t).build(s.t, layer);
    }
    el().key("page").size(10.0, 10.0)
}

fn mounted(t: Theme<'static>, count: usize, lit: Option<&str>) -> Runtime<Layered> {
    reset(count, lit);
    mount_layered(t, view)
}

fn key(rt: &mut Runtime<Layered>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    rt.frame(0.0);
}

fn has(rt: &Runtime<Layered>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn whole(rt: &Runtime<Layered>, key: &str) -> bool {
    let e = info(rt, key);
    e.visible[3] >= e.rect[3] - 0.5
}

#[test]
fn blocks_preview_palette_step_moves_one_and_clamps_at_both_ends() {
    // (at, delta, len, want)
    let cases: [(usize, isize, usize, usize); 10] = [
        (0, 1, 3, 1),
        (1, 1, 3, 2),
        (2, 1, 3, 2),
        (2, -1, 3, 1),
        (0, -1, 3, 0),
        (0, 1, 1, 0),
        (0, 1, 0, 0),
        (5, 1, 0, 0),
        (9, 1, 3, 2),
        (9, -1, 3, 1),
    ];
    for (at, delta, len, want) in cases {
        assert_eq!(step(at, delta, len), want, "step({at}, {delta}, {len})");
    }
}

#[test]
fn blocks_preview_palette_a_row_reads_as_one_line_of_its_first_words() {
    let cases = [
        ("  Meeting\n notes\tfor   Tuesday ", "Text", "Meeting notes for Tuesday"),
        ("one line", "Text", "one line"),
        ("", "Colour", "Colour"),
        (" \n\t ", "Link", "Link"),
    ];
    for (title, kind, want) in cases {
        assert_eq!(one_line(title, kind), want, "{title:?}");
    }
    assert_eq!(meta_line("Text", "2m"), "Text · 2m");
    assert_eq!(meta_line("Text", ""), "Text");
    assert_eq!(meta_line("", "2m"), "2m");
    assert_eq!(meta_line("", ""), "");
}

#[test]
fn blocks_preview_palette_the_card_is_a_dialog_named_by_its_title_over_a_scrim() {
    for t in both() {
        let rt = mounted(t, 3, None);
        for k in ["pal", "pal-scrim", "pal-modal", "pal-rail", "pal-list", "pal-divider", "pal-rule", "pal-preview", "pal-footer"] {
            assert!(has(&rt, k), "{k}");
        }
        let card = a11y(&rt, "pal").unwrap_or_default();
        assert_eq!((card["role"].as_str(), card["name"].as_str()), (Some("dialog"), Some("Clipboard")), "{card}");
        assert!(a11y(&rt, "pal-scrim").is_none(), "the scrim is out of the tree");
        assert_eq!(info(&rt, "pal-scrim").fill, t.p.scrim);
    }
}

#[test]
fn blocks_preview_palette_the_card_is_720_wide_centred_with_a_300_rail_and_clamps_to_its_window() {
    assert_eq!((CARD_W, RAIL_W), (720.0, 300.0));
    for t in both() {
        let rt = mounted(t, 3, None);
        let (card, rail, divider, preview) = (info(&rt, "pal"), info(&rt, "pal-rail"), info(&rt, "pal-divider"), info(&rt, "pal-preview"));
        assert_eq!(card.rect[2], WIN[0] - 2.0 * SPACE.lg, "a 480 window holds the card less 16 a side");
        assert_eq!(card.rect[0], (WIN[0] - card.rect[2]) / 2.0, "centred across");
        assert!((card.rect[1] + card.rect[3] / 2.0 - WIN[1] / 2.0).abs() < 0.5, "centred down");
        assert_eq!(rail.rect[2], RAIL_W);
        assert!(rail.rect[0] + rail.rect[2] <= divider.rect[0] && divider.rect[0] + divider.rect[2] <= preview.rect[0], "rail, hairline, preview");
        assert_eq!(divider.rect[2], t.hair, "a hairline");
        assert_eq!(card.radius, CARD_RADIUS);
    }
    assert_eq!(card_size([1280.0, 820.0]).0, CARD_W, "a wide window holds the whole card");
    assert_eq!(card_size([300.0, 300.0]).0, 300.0 - 2.0 * SPACE.lg);
    assert_eq!(card_size([0.0, 0.0]), (0.0, 0.0), "no window, no card");
    let (_, tall) = card_size([1280.0, 820.0]);
    assert_eq!(tall, 2.0 * INSET + ROWS as f32 * METRICS.item_h + (ROWS as f32 - 1.0) * SPACE.xxs, "eight rows tall");
}

#[test]
fn blocks_preview_palette_rows_are_keyed_scoped_and_named_once() {
    for t in both() {
        let rt = mounted(t, 3, Some("r1"));
        for id in ["r0", "r1", "r2"] {
            let k = format!("pal-row-{id}");
            let node = a11y(&rt, &k).unwrap_or_default();
            assert_eq!(node["role"].as_str(), Some("list-box-option"), "{node}");
            assert_eq!(node["name"].as_str(), Some(format!("Row {}", &id[1..]).as_str()), "{node}");
            assert!(node["description"].as_str().is_some_and(|d| d.starts_with("Text · ")), "{node}");
            for part in ["lead", "title", "meta"] {
                assert!(has(&rt, &format!("{k}-{part}")), "{k}-{part}");
                assert!(a11y(&rt, &format!("{k}-{part}")).is_none(), "{k}-{part} is hidden: the row names itself");
            }
        }
        assert_eq!(a11y(&rt, "pal-row-r2").unwrap_or_default()["position"].as_u64(), Some(3));
        let list = a11y(&rt, "pal-list").unwrap_or_default();
        assert_eq!((list["role"].as_str(), list["name"].as_str()), (Some("list-box"), Some("Clipboard")), "{list}");
        assert_eq!(list["activeDescendant"].as_str(), Some("pal-row-r1"), "{list}");
    }
}

#[test]
fn blocks_preview_palette_the_highlighted_row_is_lit_and_selected_the_first_when_none_or_unknown() {
    for t in both() {
        for (lit, want) in [(Some("r2"), "r2"), (None, "r0"), (Some("nope"), "r0")] {
            let rt = mounted(t, 3, lit);
            for id in ["r0", "r1", "r2"] {
                let row = info(&rt, &format!("pal-row-{id}"));
                assert_eq!(row.item_selected, id == want, "{lit:?} {id}");
                assert_eq!(row.fill, if id == want { t.k.c.layer_02 } else { rune::Color::TRANSPARENT }, "{lit:?} {id}");
            }
        }
    }
}

#[test]
fn blocks_preview_palette_a_row_is_a_lead_then_its_words_then_its_kind_and_age() {
    for t in both() {
        let rt = mounted(t, 3, None);
        let (row, lead, title, meta) =
            (info(&rt, "pal-row-r0"), info(&rt, "pal-row-r0-lead"), info(&rt, "pal-row-r0-title"), info(&rt, "pal-row-r0-meta"));
        assert_eq!((lead.rect[2], lead.rect[3]), (LEAD_W, LEAD_H), "icon lead");
        assert_eq!(info(&rt, "pal-row-r1-lead").rect[2..], [LEAD_W, LEAD_H], "thumbnail lead has the same slot");
        assert!(lead.rect[0] + lead.rect[2] <= title.rect[0], "the lead leads");
        assert_eq!(title.text.as_deref(), Some("Row 0"));
        assert_eq!(meta.text.as_deref(), Some("Text · 0m"));
        assert!(meta.rect[1] >= title.rect[1] + title.rect[3], "kind · age under the words");
        assert_eq!((title.text_color, meta.text_color), (Some(t.text()), Some(t.muted())));
        assert_eq!(row.rect[3], METRICS.item_h);
        let thumb = info(&rt, "thumb1");
        let slot = info(&rt, "pal-row-r1-lead");
        assert!(thumb.visible[2] <= slot.rect[2] + 0.5 && thumb.visible[3] <= slot.rect[3] + 0.5, "the thumbnail is held to its slot");
    }
}

#[test]
fn blocks_preview_palette_a_long_title_is_one_line_cut_short() {
    fn long(s: &Layered, layer: &mut Vec<El>) -> El {
        let text = "A very long run of clipboard words that goes on and on past the width of the rail\nand onto another line";
        PreviewPalette::new("pal", "Clipboard").rows(vec![PreviewRow::new("a", text).kind("Text").age("1h")]).window(WIN).build(s.t, layer);
        el().key("page").size(10.0, 10.0)
    }
    let rt = mount_layered(both()[0], long);
    let (row, title) = (info(&rt, "pal-row-a"), info(&rt, "pal-row-a-title"));
    assert!(title.rect[0] + title.rect[2] <= row.rect[0] + row.rect[2], "inside the row");
    assert!(title.rect[3] <= info(&rt, "pal-row-a-meta").rect[3] * 2.0, "one line, not wrapped");
    assert!(!title.text.unwrap_or_default().contains('\n'));
}

#[test]
fn blocks_preview_palette_the_preview_shows_the_apps_element_then_the_actions_primary_last() {
    for t in both() {
        let rt = mounted(t, 3, Some("r1"));
        let (pane, body, actions) = (info(&rt, "pal-preview"), info(&rt, "body"), info(&rt, "pal-actions"));
        assert!(pane.rect[0] <= body.rect[0] && body.rect[1] + body.rect[3] <= actions.rect[1], "the preview, then the actions");
        for (k, name) in [("pal-action-0", "Paste"), ("pal-action-1", "Copy"), ("pal-action-2", "Open")] {
            let node = a11y(&rt, k).unwrap_or_default();
            assert_eq!((node["role"].as_str(), node["name"].as_str()), (Some("button"), Some(name)), "{node}");
        }
        assert!(!has(&rt, "pal-action-3"));
        let [a0, a1, a2] = ["pal-action-0", "pal-action-1", "pal-action-2"].map(|k| info(&rt, k));
        assert_ne!(a0.fill, a1.fill, "the primary is the contrast button");
        assert_eq!(a1.fill, a2.fill, "the others are neutral");
        assert!(a0.rect[0] + a0.rect[2] <= pane.rect[0] + pane.rect[2] + 0.5, "inside the pane, wrapping when it is narrow");
    }
}

#[test]
fn blocks_preview_palette_the_primary_draws_last_at_the_trailing_edge() {
    for t in both() {
        let mut rt = mounted(t, 3, None);
        ACTIONS.with(|c| c.set(2));
        rt.update(|_, tx| tx.instant());
        rt.frame(0.0);
        let (primary, other, pane) = (info(&rt, "pal-action-0"), info(&rt, "pal-action-1"), info(&rt, "pal-preview"));
        assert!(other.rect[1] < primary.rect[1] || other.rect[0] + other.rect[2] <= primary.rect[0], "the other first (a narrow pane wraps)");
        let edge = pane.rect[0] + pane.rect[2] - METRICS.row_px;
        assert!((primary.rect[0] + primary.rect[2] - edge).abs() < 0.5, "the primary ends on the pane's text edge");
    }
}

#[test]
fn blocks_preview_palette_an_action_runs_with_the_highlighted_rows_id() {
    let mut rt = mounted(both()[0], 3, Some("r1"));
    click(&mut rt, "pal-action-1");
    click(&mut rt, "pal-action-0");
    assert_eq!(seen(), ["Copy r1", "Paste r1"]);
}

#[test]
fn blocks_preview_palette_more_than_three_actions_keep_the_first_three() {
    fn four(s: &Layered, layer: &mut Vec<El>) -> El {
        let mut p = PreviewPalette::new("pal", "Clipboard").rows(rows(1)).window(WIN);
        for label in ["A", "B", "C", "D"] {
            p = p.action(label, |_: &mut Layered, _: &str, _: &mut Tx| {});
        }
        p.build(s.t, layer);
        el().key("page").size(10.0, 10.0)
    }
    let rt = mount_layered(both()[0], four);
    assert!(has(&rt, "pal-action-2") && !has(&rt, "pal-action-3"));
}

#[test]
fn blocks_preview_palette_down_and_up_move_the_highlight_and_clamp_at_the_ends() {
    let mut rt = mounted(both()[0], 3, None);
    key(&mut rt, Key::Up);
    assert!(seen().is_empty(), "already first: nothing to move to");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Down);
    assert_eq!(seen(), ["light r1", "light r2"], "the last row holds");
    assert!(info(&rt, "pal-row-r2").item_selected, "the app lit it and the card follows");
    key(&mut rt, Key::Up);
    assert_eq!(seen().last().map(String::as_str), Some("light r1"));
    assert!(info(&rt, "pal-row-r1").item_selected && !info(&rt, "pal-row-r2").item_selected);
}

#[test]
fn blocks_preview_palette_enter_runs_the_primary_for_the_highlighted_row() {
    let mut rt = mounted(both()[1], 3, None);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(seen(), ["light r1", "Paste r1"]);
}

#[test]
fn blocks_preview_palette_enter_on_a_focused_secondary_action_runs_that_action_not_the_primary() {
    let mut rt = mounted(both()[0], 3, Some("r2"));
    rt.update(|_, tx| tx.focus("pal-action-1", true));
    rt.frame(0.0);
    key(&mut rt, Key::Enter);
    assert_eq!(seen(), ["Copy r2"]);
}

#[test]
fn blocks_preview_palette_keys_still_work_after_a_row_was_pressed() {
    let mut rt = mounted(both()[0], 4, None);
    click(&mut rt, "pal-row-r2");
    assert_eq!(seen(), ["light r2"]);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(seen(), ["light r2", "light r3", "Paste r3"]);
}

#[test]
fn blocks_preview_palette_pressing_the_lit_row_again_does_not_ask_the_app() {
    let mut rt = mounted(both()[0], 3, Some("r1"));
    click(&mut rt, "pal-row-r1");
    assert!(seen().is_empty());
}

#[test]
fn blocks_preview_palette_a_modified_arrow_is_left_alone() {
    let mut rt = mounted(both()[0], 3, None);
    rt.key(KeyEvent { key: Key::Down, mods: Mods { cmd: true, ..Mods::default() } });
    rt.frame(0.0);
    assert!(seen().is_empty());
}

#[test]
fn blocks_preview_palette_a_shifted_enter_or_arrow_is_left_alone() {
    let mut rt = mounted(both()[0], 3, None);
    for k in [Key::Down, Key::Up, Key::Enter] {
        rt.key(KeyEvent { key: k, mods: Mods { shift: true, ..Mods::default() } });
        rt.frame(0.0);
    }
    assert!(seen().is_empty(), "Shift+Enter ran the primary or Shift+arrow moved the light: {:?}", seen());
}

#[test]
fn blocks_preview_palette_the_list_holds_focus_on_open_and_its_active_descendant_follows_the_light() {
    fn focused(rt: &Runtime<Layered>) -> Option<String> {
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)
    }
    for t in both() {
        let mut rt = mounted(t, 3, Some("r1"));
        assert_eq!(focused(&rt).as_deref(), Some("pal-list"), "the list, not the primary");
        assert_eq!(a11y(&rt, "pal-list").unwrap_or_default()["activeDescendant"].as_str(), Some("pal-row-r1"));
        key(&mut rt, Key::Down);
        assert_eq!(focused(&rt).as_deref(), Some("pal-list"), "the arrows keep focus on the list");
        assert_eq!(a11y(&rt, "pal-list").unwrap_or_default()["activeDescendant"].as_str(), Some("pal-row-r2"));
        click(&mut rt, "pal-row-r0");
        assert_eq!(focused(&rt).as_deref(), Some("pal-list"), "a press on a row keeps it there");
        key(&mut rt, Key::Enter);
        assert_eq!(seen().last().map(String::as_str), Some("Paste r0"));
    }
}

#[test]
fn blocks_preview_palette_tab_reaches_the_actions_then_the_trailing_link_and_enter_presses_the_one_focused() {
    fn focused(rt: &Runtime<Layered>) -> Option<String> {
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)
    }
    fn linked(s: &Layered, layer: &mut Vec<El>) -> El {
        let t = s.t;
        PreviewPalette::new("pal", "Clipboard")
            .rows(rows(3))
            .trailing(Link::new("Show all").on_press(|_: &mut Layered, _: &mut Tx| note("all".into())).build(t).key("more"))
            .window(WIN)
            .action("Paste", |_: &mut Layered, id: &str, _: &mut Tx| note(format!("Paste {id}")))
            .action("Copy", |_: &mut Layered, id: &str, _: &mut Tx| note(format!("Copy {id}")))
            .build(t, layer);
        el().key("page").size(10.0, 10.0)
    }
    reset(3, None);
    let mut rt = mount_layered(both()[0], linked);
    let mut order = vec![focused(&rt)];
    for _ in 0..3 {
        key(&mut rt, Key::Tab);
        order.push(focused(&rt));
    }
    let order: Vec<_> = order.into_iter().map(Option::unwrap_or_default).collect();
    assert_eq!(order, ["pal-list", "pal-action-1", "pal-action-0", "more"]);
    key(&mut rt, Key::Enter);
    assert_eq!(seen(), ["all"], "the link took its own Return");
    rt.update(|_, tx| tx.focus("pal-action-1", true));
    rt.frame(0.0);
    key(&mut rt, Key::Enter);
    assert_eq!(seen(), ["all", "Copy r0"]);
}

#[test]
fn blocks_preview_palette_escape_and_a_press_outside_close_and_one_inside_does_not() {
    let mut rt = mounted(both()[0], 3, None);
    click(&mut rt, "body");
    assert!(seen().is_empty(), "inside the card");
    key(&mut rt, Key::Escape);
    assert_eq!(seen(), ["close"]);
    rt.pointer_down(2.0, 2.0);
    rt.pointer_up(2.0, 2.0);
    rt.frame(0.0);
    assert_eq!(seen(), ["close", "close"], "a press on the scrim");
}

#[test]
fn blocks_preview_palette_without_on_close_the_card_is_trapped() {
    let mut rt = mounted(both()[0], 3, None);
    CLOSABLE.with(|c| c.set(false));
    rt.update(|_, tx| tx.instant());
    rt.frame(0.0);
    key(&mut rt, Key::Escape);
    rt.pointer_down(2.0, 2.0);
    rt.pointer_up(2.0, 2.0);
    rt.frame(0.0);
    assert!(seen().is_empty() && has(&rt, "pal"));
}

#[test]
fn blocks_preview_palette_the_footer_hints_the_keys_with_the_primarys_name() {
    for t in both() {
        let rt = mounted(t, 3, None);
        let footer = info(&rt, "pal-footer");
        let words: Vec<String> =
            ["pal-hint-move", "pal-hint-primary", "pal-hint-close"].map(|k| info(&rt, &format!("{k}-label")).text.unwrap_or_default()).into();
        assert_eq!(words, ["Move", "Paste", "Close"]);
        let chips = |k: &str| {
            let hint = info(&rt, k);
            rt.elements().into_iter().filter(|e| e.key.as_deref().is_some_and(|c| c.starts_with("key")) && e.path.starts_with(&hint.path)).count()
        };
        assert_eq!((chips("pal-hint-move"), chips("pal-hint-primary"), chips("pal-hint-close")), (2, 1, 1), "↑ ↓, ↵ and esc");
        assert!(a11y(&rt, "pal-hints").is_none(), "the hints are decoration for the keys");
        let (hints, trailing) = (info(&rt, "pal-hints"), info(&rt, "pal-trailing"));
        assert!(hints.rect[0] + hints.rect[2] <= trailing.rect[0], "hints, then the app's link");
        assert!(trailing.rect[0] + trailing.rect[2] <= footer.rect[0] + footer.rect[2]);
        assert!(a11y(&rt, "more").is_some(), "the app's link is in the tree");
    }
}

#[test]
fn blocks_preview_palette_the_enter_hint_follows_the_primary() {
    fn bare(s: &Layered, layer: &mut Vec<El>) -> El {
        PreviewPalette::new("pal", "Clipboard").rows(rows(2)).window(WIN).build(s.t, layer);
        el().key("page").size(10.0, 10.0)
    }
    let rt = mount_layered(both()[0], bare);
    assert!(has(&rt, "pal-hint-move") && has(&rt, "pal-hint-close") && !has(&rt, "pal-hint-primary") && !has(&rt, "pal-actions"));
}

#[test]
fn blocks_preview_palette_no_rows_says_so_in_the_rail_and_has_no_actions() {
    for t in both() {
        let mut rt = mounted(t, 0, None);
        let empty = info(&rt, "pal-empty");
        assert_eq!(empty.role, "status");
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Nothing here yet")));
        let rail = info(&rt, "pal-rail");
        assert!(empty.rect[0] >= rail.rect[0] && empty.rect[0] + empty.rect[2] <= rail.rect[0] + rail.rect[2], "in the rail");
        assert!(!rt.elements().iter().any(|e| e.role == "option"));
        assert!(!has(&rt, "pal-action-0") && !has(&rt, "pal-actions") && !has(&rt, "pal-hint-primary"));
        assert!(a11y(&rt, "pal-list").is_none(), "no listbox of nothing");
        for k in [Key::Down, Key::Up, Key::Enter] {
            key(&mut rt, k);
        }
        assert!(seen().is_empty());
        key(&mut rt, Key::Escape);
        assert_eq!(seen(), ["close"]);
    }
}

#[test]
fn blocks_preview_palette_a_repeated_id_keeps_the_first_row() {
    fn twice(s: &Layered, layer: &mut Vec<El>) -> El {
        PreviewPalette::new("pal", "Clipboard")
            .rows(vec![PreviewRow::new("a", "First"), PreviewRow::new("a", "Second"), PreviewRow::new("b", "Third")])
            .window(WIN)
            .build(s.t, layer);
        el().key("page").size(10.0, 10.0)
    }
    let rt = mount_layered(both()[0], twice);
    assert_eq!(rt.elements().iter().filter(|e| e.key.as_deref() == Some("pal-row-a")).count(), 1);
    assert_eq!(info(&rt, "pal-row-a").label.as_deref(), Some("First"));
    assert_eq!(a11y(&rt, "pal-row-b").unwrap_or_default()["position"].as_u64(), Some(2), "set of two");
}

#[test]
fn blocks_preview_palette_a_long_rail_scrolls_and_the_keys_bring_the_highlight_into_view() {
    for t in both() {
        let mut rt = mounted(t, 30, None);
        assert_eq!(info(&rt, "pal-rail").scroll_axes, [false, true]);
        assert!(whole(&rt, "pal-row-r0") && !whole(&rt, "pal-row-r29"));
        for _ in 0..29 {
            key(&mut rt, Key::Down);
        }
        for _ in 0..3 {
            rt.frame(0.1);
        }
        assert_eq!(LIT.with(|l| l.borrow().clone()).as_deref(), Some("r29"));
        assert!(whole(&rt, "pal-row-r29"), "the last row was scrolled to");
    }
}

#[test]
fn blocks_preview_palette_a_row_lit_past_the_rail_is_in_view_when_it_opens() {
    for t in both() {
        let mut rt = mounted(t, 14, Some("r11"));
        for frame in 0..4 {
            let (rail, row) = (info(&rt, "pal-rail"), info(&rt, "pal-row-r11"));
            assert!(whole(&rt, "pal-row-r11"), "frame {frame}: the 12th row is clipped: {:?} in {:?}", row.visible, rail.rect);
            assert!(
                row.rect[1] >= rail.rect[1] - 0.5 && row.rect[1] + row.rect[3] <= rail.rect[1] + rail.rect[3] + 0.5,
                "frame {frame}: inside the rail"
            );
            rt.frame(0.1);
        }
        assert!(!whole(&rt, "pal-row-r0"), "the first row went up to make room");
    }
}

#[test]
fn blocks_preview_palette_a_highlight_set_from_outside_is_scrolled_to() {
    for t in both() {
        let mut rt = mounted(t, 30, None);
        assert!(whole(&rt, "pal-row-r0"));
        LIT.with(|l| *l.borrow_mut() = Some("r25".into()));
        rt.update(|_, tx| tx.instant());
        for _ in 0..4 {
            rt.frame(0.1);
        }
        assert!(whole(&rt, "pal-row-r25"), "revealed without a key");
        LIT.with(|l| *l.borrow_mut() = Some("r2".into()));
        rt.update(|_, tx| tx.instant());
        for _ in 0..4 {
            rt.frame(0.1);
        }
        assert!(whole(&rt, "pal-row-r2"), "and back");
    }
}

#[test]
fn blocks_preview_palette_the_rows_keep_their_places_in_the_rail() {
    for t in both() {
        let rt = mounted(t, 3, None);
        let (rail, first, second) = (info(&rt, "pal-rail"), info(&rt, "pal-row-r0"), info(&rt, "pal-row-r1"));
        assert_eq!(first.rect[1], rail.rect[1] + INSET, "the inset above the first");
        assert_eq!(second.rect[1], first.rect[1] + ROW_H + ROW_GAP, "a gap between rows");
        assert_eq!(first.rect[0], rail.rect[0] + INSET);
    }
}

#[test]
fn blocks_preview_palette_enters_and_leaves_on_the_overlay_motion() {
    let mut rt = mounted(both()[0], 3, None);
    rt.update(|s, _| s.open = false);
    rt.frame(1.0);
    rt.update(|s, _| s.open = true);
    rt.frame(0.0);
    let start = info(&rt, "pal-modal").scale;
    assert!((motion::DIALOG_FROM - 0.001..1.0).contains(&start), "grows in from {start}");
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(info(&rt, "pal-modal").scale, 1.0, "settled");
    rt.update(|s, _| s.open = false);
    rt.frame(1.0 / 60.0);
    assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("pal-modal") && e.exiting), "it leaves rather than vanishing");
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    assert!(!rt.elements().iter().any(|e| e.key.as_deref().is_some_and(|k| k.starts_with("pal-"))), "gone once it has left");
}
