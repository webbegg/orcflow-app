//! NavItem: one row of a sidebar's navigation (hex's `nav_item`, the rows of the shell's sidebar
//! and settings rail).
//!
//! `NavItem::new("sidebar-view-home", "Home").selected(on).icon(&ic::HOME).count(3)
//! .on_select(|s: &mut App, _| s.open("home")).build(t)` is a one-line **tab**: a `row_h`
//! (28 pt, compact) row on `RADIUS.md`, text inset `SPACE.sm`, drawn in `t.p`'s layers.
//!
//! - **The key** you give `new` is the row's own, as it is: a caller that must keep a key
//!   (`sidebar-view-<id>`) keeps it. Parts are `<key>-icon`, `-label`, `-count` and
//!   `-accessory`.
//! - **Look**: at rest the row is clear and its label muted; hovered, it takes `layer1`;
//!   selected it takes `layer3` (hover keeps it there) and the label the full text ink. The
//!   hover fades on [`HOVER_FADE`], as the shell's rows do. A leading **icon** is 16 pt in
//!   the label's ink; a trailing **count** (tabular, muted) or **accessory** (any element,
//!   such as a keycap or a status dot) sits at the row's end.
//! - **Named once**: the row is a `tab` named by its label; the label, icon and count are out
//!   of the accessibility tree, and the count is the tab's description. The selected row is
//!   read as selected ([`El::focus_selected`]) and is the stop Tab visits in its
//!   [`SidebarNav`](super::sidebar_nav::SidebarNav).
//! - **Selecting** happens on pointer down, instantly ([`Tx::instant`]): a sidebar answers
//!   the press, it doesn't animate towards it. Where people are belongs to the app: pass
//!   `.selected(..)` and change it in [`on_select`](NavItem::on_select).
//! - **Focus** shows the library's ring inside the row's edge: the row is full width and
//!   sits where a scroller clips an outer ring.

use rune::{El, Icon, Tx, el, icon, row};

use crate::focus::FocusExt;
use crate::foundations::space::COMPACT;
use crate::foundations::{RADIUS, SPACE, TextRole, Theme};
use crate::style::{HOVER_FADE, UI};

/// The icon's size: the metrics' `icon`.
const ICON: f32 = 16.0;
/// Between the icon, the label and the trailing count.
const GAP: f32 = SPACE.sm;

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// `NavItem::new("sidebar-view-home", "Home").selected(true).on_select(..).build(t)`.
pub struct NavItem {
    key: String,
    label: String,
    selected: bool,
    icon: Option<&'static Icon>,
    count: Option<usize>,
    accessory: Option<El>,
    /// The press, made at `build` over the app's state type.
    select: Option<Box<dyn FnOnce(El) -> El>>,
}

impl NavItem {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self { key: key.into(), label: label.into(), selected: false, icon: None, count: None, accessory: None, select: None }
    }

    /// Whether this is the open place: the app's state. Not selected unless set.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// A 16 pt glyph before the label, in the label's ink.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// How many things are behind the row (unread, items): a muted, tabular number at its
    /// end, read as the tab's description. Replaces an [`accessory`](Self::accessory).
    pub fn count(mut self, n: usize) -> Self {
        self.count = Some(n);
        self
    }

    /// Any element at the row's end (a keycap, a dot, a spinner); decoration only, so it takes
    /// no presses of its own and is out of the accessibility tree. Replaces a
    /// [`count`](Self::count).
    pub fn accessory(mut self, e: El) -> Self {
        self.accessory = Some(e);
        self
    }

    /// The row pressed (a mouse's pointer going down, a tap, Enter or Space on it): `f`
    /// should store it as the app's selected place. A press runs it once, not again on release.
    pub fn on_select<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.select = Some(Box::new(move |row: El| {
            row.press_on_down().press_on_return().on_press_tx(move |s: &mut S, tx: &mut Tx| {
                tx.instant();
                f(s, tx)
            })
        }));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let p = t.p;
        let on = self.selected;
        let ink = if on { p.text } else { p.muted };
        let key = self.key;

        let mut item = row()
            .key(key.clone())
            .role("tab")
            .label(self.label.clone())
            .focusable(true)
            .focus_selected(on)
            .focus_inset(p)
            .h(COMPACT.row_h)
            .px(SPACE.sm)
            .radius(RADIUS.md)
            .center_y()
            .fill(if on { p.layer3 } else { rune::Color::TRANSPARENT })
            .hover(if on { p.layer3 } else { p.layer1 })
            .hover_motion(HOVER_FADE, HOVER_FADE);
        let trailing = self.count.is_some() || self.accessory.is_some();
        if trailing || self.icon.is_some() {
            item = item.gap(GAP);
        }
        if let Some(glyph) = self.icon {
            item = item.child(icon(glyph, ICON).key(part(&key, "icon")).color(ink).a11y_hidden());
        }
        let mut label = rune::text(self.label).font(UI).color(ink).truncate().key(part(&key, "label")).a11y_hidden();
        if trailing {
            // The label takes what the end leaves, and gives way first.
            label = label.grow(1.0).min_w(0.0);
        }
        item = item.child(label);
        if let Some(n) = self.count {
            item = item.description(n.to_string()).child(
                t.typeset(TextRole::Description, n.to_string())
                    .font(t.tabular(t.font(TextRole::Description)))
                    .color(p.muted)
                    .key(part(&key, "count"))
                    .a11y_hidden(),
            );
        } else if let Some(e) = self.accessory {
            item = item.child(el().key(part(&key, "accessory")).a11y_hidden().child(e));
        }
        match self.select {
            Some(select) => select(item),
            None => item,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, info, mount};
    use rune::{Color, KeyEvent, Runtime};

    fn plain(t: Theme<'static>) -> El {
        NavItem::new("n", "Home").build(t).w(240.0)
    }

    fn chosen(t: Theme<'static>) -> El {
        NavItem::new("n", "Home").selected(true).build(t).w(240.0)
    }

    fn full(t: Theme<'static>) -> El {
        NavItem::new("n", "Inbox")
            .icon(&rune_theme_opencode::icons::LAYOUT_LEFT)
            .count(12)
            .on_select(|s: &mut Mounted, _: &mut Tx| s.log.push("select"))
            .build(t)
            .w(240.0)
    }

    /// The row the shell draws today, as `views()` and the settings rail wrote it.
    fn shells_row(t: Theme<'static>, on: bool) -> El {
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
            .child(rune::text("Home").font(UI).color(if on { p.text } else { p.muted }).truncate())
            .w(240.0)
    }

    fn shell_at(t: Theme<'static>) -> El {
        rune::col().gap(2.0).child(shells_row(t, false).key("a")).child(shells_row(t, true).key("b"))
    }

    #[test]
    fn navigation_nav_item_default_row_is_the_shells_row_in_both_themes() {
        for t in both() {
            let p = t.p;
            for (view, on) in [(plain as fn(Theme<'static>) -> El, false), (chosen, true)] {
                let rt = mount(t, view);
                let r = info(&rt, "n");
                assert_eq!(r.rect[3], 28.0, "28 pt tall");
                assert_eq!((r.radius, r.fill), (6.0, if on { p.layer3 } else { Color::TRANSPARENT }));
                assert_eq!(r.inset[0], 8.0, "text inset 8");
                assert_eq!(r.role, "tab");
                let l = info(&rt, "n-label");
                assert_eq!(l.rect[0] - r.rect[0], 8.0, "the label starts 8 in from the row");
                assert_eq!(l.text_color, Some(if on { p.text } else { p.muted }));
                assert_eq!(l.text.as_deref(), Some("Home"));
                assert!(l.truncate);
                assert_eq!(l.rect[1] - r.rect[1], (r.rect[3] - l.rect[3]) / 2.0);
            }
        }
    }

    /// The rows a list of two draws, as `(rect, radius, fill, hover)` and their label's
    /// `(rect, ink)`, by the order they come in.
    fn drawn(rt: &Runtime<Mounted>) -> Vec<([f32; 4], f32, Color, f32, [f32; 4], Option<Color>)> {
        let all = rt.elements();
        all.iter()
            .filter(|e| e.role == "tab")
            .map(|r| {
                let l = all.iter().find(|e| e.text.as_deref() == Some("Home") && e.path.starts_with(&r.path)).expect("its label");
                (r.rect, r.radius, r.fill, r.hover, l.rect, l.text_color)
            })
            .collect()
    }

    #[test]
    fn navigation_nav_item_matches_the_shells_row_rect_for_rect() {
        for t in both() {
            let ours = mount(t, |t| rune::col().gap(2.0).child(plain(t).key("a")).child(chosen(t).key("b")));
            let theirs = mount(t, shell_at);
            let (a, b) = (drawn(&ours), drawn(&theirs));
            assert_eq!(a.len(), 2);
            assert_eq!(a, b, "the same rows, rects, radii, fills and inks");
        }
    }

    #[test]
    fn navigation_nav_item_hover_fades_in_as_the_shells_rows_do() {
        let mut rt = mount(both()[0], plain);
        let r = info(&rt, "n").rect;
        rt.pointer_move(r[0] + 20.0, r[1] + 10.0);
        rt.frame(1.0 / 60.0);
        let early = info(&rt, "n").hover;
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        let lit = info(&rt, "n").hover;
        assert!(early > 0.0 && early < 1.0 && lit == 1.0, "it fades on HOVER_FADE, not at once: {early} then {lit}");
    }

    #[test]
    fn navigation_nav_item_is_a_tab_named_by_its_label_once() {
        let rt = mount(both()[0], full);
        let h = info(&rt, "n");
        assert_eq!((h.role, h.label.as_deref(), h.focusable, h.description.as_deref()), ("tab", Some("Inbox"), true, Some("12")));
        let node = a11y(&rt, "n").unwrap_or_default();
        assert_eq!(node["name"], "Inbox");
        assert_eq!(node["description"], "12");
        assert_eq!(node.to_string().matches("Inbox").count(), 1, "the label is the name once: {node}");
        for part in ["icon", "label", "count"] {
            assert!(a11y(&rt, &format!("n-{part}")).is_none(), "{part} is out of the tree");
        }
    }

    #[test]
    fn navigation_nav_item_selected_row_is_read_as_selected() {
        let rt = mount(both()[0], chosen);
        assert!(info(&rt, "n").item_selected);
        let rt = mount(both()[0], plain);
        assert!(!info(&rt, "n").item_selected);
    }

    #[test]
    fn navigation_nav_item_icon_count_and_label_sit_in_one_line() {
        for t in both() {
            let rt = mount(t, full);
            let (r, i, l, c) = (info(&rt, "n"), info(&rt, "n-icon"), info(&rt, "n-label"), info(&rt, "n-count"));
            assert_eq!((i.rect[2], i.rect[3]), (16.0, 16.0));
            assert_eq!(i.rect[0] - r.rect[0], 8.0);
            assert_eq!(l.rect[0], i.rect[0] + 16.0 + 8.0, "the label follows the icon by a gap");
            assert_eq!(c.rect[0] + c.rect[2] + 8.0, r.rect[0] + r.rect[2], "the count ends on the row's inset");
            assert!(l.rect[0] + l.rect[2] <= c.rect[0]);
            assert_eq!((c.text_color, l.text_color), (Some(t.p.muted), Some(t.p.muted)));
        }
        // Selected: the icon takes the label's ink.
        let rt = mount(both()[1], |t| NavItem::new("n", "Inbox").icon(&rune_theme_opencode::icons::LAYOUT_LEFT).selected(true).build(t).w(240.0));
        assert_eq!(info(&rt, "n-label").text_color, Some(both()[1].p.text));
    }

    #[test]
    fn navigation_nav_item_a_long_label_gives_way_to_its_count() {
        let rt = mount(both()[0], |t| NavItem::new("n", "A very long place with a name that cannot fit in the row").count(1234).build(t).w(160.0));
        let (r, l, c) = (info(&rt, "n"), info(&rt, "n-label"), info(&rt, "n-count"));
        assert!(l.rect[0] + l.rect[2] <= c.rect[0], "the label stops before the count");
        assert_eq!(c.rect[0] + c.rect[2] + 8.0, r.rect[0] + r.rect[2]);
        assert!(l.text_cut);
    }

    #[test]
    fn navigation_nav_item_pointer_down_selects_without_waiting_for_release() {
        let mut rt = mount(both()[0], full);
        let r = info(&rt, "n").rect;
        rt.pointer_down(r[0] + 4.0, r[1] + 4.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["select"]);
        rt.pointer_up(r[0] + 4.0, r[1] + 4.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["select"], "the release runs nothing more");
    }

    #[test]
    fn navigation_nav_item_enter_and_space_on_the_focused_row_select() {
        let mut rt = mount(both()[0], full);
        rt.key(KeyEvent { key: rune::Key::Tab, mods: rune::Mods::default() });
        rt.frame(0.0);
        assert!(info(&rt, "n").focused);
        for key in [rune::Key::Enter, rune::Key::Text(" ".into())] {
            rt.key(KeyEvent { key, mods: rune::Mods::default() });
            rt.frame(0.0);
        }
        assert_eq!(rt.state.log, ["select", "select"]);
    }
}
