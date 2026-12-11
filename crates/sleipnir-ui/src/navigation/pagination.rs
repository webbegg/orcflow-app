//! Pagination: previous and next, and the pages between.
//!
//! `Pagination::new("results", 20, s.page).on_page(|s: &mut App, page, _| s.page = page)
//! .build(t)` draws a row of ghost buttons: a previous chevron, the page numbers and a next
//! chevron. Pages are **1-based**, as people read them: `current` is `1..=pages`, and a value
//! outside that saturates to the nearest end (with no pages, the controls are all disabled).
//!
//! - **Folding**: the first and last page always show; the middle folds into a quiet "…" as
//!   the pages run out of room. The row always holds the same number of slots (`2 × siblings +
//!   5`, or every page when there are no more than that), so it does not change size as the
//!   current page moves, and a "…" never stands for a single page ([`items`] is the pure rule).
//! - **Widths reserved**: every page and every "…" is as wide as the widest number (tabular
//!   digits, at least a control's height), so no button moves under the pointer when the
//!   current page changes.
//! - **Current page**: the neutral raised button, the others ghost. It is `aria-current="page"`
//!   and not pressable. Previous and next are disabled at the ends; their chevrons swap sides
//!   under right-to-left text ([`chevrons`]).
//! - **Accessibility**: a `navigation` landmark named "Pagination"; the buttons are named
//!   "Previous page", "Next page" and "Page 3"; the "…" is out of the tree.
//!
//! Parts are keyed `<key>-prev`, `-next`, `-page-<n>` (the page's own number) and `-gap-<i>`
//! (the first "…", then the second).

use std::rc::Rc;

use rune::{Current, El, Icon, Tx, el, row, text};
use rune_kit::{Acts, Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant};

use crate::foundations::{SPACE, TextRole, Theme};
use crate::icons;

/// What a slot of the row holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// A page button, by its 1-based number.
    Page(usize),
    /// A "…" standing for two pages or more.
    Gap,
}

/// A page button's room either side of its digits.
const PAD_X: f32 = SPACE.sm;
/// Between the slots of the row.
const GAP: f32 = SPACE.xxs;
/// The ellipsis that stands for the pages left out.
const ELLIPSIS: &str = "…";

/// The slots of a row for `pages` pages with `current` shown and `siblings` pages beside it on
/// each side. `current` saturates into `1..=pages`.
///
/// When `pages <= 2 × siblings + 5` every page shows. Otherwise the row is always `2 ×
/// siblings + 5` slots: the first page, the last, the current page with its siblings, and the
/// rest as "…" (or as the one page that would have been left standing alone beside the end).
pub fn items(pages: usize, current: usize, siblings: usize) -> Vec<Item> {
    let slots = siblings.saturating_mul(2).saturating_add(5);
    if pages <= slots {
        return (1..=pages).map(Item::Page).collect();
    }
    let current = current.clamp(1, pages);
    // The window of pages around the current one, held clear of the two ends' own pages and
    // gaps so its width never changes: it starts at page 3 at the earliest and ends 2 short of
    // the last.
    let start = current.saturating_sub(siblings).min(pages - 2 - 2 * siblings).max(3);
    let end = current.saturating_add(siblings).max(2 * siblings + 3).min(pages - 2);
    let mut out = vec![Item::Page(1)];
    out.push(if start > 3 { Item::Gap } else { Item::Page(2) });
    out.extend((start..=end).map(Item::Page));
    out.push(if end < pages - 2 { Item::Gap } else { Item::Page(pages - 1) });
    out.push(Item::Page(pages));
    out
}

/// The glyphs of the previous and next buttons: left and right, swapped under right-to-left
/// text, where the previous page lies to the right.
pub fn chevrons(rtl: bool) -> (&'static Icon, &'static Icon) {
    if rtl { (&icons::CHEVRON_RIGHT, &icons::CHEVRON_LEFT) } else { (&icons::CHEVRON_LEFT, &icons::CHEVRON_RIGHT) }
}

/// How wide every page button and "…" is when the largest page number is `pages`: the room for
/// its digits between `SPACE.sm` each side, and never narrower than a control is tall.
pub fn slot_width(t: Theme, pages: usize) -> f32 {
    // Digits are tabular, so a string of any one digit is as wide as any number of its length.
    let digits = "0".repeat(pages.max(1).to_string().len());
    let widest = rune::text::measure(&digits, &[], t.tabular(t.k.ty.ui_medium), None).0;
    (widest + 2.0 * PAD_X).ceil().max(t.metrics().control_h)
}

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// `Pagination::new("results", 20, 5).siblings(1).on_page(..).build(t)`.
pub struct Pagination {
    key: String,
    pages: usize,
    current: usize,
    siblings: usize,
    /// A page's press, made at `build` for each page that can be pressed.
    go: Option<Box<dyn Fn(usize) -> Acts>>,
}

impl Pagination {
    /// `pages` pages, the 1-based `current` one shown.
    pub fn new(key: impl Into<String>, pages: usize, current: usize) -> Self {
        Self { key: key.into(), pages, current, siblings: 1, go: None }
    }

    /// How many pages show either side of the current one (1 unless set).
    pub fn siblings(mut self, n: usize) -> Self {
        self.siblings = n;
        self
    }

    /// A page chosen, by its 1-based number: a page button, or previous or next (the page
    /// beside the current one), to store as the new `current`.
    pub fn on_page<S: 'static>(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        self.go = Some(Box::new(move |page| {
            let f = Rc::clone(&f);
            let mut acts = Acts::new();
            acts.press_tx(move |s: &mut S, tx: &mut Tx| f(s, page, tx));
            acts
        }));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let rtl = sleipnir_i18n::direction() == sleipnir_i18n::Direction::Rtl;
        let (pages, key) = (self.pages, self.key);
        let current = self.current.clamp(1, pages.max(1));
        let width = slot_width(t, pages);
        let (prev_icon, next_icon) = chevrons(rtl);
        let go = |page: usize| self.go.as_ref().map(|go| go(page));
        let prev = (pages > 0 && current > 1).then(|| current - 1);
        let next = (current < pages).then(|| current + 1);

        let mut bar = row().key(key.clone()).role("navigation").label(sleipnir_i18n::t!("navigation.pagination")).gap(GAP).center_y().child(arrow(
            t,
            &part(&key, "prev"),
            prev_icon,
            sleipnir_i18n::t!("navigation.previous"),
            prev.is_some(),
            prev.and_then(go),
        ));
        let mut gaps = 0;
        for item in items(pages, current, self.siblings) {
            bar = bar.child(match item {
                Item::Page(n) => page(t, &key, n, n == current, width, if n == current { None } else { go(n) }),
                Item::Gap => {
                    gaps += 1;
                    gap(t, &key, gaps - 1, width)
                }
            });
        }
        bar.child(arrow(t, &part(&key, "next"), next_icon, sleipnir_i18n::t!("navigation.next"), next.is_some(), next.and_then(go)))
    }
}

/// Previous or next: a ghost icon button, disabled at its end.
fn arrow(t: Theme, key: &str, glyph: &'static Icon, label: &str, enabled: bool, acts: Option<Acts>) -> El {
    let b = IconButton::new(glyph)
        .variant(IconButtonVariant::Ghost)
        .control_size(ControlSize::Large)
        .label(label.to_owned())
        .disabled(!enabled)
        .build(t.k)
        .key(key.to_owned());
    match acts {
        Some(acts) if enabled => acts.apply(b, true),
        _ => b,
    }
}

/// A page's button: the neutral raised one when it is the current page, a ghost otherwise.
/// Its digits are tabular, in a slot as wide as the widest page's.
fn page(t: Theme, key: &str, n: usize, current: bool, width: f32, acts: Option<Acts>) -> El {
    let digits = t.tabular(t.k.ty.ui_medium);
    let variant = if current { ButtonVariant::Neutral } else { ButtonVariant::Ghost };
    let b = Button::new(sleipnir_i18n::t!("navigation.page", number = n))
        .variant(variant)
        .control_size(ControlSize::Large)
        .label_with(move |_, ink| text(n.to_string()).font(digits).color(ink))
        .build(t.k)
        .key(format!("{key}-page-{n}"))
        .w(width);
    let e = match acts {
        Some(acts) => acts.apply(b, true),
        None => b,
    };
    if current { e.current(Current::Page).focusable(false) } else { e }
}

/// The "…" in a slot as wide as a page's: a quiet mark, not a control.
fn gap(t: Theme, key: &str, i: usize, width: f32) -> El {
    el().key(format!("{key}-gap-{i}"))
        .size(width, t.metrics().control_h)
        .center()
        .a11y_hidden()
        .child(t.typeset(TextRole::Row, ELLIPSIS).color(t.faint()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, mount, states};
    use Item::{Gap as G, Page as P};

    fn pages(ns: &[usize]) -> Vec<Item> {
        ns.iter().map(|&n| P(n)).collect()
    }

    #[test]
    fn navigation_pagination_items_folds_the_middle_into_gaps_in_a_table() {
        // (pages, current, siblings, the row)
        let table: Vec<(usize, usize, usize, Vec<Item>)> = vec![
            (0, 1, 1, vec![]),
            (0, 0, 1, vec![]),
            (1, 1, 1, pages(&[1])),
            (1, 9, 1, pages(&[1])),
            (5, 3, 1, pages(&[1, 2, 3, 4, 5])),
            (7, 4, 1, pages(&[1, 2, 3, 4, 5, 6, 7])),
            // The start: the first window runs on from page 1, then a gap, then the last.
            (20, 1, 1, vec![P(1), P(2), P(3), P(4), P(5), G, P(20)]),
            (20, 4, 1, vec![P(1), P(2), P(3), P(4), P(5), G, P(20)]),
            // The middle: a gap each side.
            (20, 5, 1, vec![P(1), G, P(4), P(5), P(6), G, P(20)]),
            (20, 10, 1, vec![P(1), G, P(9), P(10), P(11), G, P(20)]),
            // The end.
            (20, 17, 1, vec![P(1), G, P(16), P(17), P(18), P(19), P(20)]),
            (20, 20, 1, vec![P(1), G, P(16), P(17), P(18), P(19), P(20)]),
            // Out of range saturates.
            (20, 0, 1, vec![P(1), P(2), P(3), P(4), P(5), G, P(20)]),
            (20, 99, 1, vec![P(1), G, P(16), P(17), P(18), P(19), P(20)]),
            // No siblings: the current page alone between its gaps.
            (10, 5, 0, vec![P(1), G, P(5), G, P(10)]),
            (10, 1, 0, vec![P(1), P(2), P(3), G, P(10)]),
            (10, 10, 0, vec![P(1), G, P(8), P(9), P(10)]),
            (5, 3, 0, pages(&[1, 2, 3, 4, 5])),
            // Two siblings: nine slots.
            (30, 15, 2, vec![P(1), G, P(13), P(14), P(15), P(16), P(17), G, P(30)]),
            (30, 1, 2, vec![P(1), P(2), P(3), P(4), P(5), P(6), P(7), G, P(30)]),
        ];
        for (n, current, siblings, want) in table {
            assert_eq!(items(n, current, siblings), want, "{n} pages, current {current}, siblings {siblings}");
        }
    }

    #[test]
    fn navigation_pagination_items_keep_their_slot_count_and_never_hide_a_single_page() {
        for siblings in 0..4 {
            for n in 0..60 {
                for current in 0..=n + 1 {
                    let row = items(n, current, siblings);
                    assert_eq!(row.len(), n.min(2 * siblings + 5), "{n} pages, current {current}, siblings {siblings}: {row:?}");
                    if n == 0 {
                        continue;
                    }
                    assert_eq!((row.first(), row.last()), (Some(&P(1)), Some(&P(n))), "the ends always show: {row:?}");
                    let at = current.clamp(1, n);
                    assert!(row.contains(&P(at)), "the current page shows: {row:?}");
                    for w in row.windows(2) {
                        match (w[0], w[1]) {
                            (P(a), P(b)) => assert_eq!(b, a + 1, "{row:?}"),
                            (G, G) => panic!("two gaps in a row: {row:?}"),
                            _ => {}
                        }
                    }
                    for w in row.windows(3) {
                        if let (P(a), G, P(b)) = (w[0], w[1], w[2]) {
                            assert!(b - a >= 3, "a gap hides two pages at least: {row:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn navigation_pagination_chevrons_swap_sides_under_rtl() {
        let (left, right) = (&icons::CHEVRON_LEFT, &icons::CHEVRON_RIGHT);
        let (p, n) = chevrons(false);
        assert!(std::ptr::eq(p, left) && std::ptr::eq(n, right));
        let (p, n) = chevrons(true);
        assert!(std::ptr::eq(p, right) && std::ptr::eq(n, left), "previous points right in right-to-left text");
    }

    fn few(t: Theme<'static>) -> El {
        Pagination::new("p", 5, 3).build(t)
    }

    fn start(t: Theme<'static>) -> El {
        Pagination::new("p", 20, 1).build(t)
    }

    fn middle(t: Theme<'static>) -> El {
        Pagination::new("p", 20, 10).build(t)
    }

    fn end(t: Theme<'static>) -> El {
        Pagination::new("p", 20, 20).build(t)
    }

    fn live(t: Theme<'static>) -> El {
        Pagination::new("p", 20, 10).on_page(|s: &mut Mounted, page: usize, _: &mut Tx| s.log.push(NAMES[page])).build(t)
    }

    /// What `live` logs for each page it can be asked for.
    const NAMES: [&str; 21] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20"];

    fn exists(rt: &rune::Runtime<Mounted>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
    }

    #[test]
    fn navigation_pagination_is_a_named_navigation_landmark_of_named_buttons() {
        let rt = mount(both()[0], middle);
        let nav = info(&rt, "p");
        assert_eq!((nav.role, nav.label.as_deref()), ("navigation", Some("Pagination")));
        for (key, name) in
            [("p-prev", "Previous page"), ("p-next", "Next page"), ("p-page-1", "Page 1"), ("p-page-10", "Page 10"), ("p-page-20", "Page 20")]
        {
            let e = info(&rt, key);
            assert_eq!((e.role, e.label.as_deref()), ("button", Some(name)), "{key}");
            let node = a11y(&rt, key).unwrap_or_default();
            assert_eq!(node.to_string().matches(name).count(), 1, "{key} is named once: {node}");
        }
        assert!(a11y(&rt, "p-gap-0").is_none() && a11y(&rt, "p-gap-1").is_none(), "the gaps are out of the tree");
        assert!(exists(&rt, "p-gap-0") && exists(&rt, "p-gap-1") && !exists(&rt, "p-gap-2"));
    }

    #[test]
    fn navigation_pagination_marks_the_current_page_and_the_others_not() {
        let rt = mount(both()[0], middle);
        for n in [1, 9, 10, 11, 20] {
            let node = a11y(&rt, &format!("p-page-{n}")).unwrap_or_default();
            assert_eq!(node.get("current").and_then(|c| c.as_str()), (n == 10).then_some("page"), "page {n}: {node}");
        }
    }

    #[test]
    fn navigation_pagination_the_current_page_is_raised_and_the_others_ghost_in_both_themes() {
        for t in both() {
            let rt = mount(t, middle);
            let (now, other) = (info(&rt, "p-page-10"), info(&rt, "p-page-11"));
            assert_ne!(now.fill, other.fill, "the current page is told apart by its fill");
            assert_eq!(other.fill.a, 0.0, "a ghost page has no fill at rest");
            assert_eq!(now.rect[3], t.metrics().control_h);
            assert_eq!(info(&rt, "p-prev").rect[3], t.metrics().control_h);
        }
    }

    #[test]
    fn navigation_pagination_previous_and_next_are_disabled_at_the_ends() {
        let cases: [(fn(Theme<'static>) -> El, bool, bool); 4] =
            [(start, true, false), (middle, false, false), (end, false, true), (few, false, false)];
        for (view, prev_off, next_off) in cases {
            let rt = mount(both()[0], view);
            assert_eq!(states(&rt, "p-prev").contains("disabled"), prev_off, "{}", states(&rt, "p-prev"));
            assert_eq!(states(&rt, "p-next").contains("disabled"), next_off, "{}", states(&rt, "p-next"));
        }
        fn one(t: Theme<'static>) -> El {
            Pagination::new("p", 1, 1).build(t)
        }
        fn none(t: Theme<'static>) -> El {
            Pagination::new("p", 0, 0).build(t)
        }
        for view in [one as fn(Theme<'static>) -> El, none] {
            let rt = mount(both()[0], view);
            assert!(states(&rt, "p-prev").contains("disabled") && states(&rt, "p-next").contains("disabled"));
        }
        let rt = mount(both()[0], none);
        assert!(!exists(&rt, "p-page-1") && !exists(&rt, "p-gap-0"), "no pages, no buttons");
    }

    #[test]
    fn navigation_pagination_pressing_a_page_previous_or_next_reports_the_page() {
        let mut rt = mount(both()[0], live);
        click(&mut rt, "p-page-11");
        click(&mut rt, "p-prev");
        click(&mut rt, "p-next");
        click(&mut rt, "p-page-20");
        click(&mut rt, "p-page-1");
        assert_eq!(rt.state.log, ["11", "9", "11", "20", "1"]);
    }

    #[test]
    fn navigation_pagination_the_current_page_is_not_pressable_and_the_ends_do_nothing() {
        let mut rt = mount(both()[0], live);
        assert!(!info(&rt, "p-page-10").focusable && info(&rt, "p-page-11").focusable);
        click(&mut rt, "p-page-10");
        assert!(rt.state.log.is_empty());
        fn first(t: Theme<'static>) -> El {
            Pagination::new("p", 20, 1).on_page(|s: &mut Mounted, _: usize, _: &mut Tx| s.log.push("went")).build(t)
        }
        let mut rt = mount(both()[0], first);
        click(&mut rt, "p-prev");
        click(&mut rt, "p-page-1");
        assert!(rt.state.log.is_empty(), "previous at the first page and the current page do nothing");
        click(&mut rt, "p-next");
        assert_eq!(rt.state.log, ["went"]);
    }

    #[test]
    fn navigation_pagination_out_of_range_current_saturates_to_the_ends() {
        fn before(t: Theme<'static>) -> El {
            Pagination::new("p", 20, 0).build(t)
        }
        fn after(t: Theme<'static>) -> El {
            Pagination::new("p", 20, 99).build(t)
        }
        let (a, b) = (mount(both()[0], before), mount(both()[0], after));
        assert_eq!(a11y(&a, "p-page-1").unwrap_or_default()["current"], "page");
        assert_eq!(a11y(&b, "p-page-20").unwrap_or_default()["current"], "page");
        assert!(states(&a, "p-prev").contains("disabled") && states(&b, "p-next").contains("disabled"));
    }

    /// Where every slot of the row sits: x and width, left to right.
    fn slots(rt: &rune::Runtime<Mounted>) -> Vec<(f32, f32)> {
        let mut at: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("p-page-") || k.starts_with("p-gap-") || k == "p-prev" || k == "p-next"))
            .map(|e| (e.rect[0], e.rect[2]))
            .collect();
        at.sort_by(|a, b| a.0.total_cmp(&b.0));
        at
    }

    #[test]
    fn navigation_pagination_slots_do_not_move_as_the_current_page_changes() {
        for t in both() {
            let (a, b, c) = (mount(t, start), mount(t, middle), mount(t, end));
            let row = slots(&a);
            assert_eq!(row.len(), 9, "previous, seven slots, next");
            assert_eq!(slots(&b), row);
            assert_eq!(slots(&c), row);
            assert_eq!(info(&a, "p").rect[2], info(&c, "p").rect[2]);
            let widths: Vec<_> = row.iter().map(|s| s.1).collect();
            assert!(widths[1..8].iter().all(|w| *w == widths[1]), "every page and gap is as wide as the others: {widths:?}");
        }
    }

    #[test]
    fn navigation_pagination_slots_are_wide_enough_for_the_widest_number() {
        fn many(t: Theme<'static>) -> El {
            Pagination::new("p", 1280, 640).build(t)
        }
        for t in both() {
            let (small, big) = (slot_width(t, 9), slot_width(t, 1280));
            assert_eq!(small, t.metrics().control_h, "one digit fits a square");
            assert!(big > small, "four digits need more room");
            let rt = mount(t, many);
            for n in [1, 639, 640, 1280] {
                assert_eq!(info(&rt, &format!("p-page-{n}")).rect[2], big, "page {n}");
            }
        }
    }

    #[test]
    fn navigation_pagination_digits_are_tabular() {
        let t = both()[0];
        let width = |s: &str| rune::text::measure(s, &[], t.tabular(t.k.ty.ui_medium), None).0;
        assert_eq!(width("1"), width("8"), "a narrow digit takes a wide one's room");
        assert_eq!(width("11"), width("88"));
        let rt = mount(t, few);
        assert_eq!(info(&rt, "p-page-1").rect[2], info(&rt, "p-page-3").rect[2]);
    }
}
