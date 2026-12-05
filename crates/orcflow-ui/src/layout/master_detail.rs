//! MasterDetail: a list column beside the detail of what it selects (hex's `list_detail`
//! body and `list_column`).
//!
//! `MasterDetail::new("labs").search(field).rows(rows).detail(pane).build::<App>(t)` is a row
//! that fills its parent, edge to edge, with no card or padding of its own: a fixed-width **list
//! column**, a hairline, then the **detail** taking the rest.
//!
//! - **List column**: [`LIST_W`] wide (320, a [`METRICS`] token), or `.list_width(w)` (the
//!   settings screen's rail is 240). An optional **search** slot sits pinned above the list,
//!   inset [`LIST_PX`] from the column's edges; the **list** under it scrolls, its edges
//!   fading while rows are hidden under them, in the same inset. `.list(el)` is the list as
//!   the caller built it (rows, headings, a selection: the library has no list of its own
//!   yet); `.rows(..)` takes the rows and sets them [`ROWS_GAP`] apart. With **no rows**
//!   (`.rows([])`, or neither call) the optional `.empty(el)` shows in the list's place,
//!   centred, with the search still above it.
//! - **A fixed rail**: `.list_scrolls(false)` puts the list in the column as it is, with no
//!   scroll view, fade or inset: the caller lays out the whole column (a title, a search
//!   field, page tabs, foot rows) and gives it `.grow(1.0)` for the room under the search
//!   slot. The settings screen's rail is this.
//! - **Rule**: one device pixel (`t.hair`) wide, in `t.p.border_muted`, the column's height.
//! - **Detail**: the room that is left, clipped to it and with no padding of its own: the
//!   caller's page brings its scroller and its rails. It reads as the window's `main`
//!   landmark; where a window already has one (the shell's panel is the `main`) or holds
//!   several of these, `.detail_label("Labs")` makes it a `region` named so instead.
//!
//! The selection is the app's: the rows the caller builds mark it and report presses, and the
//! detail is whatever it passes. Parts are keyed `<key>-list`, `-search`, `-list-scroll` (the
//! scrolling viewport; the app's own scroll position follows its key), `-list-content`,
//! `-empty`, `-rule` and `-detail`.

use rune::{El, ScrollFade, col, el, row};

use crate::foundations::{METRICS, SPACE, Theme};
use crate::scroller::{Bar, scroller};

/// The list column's width unless `.list_width(..)` says otherwise (hex's `LIST_W`).
pub const LIST_W: f32 = METRICS.list_w;
/// How far the search slot and the list sit in from the column's edges, so a row's hover fill
/// floats clear of the window's edge and of the rule.
pub const LIST_PX: f32 = SPACE.md;
/// The search slot's room above and below.
const SEARCH_PT: f32 = SPACE.md;
const SEARCH_PB: f32 = SPACE.sm;
/// Between the rows `.rows(..)` takes.
pub const ROWS_GAP: f32 = SPACE.xxs;
/// How far the list's edges fade over, and how far a row scrolled into view stops from them.
const FADE: f32 = SPACE.xl;

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// `MasterDetail::new("labs").search(field).rows(rows).empty(note).detail(pane).build::<App>(t)`.
pub struct MasterDetail {
    key: String,
    list: Option<El>,
    list_w: f32,
    list_scrolls: bool,
    search: Option<El>,
    empty: Option<El>,
    detail: Option<El>,
    detail_label: Option<String>,
    rule: bool,
}

impl MasterDetail {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            list: None,
            list_w: LIST_W,
            list_scrolls: true,
            search: None,
            empty: None,
            detail: None,
            detail_label: None,
            rule: true,
        }
    }

    /// Whether a hairline divides the list from the detail (the default). Off where the two
    /// already read apart, as the settings screen's rail and page on one surface.
    pub fn rule(mut self, on: bool) -> Self {
        self.rule = on;
        self
    }

    /// The list, built by the caller: it scrolls in the column unless
    /// [`list_scrolls`](Self::list_scrolls) is off. Give it only when there is something in
    /// it: without a list the [`empty`](Self::empty) slot shows.
    pub fn list(mut self, list: El) -> Self {
        self.list = Some(list);
        self
    }

    /// The list's rows, in order, `ROWS_GAP` apart. No rows, no list.
    pub fn rows(mut self, rows: impl IntoIterator<Item = El>) -> Self {
        let rows: Vec<El> = rows.into_iter().collect();
        self.list = (!rows.is_empty()).then(|| col().w_full().gap(ROWS_GAP).children(rows));
        self
    }

    /// The column's width in points ([`LIST_W`] unless set).
    pub fn list_width(mut self, w: f32) -> Self {
        self.list_w = w;
        self
    }

    /// Whether the list scrolls, faded, inside the column (the default). Off, the caller's list
    /// is the column's own layout: see the module's note on a fixed rail.
    pub fn list_scrolls(mut self, on: bool) -> Self {
        self.list_scrolls = on;
        self
    }

    /// A field pinned above the list.
    pub fn search(mut self, field: El) -> Self {
        self.search = Some(field);
        self
    }

    /// What the list's place shows while it has no rows (an
    /// [`EmptyState`](crate::feedback::EmptyState) or a line of text).
    pub fn empty(mut self, note: El) -> Self {
        self.empty = Some(note);
        self
    }

    /// The detail: the page of what the list selects.
    pub fn detail(mut self, detail: El) -> Self {
        self.detail = Some(detail);
        self
    }

    /// Reads the detail as a `region` named `label` instead of the window's `main`.
    pub fn detail_label(mut self, label: impl Into<String>) -> Self {
        self.detail_label = Some(label.into());
        self
    }

    /// `S` is the app's state, which the list's scroll view reports its size to.
    pub fn build<S: 'static>(self, t: Theme) -> El {
        let key = self.key;
        let mut list = col().key(part(&key, "list")).w(self.list_w).h_full();
        if let Some(search) = self.search {
            list = list.child(col().key(part(&key, "search")).w_full().px(LIST_PX).pt(SEARCH_PT).pb(SEARCH_PB).child(search));
        }
        list = match (self.list, self.empty) {
            (Some(items), _) if self.list_scrolls => {
                let viewport = col().w_full().grow(1.0).shrink().min_h(0.0).scroll_fade(ScrollFade::strength(FADE)).scroll_margin(FADE);
                let content = col().key(part(&key, "list-content")).w_full().px(LIST_PX).child(items);
                list.child(scroller(part(&key, "list-scroll")).bar(Bar::ScrollView).build::<S>(t.p, viewport, content))
            }
            (Some(items), _) => list.child(items),
            (None, Some(note)) => list.child(col().key(part(&key, "empty")).w_full().grow(1.0).min_h(0.0).px(LIST_PX).center().child(note)),
            (None, None) => list,
        };

        let rule = self.rule.then(|| el().key(part(&key, "rule")).w(t.hair).h_full().fill(t.p.border_muted).a11y_hidden());
        let mut detail = col().key(part(&key, "detail")).grow(1.0).min_w(0.0).h_full().clip_soft(0.0);
        detail = match self.detail_label {
            Some(label) => detail.role("region").label(label),
            None => detail.role("main"),
        };
        if let Some(d) = self.detail {
            detail = detail.child(d);
        }
        row().key(key).w_full().h_full().child(list).children(rule).child(detail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, info, inside, mount};
    use crate::foundations::TextRole;

    const W: f32 = 440.0;
    const H: f32 = 300.0;
    const ROW_H: f32 = 28.0;

    fn rows(n: usize) -> Vec<El> {
        (0..n).map(|i| el().key(format!("row{i}")).w_full().h(ROW_H)).collect()
    }

    fn field() -> El {
        el().key("field").w_full().h(28.0)
    }

    fn pane() -> El {
        el().key("pane").w_full().h_full()
    }

    fn framed(md: MasterDetail, t: Theme<'static>) -> El {
        md.build::<Mounted>(t).key("md").size(W, H)
    }

    fn plain(t: Theme<'static>) -> El {
        framed(MasterDetail::new("m").search(field()).rows(rows(3)).detail(pane()), t)
    }

    fn narrow(t: Theme<'static>) -> El {
        framed(MasterDetail::new("m").list_width(240.0).rows(rows(3)).detail(pane()), t)
    }

    fn empty(t: Theme<'static>) -> El {
        framed(MasterDetail::new("m").search(field()).rows([]).empty(t.typeset(TextRole::Description, "No labs yet").key("note")).detail(pane()), t)
    }

    fn long(t: Theme<'static>) -> El {
        framed(MasterDetail::new("m").search(field()).rows(rows(40)).detail(pane()), t)
    }

    fn rail(t: Theme<'static>) -> El {
        framed(
            MasterDetail::new("m")
                .list_width(240.0)
                .list_scrolls(false)
                .list(col().key("rail").w_full().grow(1.0).child(el().key("rail-title").h(28.0)))
                .detail(pane()),
            t,
        )
    }

    fn labelled(t: Theme<'static>) -> El {
        framed(MasterDetail::new("m").rows(rows(1)).detail(pane()).detail_label("Lab"), t)
    }

    #[test]
    fn layout_master_detail_without_its_rule_puts_the_detail_against_the_list() {
        fn bare(t: Theme<'static>) -> El {
            framed(MasterDetail::new("m").rows(rows(1)).detail(pane()).rule(false), t)
        }
        let rt = mount(both()[0], bare);
        assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("m-rule")), "no rule");
        let (list, detail) = (info(&rt, "m-list"), info(&rt, "m-detail"));
        assert_eq!(detail.rect[0], list.rect[0] + list.rect[2]);
    }

    #[test]
    fn layout_master_detail_list_column_is_320_wide_unless_told() {
        for t in both() {
            let rt = mount(t, plain);
            let (md, list) = (info(&rt, "md"), info(&rt, "m-list"));
            assert_eq!(LIST_W, 320.0);
            assert_eq!((list.rect[0], list.rect[2], list.rect[3]), (md.rect[0], LIST_W, H), "full height, at the leading edge");
            let rt = mount(t, narrow);
            assert_eq!(info(&rt, "m-list").rect[2], 240.0, "the settings rail's width");
        }
    }

    #[test]
    fn layout_master_detail_search_is_pinned_above_the_list_on_its_inset() {
        let rt = mount(both()[0], plain);
        let (list, search, scroll) = (info(&rt, "m-list"), info(&rt, "m-search"), info(&rt, "m-list-scroll"));
        let field = info(&rt, "field");
        assert!(search.rect[1] + search.rect[3] <= scroll.rect[1], "the search is above the scrolling list");
        assert_eq!(field.rect[0] - list.rect[0], LIST_PX);
        assert_eq!(field.rect[1] - list.rect[1], SEARCH_PT);
        assert_eq!(scroll.rect[1], search.rect[1] + search.rect[3]);
        assert_eq!(scroll.rect[1] + scroll.rect[3], list.rect[1] + list.rect[3], "the list takes the rest of the column");
        assert_eq!(info(&rt, "row0").rect[0] - list.rect[0], LIST_PX, "rows sit on the same inset");
    }

    #[test]
    fn layout_master_detail_the_rule_is_a_hairline_between_list_and_detail() {
        for t in both() {
            let rt = mount(t, plain);
            let (list, rule) = (info(&rt, "m-list"), info(&rt, "m-rule"));
            assert_eq!((rule.rect[2], rule.fill), (t.hair, t.p.border_muted));
            assert_eq!(rule.rect[0], list.rect[0] + list.rect[2]);
            assert_eq!(rule.rect[3], H, "the full height");
            assert!(a11y(&rt, "m-rule").is_none(), "decoration");
        }
    }

    #[test]
    fn layout_master_detail_the_detail_fills_the_rest_as_the_main_landmark() {
        for t in both() {
            let rt = mount(t, plain);
            let (md, rule, detail) = (info(&rt, "md"), info(&rt, "m-rule"), info(&rt, "m-detail"));
            assert_eq!(detail.rect[0], rule.rect[0] + rule.rect[2]);
            assert_eq!(detail.rect[0] + detail.rect[2], md.rect[0] + md.rect[2], "to the trailing edge");
            assert_eq!((detail.rect[1], detail.rect[3]), (md.rect[1], H));
            assert_eq!(detail.role, "main");
            assert_eq!(inside(&rt, "m-detail", "pane").rect[2], detail.rect[2], "the caller's page fills it");
        }
        let rt = mount(both()[0], labelled);
        let d = info(&rt, "m-detail");
        assert_eq!((d.role, d.label.as_deref()), ("region", Some("Lab")));
    }

    #[test]
    fn layout_master_detail_the_empty_slot_shows_in_place_of_the_list() {
        let rt = mount(both()[0], empty);
        let (list, search, slot, note) = (info(&rt, "m-list"), info(&rt, "m-search"), info(&rt, "m-empty"), info(&rt, "note"));
        assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("m-list-scroll")), "no list, no scroll view");
        assert!(slot.rect[1] >= search.rect[1] + search.rect[3], "the search stays above it");
        assert_eq!(slot.rect[1] + slot.rect[3], list.rect[1] + list.rect[3], "it takes the rest of the column");
        let (cx, cy) = (note.rect[0] + note.rect[2] / 2.0, note.rect[1] + note.rect[3] / 2.0);
        assert!((cx - (slot.rect[0] + slot.rect[2] / 2.0)).abs() <= 1.0 && (cy - (slot.rect[1] + slot.rect[3] / 2.0)).abs() <= 1.0, "centred");
        let rt = mount(both()[0], plain);
        assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("m-empty")), "rows hide it");
    }

    #[test]
    fn layout_master_detail_a_long_list_scrolls_under_the_search() {
        let mut rt = mount(both()[0], long);
        let (scroll, last) = (info(&rt, "m-list-scroll"), info(&rt, "row39"));
        assert!(last.rect[1] > scroll.rect[1] + scroll.rect[3], "the last row is below the fold");
        let first = info(&rt, "row0").rect[1];
        let (x, y) = (scroll.rect[0] + scroll.rect[2] / 2.0, scroll.rect[1] + scroll.rect[3] / 2.0);
        for _ in 0..30 {
            rt.wheel(x, y, -120.0);
            rt.frame(1.0 / 60.0);
        }
        for _ in 0..120 {
            rt.frame(1.0 / 60.0);
        }
        assert!(info(&rt, "row0").rect[1] < first, "the rows moved up");
        assert_eq!(info(&rt, "m-search").rect[1], 0.0, "the search stays where it was");
        let last = info(&rt, "row39");
        assert!(last.rect[1] + last.rect[3] <= scroll.rect[1] + scroll.rect[3] + 0.5, "the last row came into view");
    }

    #[test]
    fn layout_master_detail_a_fixed_rail_lays_itself_out() {
        let rt = mount(both()[1], rail);
        let (list, title) = (info(&rt, "m-list"), info(&rt, "rail-title"));
        assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("m-list-scroll") || e.key.as_deref() == Some("m-list-content")));
        assert_eq!((list.rect[2], title.rect[0]), (240.0, list.rect[0]), "no inset, no scroll view");
        assert_eq!(info(&rt, "rail").rect[3], H, "its grow takes the column");
        assert_eq!(info(&rt, "m-rule").rect[0], list.rect[0] + 240.0);
    }
}
