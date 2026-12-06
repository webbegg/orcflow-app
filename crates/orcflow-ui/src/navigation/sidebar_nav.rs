//! SidebarNav: a sidebar's rows in sections, one tab stop with arrow keys (hex's `sidebar`
//! item column, the lists of the shell's sidebar and settings rail).
//!
//! ```ignore
//! SidebarNav::new("sidebar-nav")
//!     .section(NavSection::new("sidebar-views").items(views.iter().map(|v| {
//!         NavItem::new(format!("sidebar-view-{}", v.id), v.title).selected(open == v.id)
//!             .on_select(move |s: &mut App, _| s.open(v.id))
//!     })))
//!     .section(NavSection::new("settings-plugin-tabs").heading("From plugins").items(more))
//!     .reveal(true)
//!     .build(t)
//! ```
//!
//! - **Sections** stack in a column keyed `<key>`, [`SPACE.md`](crate::foundations::SPACE)
//!   apart (`.gap(..)` changes it). Each [`NavSection`] is a `tablist` keyed as the caller keys
//!   it (the shell's lists are `sidebar-views`, `settings-tabs`, `settings-plugin-tabs`), its
//!   rows [`SPACE.xxs`](crate::foundations::SPACE) apart. `.items(..)` on the nav itself is
//!   the flat form: one section with no heading, keyed `<key>-list`.
//! - **Heading**: the section's optional title above its tablist, in the settings rail's
//!   look (13 pt medium, muted, inset [`HEADING_PX`], [`SPACE.xs`](crate::foundations::SPACE)
//!   above its first row's gap). It is a level-2 `heading` (the app's title is the page's
//!   level 1 and the sidebar's sections sit under it) keyed `<section>-heading`, and it names
//!   the tablist; it sits outside it, so the tablist holds tabs only. A section without a
//!   heading may take a `.label(..)` instead; with neither, the tablist is unnamed (the
//!   sidebar's own landmark names it).
//! - **Folding**: a section with a heading may be [`collapsible`](NavSection::collapsible).
//!   Its heading is then a full-width row with a [`DisclosureArrow`] at its end, a `button`
//!   keyed `<section>-toggle` that reads as expanded or collapsed, inside the `heading`; a
//!   press, Enter or Space asks the app to flip it. Folded, the section's rows are not built
//!   at all (no focus, nothing to reveal): whether a section is open is the app's, which
//!   should open the one holding a row it selects from outside.
//! - **Keyboard**: each tablist is a `focus_group`: **one tab stop**, on the selected row (the
//!   first when none is). Up, Down, Left, Right, Home and End move focus between its rows
//!   and, because Rune's `tab` role follows focus, select the row they land on (as the
//!   shell's rows have always done); Enter or Space presses the focused one. Tab leaves the
//!   section for the next one. Focus brought to a row scrolls it into view.
//! - **Reveal**: with [`reveal`](SidebarNav::reveal) on, the selected row scrolls into view
//!   when the selection changes, from outside (the app opens a view from the palette) as well
//!   as by a press. That needs the nav to sit in a scroller; see the method.
//!
//! Where people are belongs to the app: each [`NavItem`] says whether it is selected.

use rune::{El, GROWTH, GrowthSpec, Tx, col, edge, row, text};
use rune_kit::Acts;

use super::nav_item::NavItem;
use crate::elements::disclosure::DisclosureArrow;
use crate::focus::FocusExt as _;
use crate::foundations::space::COMPACT;
use crate::foundations::{RADIUS, SPACE, Theme};
use crate::style::{HOVER_FADE, UI_MED};

/// A heading's inset: in from the rail the rows' fill starts on, so its text sits over the
/// rows' (`SPACE.sm` text inset less this).
pub const HEADING_PX: f32 = 6.0;
/// A heading's outline level: under the page's title.
const HEADING_LEVEL: u32 = 2;
/// Between a section's rows.
const ROW_GAP: f32 = SPACE.xxs;
/// Between sections.
const SECTION_GAP: f32 = SPACE.md;
/// A folding heading's arrow: small, beside 13 pt text.
const FOLD_ARROW: f32 = 14.0;
/// A folding heading's text to its arrow.
const FOLD_GAP: f32 = SPACE.xs;
/// How many viewports of rows stay built either side of the one in sight, and how near its
/// edge the window moves: Rune's most, so a sidebar's rows are all built (for focus, Home and
/// End, and the accessibility tree) in all but lists of hundreds. Virtualizing is here only for
/// the reveal.
const OVERSCAN: (f32, f32) = (8.0, 4.0);

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// One row of a section: a [`NavItem`] the nav builds with its theme, or an element built
/// already (it must be keyed, and a `tab`).
pub enum NavEntry {
    Item(NavItem),
    Row(El),
}

impl From<NavItem> for NavEntry {
    fn from(item: NavItem) -> Self {
        NavEntry::Item(item)
    }
}

impl From<El> for NavEntry {
    fn from(row: El) -> Self {
        NavEntry::Row(row)
    }
}

/// A tablist of rows under an optional heading: `NavSection::new("settings-tabs")
/// .heading("From plugins").items(rows)`.
pub struct NavSection {
    key: String,
    heading: Option<String>,
    label: Option<String>,
    entries: Vec<NavEntry>,
    /// Whether the section is open, and what flipping it does, when it folds.
    fold: Option<(bool, Acts)>,
}

impl NavSection {
    /// The section's tablist is keyed `key`; its parts are `<key>-group` (the heading with the
    /// tablist, when there is a heading), `<key>-heading` and, when it folds, `<key>-toggle`.
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), heading: None, label: None, entries: Vec::new(), fold: None }
    }

    /// The section folds under its [`heading`](Self::heading) (without one this does nothing):
    /// `open` says whether its rows show, and `on_toggle` should flip that in the app's state.
    pub fn collapsible<S: 'static>(mut self, open: bool, on_toggle: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = Acts::new();
        acts.press_tx(on_toggle);
        self.fold = Some((open, acts));
        self
    }

    /// A title over the rows; it also names the tablist.
    pub fn heading(mut self, heading: impl Into<String>) -> Self {
        self.heading = Some(heading.into());
        self
    }

    /// The tablist's name when it has no heading to give it one.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The next row.
    pub fn item(mut self, row: impl Into<NavEntry>) -> Self {
        self.entries.push(row.into());
        self
    }

    /// Several rows, in order: [`NavItem`]s, or elements built already.
    pub fn items<E: Into<NavEntry>>(mut self, rows: impl IntoIterator<Item = E>) -> Self {
        self.entries.extend(rows.into_iter().map(Into::into));
        self
    }

    fn build(self, t: Theme, reveal: bool) -> El {
        let p = t.p;
        let key = self.key;
        let heading_key = part(&key, "heading");
        let rows = self.entries.into_iter().map(|e| match e {
            NavEntry::Item(item) => item.build(t),
            NavEntry::Row(row) => row,
        });
        let mut list = col().key(key.clone()).role("tablist").focus_group().gap(ROW_GAP).children(rows);
        if reveal {
            // Rune reveals the selected row of a virtualized stack when the selection changes.
            list = list
                .growth(GrowthSpec { spring: GROWTH, edge: edge::NO_MASK })
                .virtualize(COMPACT.row_h)
                .virtual_overscan(OVERSCAN.0, OVERSCAN.1)
                .reveal_selected(true);
        }
        match (self.heading, self.label) {
            (Some(heading), _) if self.fold.is_some() => {
                let (open, acts) = self.fold.unwrap_or_else(|| (true, Acts::new()));
                let toggle = row()
                    .key(part(&key, "toggle"))
                    .role("button")
                    .label(heading.clone())
                    .expanded(open)
                    .w_full()
                    .h(COMPACT.row_h)
                    .px(HEADING_PX)
                    .gap(FOLD_GAP)
                    .center_y()
                    .radius(RADIUS.md)
                    .focusable(true)
                    .focus_inset(p)
                    .press_on_return()
                    .child(text(heading.clone()).font(UI_MED).color(p.muted).grow(1.0).min_w(0.0).truncate().a11y_hidden())
                    .child(DisclosureArrow::new(open).size(FOLD_ARROW).color(t.faint()).build(t));
                let toggle = acts.apply(t.k.interactive_with(toggle, p.layer1, p.layer3), true).hover_motion(HOVER_FADE, HOVER_FADE);
                let title = col().key(heading_key.clone()).role("heading").level(HEADING_LEVEL).label(heading).w_full().child(toggle);
                let group = col().key(part(&key, "group")).gap(ROW_GAP).child(title);
                if open { group.child(list.labelled_by(heading_key)) } else { group }
            }
            (Some(heading), _) => {
                let title = text(heading)
                    .font(UI_MED)
                    .color(p.muted)
                    .px(HEADING_PX)
                    .pb(SPACE.xs)
                    .key(heading_key.clone())
                    .role("heading")
                    .level(HEADING_LEVEL);
                col().key(part(&key, "group")).gap(ROW_GAP).child(title).child(list.labelled_by(heading_key))
            }
            (None, Some(label)) => list.label(label),
            (None, None) => list,
        }
    }
}

/// `SidebarNav::new("sidebar-nav").section(..).reveal(true).build(t)`.
pub struct SidebarNav {
    key: String,
    sections: Vec<NavSection>,
    flat: Vec<NavEntry>,
    gap: f32,
    reveal: bool,
}

impl SidebarNav {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), sections: Vec::new(), flat: Vec::new(), gap: SECTION_GAP, reveal: false }
    }

    /// The next section.
    pub fn section(mut self, section: NavSection) -> Self {
        self.sections.push(section);
        self
    }

    /// Rows in a section of their own with no heading, keyed `<key>-list`, before any
    /// [`section`](Self::section): the flat sidebar.
    pub fn items<E: Into<NavEntry>>(mut self, rows: impl IntoIterator<Item = E>) -> Self {
        self.flat.extend(rows.into_iter().map(Into::into));
        self
    }

    /// Between sections: [`SPACE.md`](crate::foundations::SPACE) unless set.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Scroll the selected row into view when the selection changes (off unless set).
    ///
    /// Rune does this for one thing only: an [`El::virtualize`] stack with eager child rows
    /// and [`El::reveal_selected`], which notes its [`El::focus_selected`] row's key on every
    /// commit and scrolls to it when it differs from the last, wherever the change came from
    /// (a press, the palette, a restored session). Each tablist is made that stack, so:
    ///
    /// - **it must sit inside a scroller** (`scroller(..)`, `ScrollArea`), or Rune logs that
    ///   the stack is not in a scroll viewport and nothing is revealed; leave it off in a
    ///   sidebar that doesn't scroll;
    /// - **the first build reveals too**: a view opened at start-up shows its row;
    /// - **rows are windowed, widely**: only rows more than eight viewports from the one in
    ///   sight go unbuilt (taking no focus, out of the accessibility tree until scrolled
    ///   near), so a sidebar of a few hundred rows has them all;
    /// - **the layout is unchanged**: rows stay 28 pt tall, [`SPACE.xxs`](crate::foundations::SPACE)
    ///   apart, at the same places as without it (the row estimate is the compact row's 28,
    ///   which they are); the stack is Rune's growth stack without its streaming feather, so a row
    ///   added or removed eases the list's height instead of jumping.
    ///
    /// Hover-driven selection never scrolls; only a change of the selected row does.
    pub fn reveal(mut self, on: bool) -> Self {
        self.reveal = on;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let reveal = self.reveal;
        let mut sections = Vec::new();
        if !self.flat.is_empty() {
            let mut flat = NavSection::new(part(&self.key, "list"));
            flat.entries = self.flat;
            sections.push(flat);
        }
        sections.extend(self.sections);
        col().key(self.key).gap(self.gap).children(sections.into_iter().map(|s| s.build(t, reveal)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info};
    use crate::scroller::{Bar, scroller};
    use crate::style::{HOVER_FADE, UI, UI_MED};
    use rune::{Color, Cx, Env, Key, KeyEvent, Mods, Runtime, Tx, el, row};

    const VIEW_H: f32 = 120.0;
    const ROWS: usize = 30;
    /// `selected` when no row is.
    const NONE: usize = usize::MAX;

    struct Demo {
        t: Theme<'static>,
        selected: usize,
        reveal: bool,
        scrolled: bool,
        log: Vec<usize>,
    }

    fn rows(s: &Demo) -> impl Iterator<Item = NavItem> + use<> {
        let selected = s.selected;
        (0..ROWS).map(move |i| {
            NavItem::new(format!("r{i}"), format!("Row {i}")).selected(i == selected).on_select(move |s: &mut Demo, _: &mut Tx| {
                s.selected = i;
                s.log.push(i);
            })
        })
    }

    fn root(s: &Demo, _: &mut Cx<Demo>) -> El {
        let nav = SidebarNav::new("nav").reveal(s.reveal).section(NavSection::new("main").items(rows(s))).build(s.t);
        let content = col().w_full().padding(8.0).child(nav);
        let after = el().key("after").size(28.0, 28.0).role("button").label("After").focusable(true);
        let list = if s.scrolled {
            scroller("scroll").bar(Bar::Hidden).build::<Demo>(s.t.p, col().w(240.0).h(VIEW_H), content)
        } else {
            col().w(240.0).child(content)
        };
        el().key("window").w_full().h_full().child(col().child(list).child(after))
    }

    fn demo(t: Theme<'static>, scrolled: bool, reveal: bool) -> Runtime<Demo> {
        let mut rt = Runtime::new(Demo { t, selected: 0, reveal, scrolled, log: Vec::new() }, root, (480.0, 360.0), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt
    }

    fn settle(rt: &mut Runtime<Demo>) {
        for _ in 0..240 {
            if !rt.frame(1.0 / 60.0) {
                return;
            }
        }
        panic!("it did not come to rest");
    }

    fn rect_of(rt: &Runtime<Demo>, key: &str) -> Option<[f32; 4]> {
        rt.elements().iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).map(|e| e.rect)
    }

    /// `r` lies inside `view`, whole.
    fn within(r: [f32; 4], view: [f32; 4]) -> bool {
        r[1] >= view[1] && r[1] + r[3] <= view[1] + view[3]
    }

    fn key(rt: &mut Runtime<Demo>, key: Key, shift: bool) {
        rt.key(KeyEvent { key, mods: Mods { shift, ..Mods::default() } });
        rt.frame(0.0);
    }

    fn focused(rt: &Runtime<Demo>) -> Option<String> {
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)
    }

    #[test]
    fn navigation_sidebar_nav_reveals_a_row_selected_from_outside() {
        for t in both() {
            let mut rt = demo(t, true, true);
            settle(&mut rt);
            let view = info(&rt, "scroll").rect;
            assert!(within(info(&rt, "r0").rect, view));
            // The app opens a view far down (a palette command): nothing was pressed.
            rt.update(|s, _| s.selected = 25);
            settle(&mut rt);
            let r = rect_of(&rt, "r25").expect("the row is built once it is selected");
            assert!(within(r, view), "{r:?} is inside {view:?}");
            assert!(rt.state.log.is_empty());
            // And back up again.
            rt.update(|s, _| s.selected = 2);
            settle(&mut rt);
            assert!(within(info(&rt, "r2").rect, view));
            assert!(!within(rect_of(&rt, "r25").unwrap_or([0.0, -1000.0, 0.0, 0.0]), view), "the old row left the view");
        }
    }

    #[test]
    fn navigation_sidebar_nav_without_reveal_a_selection_out_of_view_stays_out() {
        let mut rt = demo(both()[0], true, false);
        settle(&mut rt);
        let view = info(&rt, "scroll").rect;
        rt.update(|s, _| s.selected = 25);
        settle(&mut rt);
        assert!(!within(info(&rt, "r25").rect, view), "off by default: the app scrolls it itself");
    }

    #[test]
    fn navigation_sidebar_nav_a_press_on_a_visible_row_does_not_scroll_the_list() {
        let mut rt = demo(both()[0], true, true);
        settle(&mut rt);
        let before = (info(&rt, "r0").rect, info(&rt, "r1").rect);
        let r = before.1;
        rt.pointer_down(r[0] + 4.0, r[1] + 4.0);
        rt.frame(0.0);
        rt.pointer_up(r[0] + 4.0, r[1] + 4.0);
        settle(&mut rt);
        assert_eq!(rt.state.log, [1]);
        assert!(info(&rt, "r1").item_selected);
        assert_eq!((info(&rt, "r0").rect, info(&rt, "r1").rect), before, "the rows did not move");
    }

    #[test]
    fn navigation_sidebar_nav_reveal_keeps_every_row_where_it_was() {
        let places = |reveal| {
            let mut rt = demo(both()[1], true, reveal);
            settle(&mut rt);
            (0..6).map(|i| info(&rt, &format!("r{i}")).rect).collect::<Vec<_>>()
        };
        assert_eq!(places(true), places(false));
        let rt = demo(both()[1], true, true);
        assert_eq!(info(&rt, "main").role, "tablist");
    }

    /// The row the shell draws today.
    fn shells_row(t: Theme<'static>, label: &'static str, on: bool) -> El {
        let p = t.p;
        row()
            .role("tab")
            .focusable(true)
            .focus_selected(on)
            .h(28.0)
            .px(8.0)
            .radius(6.0)
            .center_y()
            .fill(if on { p.layer3 } else { Color::TRANSPARENT })
            .hover(if on { p.layer3 } else { p.layer1 })
            .hover_motion(HOVER_FADE, HOVER_FADE)
            .child(rune::text(label).font(UI).color(if on { p.text } else { p.muted }).truncate())
    }

    /// What a window draws: every element's rect, fill and radius, and every text's ink.
    fn drawn<S>(rt: &Runtime<S>) -> Vec<(Option<String>, [f32; 4], Color, f32, Option<Color>)> {
        rt.elements().into_iter().filter(|e| e.role == "tab" || e.text.is_some()).map(|e| (e.text, e.rect, e.fill, e.radius, e.text_color)).collect()
    }

    #[test]
    fn navigation_sidebar_nav_two_sections_draw_as_the_settings_rail_does() {
        for t in both() {
            // `rail()`: two tablists, the second under a heading inside it, 12 apart.
            let shell = |t: Theme<'static>| {
                let p = t.p;
                col()
                    .w(240.0)
                    .gap(12.0)
                    .child(col().role("tablist").focus_group().gap(2.0).child(shells_row(t, "General", true)).child(shells_row(t, "About", false)))
                    .child(
                        col()
                            .role("tablist")
                            .focus_group()
                            .gap(2.0)
                            .child(rune::text("From plugins").font(UI_MED).color(p.muted).px(6.0).pb(4.0))
                            .child(shells_row(t, "Alpha", false)),
                    )
                    .child(col().h(20.0))
            };
            let ours = |t: Theme<'static>| {
                let nav = SidebarNav::new("nav")
                    .section(NavSection::new("tabs").items([NavItem::new("general", "General").selected(true), NavItem::new("about", "About")]))
                    .section(NavSection::new("plugins").heading("From plugins").item(NavItem::new("alpha", "Alpha")))
                    .build(t);
                col().w(240.0).gap(12.0).child(nav).child(col().h(20.0))
            };
            let (a, b) = (crate::elements::testing::mount(t, ours), crate::elements::testing::mount(t, shell));
            let (da, db) = (drawn(&a), drawn(&b));
            assert_eq!(da.len(), 7, "{da:?}");
            assert_eq!(da, db, "the same rows and heading, rect for rect and ink for ink");
        }
    }

    #[test]
    fn navigation_sidebar_nav_heading_is_a_level_two_heading_that_names_its_tablist() {
        for t in both() {
            let rt = crate::elements::testing::mount(t, |t| {
                SidebarNav::new("nav")
                    .section(NavSection::new("plugins").heading("From plugins").item(NavItem::new("alpha", "Alpha")))
                    .build(t)
                    .w(240.0)
            });
            let h = info(&rt, "plugins-heading");
            assert_eq!((h.role, h.level, h.text.as_deref(), h.text_color), ("heading", Some(2), Some("From plugins"), Some(t.p.muted)));
            let list = info(&rt, "plugins");
            assert_eq!(list.role, "tablist");
            assert_eq!(h.inset[0], HEADING_PX, "the heading is inset 6");
            assert_eq!(h.rect[0], list.rect[0]);
            let alpha = info(&rt, "alpha");
            assert_eq!(h.inset[3], SPACE.xs, "4 below the text");
            assert_eq!(alpha.rect[1] - (h.rect[1] + h.rect[3]), SPACE.xxs, "then the rows' gap");
            let node = a11y(&rt, "plugins").unwrap_or_default();
            assert_eq!(node["name"], "From plugins", "{node}");
            assert!(info(&rt, "plugins-group").rect[1] <= h.rect[1]);
        }
    }

    #[test]
    fn navigation_sidebar_nav_a_tablist_is_one_tab_stop_and_arrows_move_between_its_rows() {
        let mut rt = demo(both()[0], false, false);
        rt.update(|s, _| s.selected = 2);
        rt.frame(0.0);
        assert_eq!(info(&rt, "main").role, "tablist");
        key(&mut rt, Key::Tab, false);
        assert_eq!(focused(&rt).as_deref(), Some("r2"), "Tab lands on the selected row");
        assert!(rt.state.log.is_empty(), "landing selects nothing");
        // Tabs follow focus (Rune's rule for the `tab` role): the arrow moves and selects.
        key(&mut rt, Key::Down, false);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r3"), 3));
        key(&mut rt, Key::Up, false);
        key(&mut rt, Key::Up, false);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r1"), 1));
        key(&mut rt, Key::Right, false);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r2"), 2), "a tablist moves on Left and Right too");
        key(&mut rt, Key::End, false);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r29"), 29));
        key(&mut rt, Key::Home, false);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r0"), 0));
        assert_eq!(rt.state.log, [3, 2, 1, 2, 29, 0]);
        key(&mut rt, Key::Enter, false);
        assert_eq!(rt.state.log.last(), Some(&0), "Enter selects the focused row");
        // One stop: Tab leaves the whole list, and Shift+Tab comes back to the selected row.
        key(&mut rt, Key::Tab, false);
        assert_eq!(focused(&rt).as_deref(), Some("after"));
        key(&mut rt, Key::Tab, true);
        assert_eq!(focused(&rt).as_deref(), Some("r0"));
    }

    /// With reveal on (each tablist a virtualized stack in a scroller) the keys still walk it:
    /// the arrows and Space select, and End reaches the last row of a list within Rune's window.
    #[test]
    fn navigation_sidebar_nav_with_reveal_on_the_keys_walk_the_rows_and_space_selects() {
        let mut rt = demo(both()[0], true, true);
        rt.update(|s, _| s.selected = 2);
        settle(&mut rt);
        key(&mut rt, Key::Tab, false);
        assert_eq!(focused(&rt).as_deref(), Some("r2"));
        key(&mut rt, Key::Down, false);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r3"), 3));
        key(&mut rt, Key::End, false);
        settle(&mut rt);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r29"), 29));
        key(&mut rt, Key::Home, false);
        settle(&mut rt);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r0"), 0));
        rt.state.log.clear();
        key(&mut rt, Key::Text(" ".into()), false);
        assert_eq!(rt.state.log, [0], "Space presses the focused row");
    }

    #[test]
    fn navigation_sidebar_nav_with_nothing_selected_tab_enters_at_a_row_and_leaves_in_one() {
        let mut rt = demo(both()[0], false, false);
        rt.update(|s, _| s.selected = NONE);
        rt.frame(0.0);
        key(&mut rt, Key::Tab, false);
        let first = focused(&rt);
        assert!(first.as_deref().is_some_and(|k| k.starts_with('r')), "{first:?}");
        key(&mut rt, Key::Tab, false);
        assert_eq!(focused(&rt).as_deref(), Some("after"));
    }

    #[test]
    fn navigation_sidebar_nav_flat_items_make_one_headless_tablist_keyed_from_the_nav() {
        let rt = crate::elements::testing::mount(both()[0], |t| {
            let built = NavItem::new("b", "Built").build(t);
            SidebarNav::new("nav").items([NavEntry::from(NavItem::new("a", "First")), NavEntry::from(built)]).build(t).w(240.0)
        });
        let list = info(&rt, "nav-list");
        assert_eq!(list.role, "tablist");
        assert_eq!(list.rect[3], 28.0 * 2.0 + 2.0, "two rows and a gap");
        assert!(rt.elements().iter().all(|e| e.role != "heading"));
        assert!(a11y(&rt, "a").is_some() && a11y(&rt, "b").is_some());
    }

    #[test]
    fn navigation_sidebar_nav_a_headless_section_may_be_named_by_a_label() {
        let rt = crate::elements::testing::mount(both()[0], |t| {
            SidebarNav::new("nav").section(NavSection::new("main").label("Views").item(NavItem::new("a", "First"))).build(t)
        });
        assert_eq!(a11y(&rt, "main").unwrap_or_default()["name"], "Views");
    }

    /// A sidebar with a folding section "Forms" (two rows) over a plain one.
    struct Folds {
        t: Theme<'static>,
        open: bool,
        log: Vec<&'static str>,
    }

    fn folds(s: &Folds, _: &mut Cx<Folds>) -> El {
        let forms = NavSection::new("forms")
            .heading("Forms")
            .collapsible(s.open, |s: &mut Folds, _: &mut Tx| {
                s.open = !s.open;
                s.log.push("toggle");
            })
            .items([NavItem::new("inputs", "Inputs").selected(true), NavItem::new("choices", "Choices")]);
        let more = NavSection::new("more").heading("More").item(NavItem::new("other", "Other"));
        col().w(240.0).child(SidebarNav::new("nav").section(forms).section(more).build(s.t))
    }

    fn mount_folds(t: Theme<'static>) -> Runtime<Folds> {
        let mut rt = Runtime::new(Folds { t, open: true, log: Vec::new() }, folds, (480.0, 360.0), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn navigation_sidebar_nav_a_collapsible_heading_is_a_button_that_folds_its_rows() {
        for t in both() {
            let mut rt = mount_folds(t);
            let toggle = a11y(&rt, "forms-toggle").unwrap_or_default();
            assert_eq!((toggle["role"].as_str(), toggle["name"].as_str()), (Some("button"), Some("Forms")), "{toggle}");
            assert_eq!(info(&rt, "forms-toggle").expanded, Some(true), "reads expanded");
            assert_eq!(a11y(&rt, "forms-heading").unwrap_or_default()["role"], "heading");
            assert_eq!(a11y(&rt, "forms").unwrap_or_default()["name"], "Forms", "the heading still names the tablist");
            let (heading, other) = (info(&rt, "forms-heading").rect, info(&rt, "more-heading").rect);
            let r = info(&rt, "forms-toggle").rect;
            rt.pointer_down(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
            rt.pointer_up(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
            for _ in 0..60 {
                rt.frame(1.0 / 60.0);
            }
            assert_eq!(rt.state.log, ["toggle"]);
            assert!(rect_of_folds(&rt, "inputs").is_none() && rect_of_folds(&rt, "forms").is_none(), "folded: no rows");
            assert_eq!(info(&rt, "forms-toggle").expanded, Some(false), "reads collapsed");
            assert_eq!(info(&rt, "forms-heading").rect, heading, "the heading stays put");
            assert!(info(&rt, "more-heading").rect[1] < other[1], "the next section moves up");
        }
    }

    #[test]
    fn navigation_sidebar_nav_a_collapsible_heading_is_a_tab_stop_enter_toggles() {
        let mut rt = mount_folds(both()[0]);
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(0.0);
        assert_eq!(rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).as_deref(), Some("forms-toggle"));
        rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["toggle"]);
        assert!(!rt.state.open);
        rt.key(KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() });
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["toggle", "toggle"], "Space too");
        assert!(rt.state.open);
        assert_eq!(a11y(&rt, "forms").unwrap_or_default()["name"], "Forms", "open again, the heading names the tablist");
    }

    fn rect_of_folds(rt: &Runtime<Folds>, key: &str) -> Option<[f32; 4]> {
        rt.elements().iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).map(|e| e.rect)
    }
}
