//! Breadcrumb: the trail of places above a page, the last one where you are.
//!
//! `Breadcrumb::new("trail").crumb("Home", |s: &mut App, _| s.go(Home)).crumb("Projects", ..)
//! .current("Sleipnir").max(4).on_more(|s: &mut App, _| s.menu = true).build(t)` is a row of
//! crumbs, each a quiet **link** (muted ink, the text ink under the pointer, the library's focus
//! ring), with a chevron between them and the page you are on last, in the text ink, plain and
//! marked `aria-current="page"`.
//!
//! - **Landmark**: the row is a `navigation` landmark named "Breadcrumb" (`.label(..)` renames
//!   it). The chevrons are decoration: they draw, point along the line (mirrored under RTL) and
//!   stay out of the accessibility tree.
//! - **Labels** truncate: a crumb is at most [`CRUMB_MAX_W`] wide and shrinks with its row, and
//!   so does the current page. The trail shrinks inside a parent of a set width (a header's
//!   crumbs slot); in one that fits its content it never needs to.
//! - **Folding**: `.max(n)` keeps at most `n` crumbs before the current page. With more, the
//!   first stays, the last `n - 1` stay, and the ones between fold into one "…" crumb (`n` is
//!   at least 1; the "…" is not counted). With [`on_more`](Breadcrumb::on_more) the "…" is a
//!   button (named "More", announcing a menu) for the app to open a menu of the folded crumbs;
//!   without it, it is plain text.
//!
//! Parts are keyed `<key>-crumb-<i>` (`i` counts the crumbs as they were added, so a crumb keeps
//! its key whether the trail is folded or not), `-more`, `-current` and `-sep-<i>` (the chevron
//! after the `i`th item shown).

use rune::{Current, Cursor, El, HasPopup, Tx, icon, row};
use rune_kit::Acts;

use crate::focus::FocusExt;
use crate::foundations::{RADIUS, SPACE, TextRole, Theme, motion};
use crate::icons;

/// The widest a crumb's label goes before it truncates.
pub const CRUMB_MAX_W: f32 = 200.0;
/// Between a crumb, its chevron and the next crumb.
const GAP: f32 = SPACE.xs;
/// The chevron between crumbs.
const SEPARATOR_ICON: f32 = 12.0;
/// What stands for the folded crumbs.
const MORE_LABEL: &str = "…";

/// One crumb before the current page.
struct Crumb {
    label: String,
    press: Acts,
}

/// A trail of crumbs: `Breadcrumb::new("trail").crumb(..).current("Page").build(t)`.
pub struct Breadcrumb {
    key: String,
    crumbs: Vec<Crumb>,
    current: Option<String>,
    max: usize,
    more: Option<Acts>,
    label: Option<String>,
}

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

impl Breadcrumb {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), crumbs: Vec::new(), current: None, max: usize::MAX, more: None, label: None }
    }

    /// The next crumb, before the current page: a link that runs `on_press` over the app's
    /// state `S`.
    pub fn crumb<S: 'static>(mut self, label: impl Into<String>, on_press: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut press = Acts::new();
        press.press_tx(on_press);
        self.crumbs.push(Crumb { label: label.into(), press });
        self
    }

    /// The page you are on: plain text after the crumbs, in the text ink.
    pub fn current(mut self, label: impl Into<String>) -> Self {
        self.current = Some(label.into());
        self
    }

    /// The most crumbs shown before the current page (at least 1). With more, the middle folds
    /// into "…": the first crumb and the last `n - 1` stay.
    pub fn max(mut self, n: usize) -> Self {
        self.max = n.max(1);
        self
    }

    /// The "…" pressed: open a menu of the folded crumbs. Without it the "…" is plain text.
    pub fn on_more<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = Acts::new();
        acts.press_tx(f);
        self.more = Some(acts);
        self
    }

    /// The landmark's accessible name; "Breadcrumb" by default. A blank one keeps the default.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.label = (!label.trim().is_empty()).then_some(label);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let Breadcrumb { key, crumbs, current, max, mut more, label } = self;
        let total = crumbs.len();
        // Which crumbs stay, by index: the first and the last `max - 1`, with the fold between.
        let folds = total > max;
        let tail_from = if folds { total - (max - 1) } else { 0 };
        let mut items: Vec<El> = Vec::new();
        let mut folded = false;
        for (i, crumb) in crumbs.into_iter().enumerate() {
            if folds && i > 0 && i < tail_from {
                if !folded {
                    folded = true;
                    items.push(fold(t, &key, more.take()));
                }
                continue;
            }
            items.push(link(t, part(&key, &format!("crumb-{i}")), crumb));
        }
        if let Some(label) = current {
            items.push(page(t, part(&key, "current"), label));
        }

        let mut trail = row()
            .key(key.clone())
            .role("navigation")
            .label(label.unwrap_or_else(|| sleipnir_i18n::t!("navigation.breadcrumb").to_owned()))
            .gap(GAP)
            .center_y()
            .min_w(0.0)
            .shrink();
        for (i, item) in items.into_iter().enumerate() {
            if i > 0 {
                trail = trail.child(separator(t, part(&key, &format!("sep-{}", i - 1))));
            }
            trail = trail.child(item);
        }
        trail
    }
}

/// A crumb: a link in the muted ink that turns to the text ink under the pointer (at once).
fn link(t: Theme, key: String, crumb: Crumb) -> El {
    let label = t.typeset(TextRole::Row, crumb.label.clone()).key("label").color(t.muted()).group_color(t.text()).truncate().a11y_hidden();
    let e = row()
        .key(key)
        .role("link")
        .label(crumb.label)
        .focusable(true)
        .focus_default(t.p)
        .radius(RADIUS.xs)
        .cursor(Cursor::Pointer)
        .hover_group()
        .hover_motion(motion::INSTANT, motion::INSTANT)
        .min_w(0.0)
        .max_w(CRUMB_MAX_W)
        .shrink()
        .child(label);
    crumb.press.apply(e, true)
}

/// What stands for the folded crumbs: a button that asks for their menu, or plain text.
fn fold(t: Theme, key: &str, press: Option<Acts>) -> El {
    let dots = t.typeset(TextRole::Row, MORE_LABEL).key("label").color(t.muted()).a11y_hidden();
    let e = row().key(part(key, "more")).label(sleipnir_i18n::t!("navigation.more")).center_y();
    match press {
        Some(press) => press.apply(
            e.role("button")
                .has_popup(HasPopup::Menu)
                .focusable(true)
                .focus_default(t.p)
                .radius(RADIUS.xs)
                .cursor(Cursor::Pointer)
                .hover_group()
                .hover_motion(motion::INSTANT, motion::INSTANT)
                .child(dots.group_color(t.text())),
            true,
        ),
        None => e.child(dots),
    }
}

/// The page you are on: plain text in the text ink, `aria-current="page"`.
fn page(t: Theme, key: String, label: String) -> El {
    t.typeset(TextRole::Row, label).key(key).color(t.text()).current(Current::Page).truncate().shrink().min_w(0.0)
}

/// A chevron after a crumb: decoration, pointing along the line.
fn separator(t: Theme, key: String) -> El {
    icon(&icons::CHEVRON_RIGHT, SEPARATOR_ICON).key(key).color(t.faint()).mirror_in_rtl().a11y_hidden()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount};

    fn short(t: Theme<'static>) -> El {
        Breadcrumb::new("trail")
            .crumb("Home", |s: &mut Mounted, _: &mut Tx| s.log.push("home"))
            .crumb("Projects", |s: &mut Mounted, _: &mut Tx| s.log.push("projects"))
            .current("Sleipnir")
            .build(t)
    }

    /// The room the long-label trail has.
    const TRAIL_W: f32 = 320.0;

    fn long(t: Theme<'static>) -> El {
        Breadcrumb::new("trail")
            .crumb("Home", |s: &mut Mounted, _: &mut Tx| s.log.push("home"))
            .crumb("Projects", |s: &mut Mounted, _: &mut Tx| s.log.push("projects"))
            .crumb("Apps", |s: &mut Mounted, _: &mut Tx| s.log.push("apps"))
            .crumb("Desktop", |s: &mut Mounted, _: &mut Tx| s.log.push("desktop"))
            .crumb("Settings", |s: &mut Mounted, _: &mut Tx| s.log.push("settings"))
            .current("Plugins")
            .max(3)
            .on_more(|s: &mut Mounted, _: &mut Tx| s.log.push("more"))
            .build(t)
    }

    fn long_plain(t: Theme<'static>) -> El {
        Breadcrumb::new("trail")
            .crumb("Home", |_: &mut Mounted, _: &mut Tx| {})
            .crumb("Projects", |_: &mut Mounted, _: &mut Tx| {})
            .crumb("Apps", |_: &mut Mounted, _: &mut Tx| {})
            .current("Plugins")
            .max(1)
            .build(t)
    }

    fn wordy(t: Theme<'static>) -> El {
        let name = "A project with a very long name that would not fit anywhere near a trail";
        // In a parent of a set width, as a header gives it.
        row().w(TRAIL_W).child(Breadcrumb::new("trail").crumb(name, |_: &mut Mounted, _: &mut Tx| {}).current(name).build(t))
    }

    fn present(rt: &rune::Runtime<Mounted>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
    }

    #[test]
    fn navigation_breadcrumb_is_a_landmark_of_links_ending_on_the_current_page() {
        for t in both() {
            let rt = mount(t, short);
            let trail = info(&rt, "trail");
            assert_eq!((trail.role, trail.label.as_deref()), ("navigation", Some("Breadcrumb")));
            for (key, name) in [("trail-crumb-0", "Home"), ("trail-crumb-1", "Projects")] {
                let c = info(&rt, key);
                assert_eq!((c.role, c.label.as_deref(), c.focusable), ("link", Some(name), true), "{key}");
                let node = a11y(&rt, key).unwrap_or_default();
                assert_eq!(node.to_string().matches(name).count(), 1, "named once: {node}");
            }
            let (home, projects, current) = (info(&rt, "trail-crumb-0"), info(&rt, "trail-crumb-1"), info(&rt, "trail-current"));
            assert!(home.rect[0] < projects.rect[0] && projects.rect[0] < current.rect[0], "the current page is last");
            assert!(!current.focusable, "the page you are on is not a link");
            let node = a11y(&rt, "trail-current").unwrap_or_default();
            assert_eq!(node["current"], "page", "{node}");
            assert!(a11y(&rt, "trail-crumb-0").is_some_and(|n| n.get("current").is_none()));
        }
    }

    #[test]
    fn navigation_breadcrumb_renames_its_landmark() {
        let rt = mount(both()[0], |t| Breadcrumb::new("trail").label("Where").current("Home").build(t));
        assert_eq!(info(&rt, "trail").label.as_deref(), Some("Where"));
        let rt = mount(both()[0], |t| Breadcrumb::new("trail").label("  ").current("Home").build(t));
        assert_eq!(info(&rt, "trail").label.as_deref(), Some("Breadcrumb"), "a blank label keeps the default");
    }

    #[test]
    fn navigation_breadcrumb_pressing_a_crumb_runs_its_handler() {
        let mut rt = mount(both()[0], short);
        click(&mut rt, "trail-crumb-1");
        click(&mut rt, "trail-crumb-0");
        assert_eq!(rt.state.log, ["projects", "home"]);
    }

    #[test]
    fn navigation_breadcrumb_separators_are_between_items_and_hidden_from_assistive_technology() {
        let rt = mount(both()[0], short);
        for (i, between) in [("trail-sep-0", ("trail-crumb-0", "trail-crumb-1")), ("trail-sep-1", ("trail-crumb-1", "trail-current"))] {
            let sep = info(&rt, i);
            let (before, after) = (info(&rt, between.0), info(&rt, between.1));
            assert!(before.rect[0] + before.rect[2] <= sep.rect[0] && sep.rect[0] + sep.rect[2] <= after.rect[0], "{i} stands between");
            assert!(a11y(&rt, i).is_none(), "{i} is out of the tree");
        }
        assert!(!present(&rt, "trail-sep-2"), "none after the last item");
        let lone = mount(both()[0], |t| Breadcrumb::new("trail").current("Home").build(t));
        assert!(!present(&lone, "trail-sep-0"), "a trail of one has none");
    }

    #[test]
    fn navigation_breadcrumb_inks_follow_the_theme() {
        for t in both() {
            let rt = mount(t, short);
            assert_eq!(inside(&rt, "trail-crumb-0", "label").text_color, Some(t.muted()));
            assert_eq!(info(&rt, "trail-current").text_color, Some(t.text()));
            assert_eq!(info(&rt, "trail-sep-0").text_color, Some(t.faint()));
        }
    }

    #[test]
    fn navigation_breadcrumb_crumb_turns_to_the_text_ink_at_once_under_the_pointer() {
        for t in both() {
            let mut rt = mount(t, short);
            let r = info(&rt, "trail-crumb-0").rect;
            rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
            rt.frame(0.0);
            let ink = inside(&rt, "trail-crumb-0", "label").text_color.unwrap_or_default();
            assert!((ink.r - t.text().r).abs() + (ink.g - t.text().g).abs() + (ink.b - t.text().b).abs() < 1e-3, "{ink:?}");
            assert_eq!(inside(&rt, "trail-crumb-1", "label").text_color, Some(t.muted()), "only the one under the pointer");
        }
    }

    #[test]
    fn navigation_breadcrumb_folds_the_middle_into_one_more_crumb() {
        let mut rt = mount(both()[0], long);
        // max 3 of 5 crumbs: the first and the last two stay, "…" stands for the two between.
        for kept in ["trail-crumb-0", "trail-more", "trail-crumb-3", "trail-crumb-4", "trail-current"] {
            assert!(present(&rt, kept), "{kept}");
        }
        for folded in ["trail-crumb-1", "trail-crumb-2"] {
            assert!(!present(&rt, folded), "{folded} is folded");
        }
        let (first, more, next) = (info(&rt, "trail-crumb-0"), info(&rt, "trail-more"), info(&rt, "trail-crumb-3"));
        assert!(first.rect[0] < more.rect[0] && more.rect[0] < next.rect[0], "the fold stands where the crumbs were");
        assert_eq!((more.role, more.label.as_deref(), more.focusable), ("button", Some("More"), true));
        assert_eq!(
            rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("trail-sep-"))).count(),
            4,
            "five items, four chevrons"
        );
        click(&mut rt, "trail-more");
        click(&mut rt, "trail-crumb-4");
        assert_eq!(rt.state.log, ["more", "settings"], "the crumbs keep their handlers");
    }

    #[test]
    fn navigation_breadcrumb_more_is_plain_without_a_handler() {
        let rt = mount(both()[0], long_plain);
        // max 1 of 3: the first crumb stays and the other two fold.
        assert!(present(&rt, "trail-crumb-0") && !present(&rt, "trail-crumb-1") && !present(&rt, "trail-crumb-2"));
        let more = info(&rt, "trail-more");
        assert!(!more.focusable && more.role != "button", "{}: not a control", more.role);
        let node = a11y(&rt, "trail-more").unwrap_or_default();
        assert_eq!(node["name"], "More", "{node}");
    }

    #[test]
    fn navigation_breadcrumb_leaves_a_trail_alone_that_fits_within_max() {
        fn view(t: Theme<'static>) -> El {
            Breadcrumb::new("trail")
                .crumb("A", |_: &mut Mounted, _: &mut Tx| {})
                .crumb("B", |_: &mut Mounted, _: &mut Tx| {})
                .current("C")
                .max(2)
                .on_more(|_: &mut Mounted, _: &mut Tx| {})
                .build(t)
        }
        let rt = mount(both()[0], view);
        assert!(present(&rt, "trail-crumb-0") && present(&rt, "trail-crumb-1") && !present(&rt, "trail-more"));
        // Zero is a typo for one: the first crumb always stays.
        let rt = mount(both()[0], |t| {
            Breadcrumb::new("trail").crumb("A", |_: &mut Mounted, _: &mut Tx| {}).crumb("B", |_: &mut Mounted, _: &mut Tx| {}).max(0).build(t)
        });
        assert!(present(&rt, "trail-crumb-0") && present(&rt, "trail-more") && !present(&rt, "trail-crumb-1"));
    }

    #[test]
    fn navigation_breadcrumb_long_labels_truncate() {
        let rt = mount(both()[0], wordy);
        let (crumb, label) = (info(&rt, "trail-crumb-0"), inside(&rt, "trail-crumb-0", "label"));
        assert!(crumb.rect[2] <= CRUMB_MAX_W + 0.01, "the crumb stops at {CRUMB_MAX_W}: {}", crumb.rect[2]);
        assert!(label.truncate && label.text_cut, "its label is cut short");
        let current = info(&rt, "trail-current");
        assert!(current.truncate, "so is the current page");
        assert!(current.rect[0] + current.rect[2] <= TRAIL_W + 0.01, "inside its room: {:?}", current.rect);
    }
}
