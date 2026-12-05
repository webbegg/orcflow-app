//! Page, PageHeader and Section: a scrolling page on the text rail.
//!
//! ```ignore
//! Page::new("library")
//!     .header(PageHeader::new("library", "Library").lead("Every capture").actions(button))
//!     .section(Section::new("recent", "Recent").accessory(link).child(list).build(t))
//!     .build::<App>(t)
//! ```
//!
//! - [`Page`] is a column in a scroller keyed `<key>-scroll`: `t.metrics().gutter` on each
//!   side, `SPACE.xl` above, `SPACE.xxxl` below, its blocks `t.metrics().section_gap` apart. The
//!   column itself is keyed `<key>`. It fills the width it is given; `.max_width(w)` keeps it
//!   at most `w` wide and centred (the settings screen's 640 column).
//! - [`PageHeader`] is the title ([`TextRole::Headline`], a level 1 heading) over a wrapping lead
//!   ([`TextRole::Description`]), optional crumbs above them and actions at the trailing end,
//!   centred on the title block. The header does not measure itself: **the caller says when the
//!   page is narrow** (`.narrow(true)`, from [`is_narrow`] on the width it knows) and the
//!   actions then drop under the lead instead of squeezing the title. Keyed `<key>-header`;
//!   parts `<key>-title`, `-lead`, `-crumbs` and `-actions`.
//! - [`Section`] is a label ([`TextRole::Label`], a level 2 heading) with an optional accessory at
//!   its trailing end, over its body, `t.metrics().label_gap` apart. Keyed `<key>`; parts
//!   `<key>-label`, `-header` (the label's line, only with an accessory) and `-accessory`.

use rune::{El, col, row};

use crate::foundations::{SPACE, TextRole, Theme};
use crate::scroller::{Bar, scroller};

/// A page's room above its header, and below its last section.
const TOP: f32 = SPACE.xl;
const BOTTOM: f32 = SPACE.xxxl;
/// The title to its lead.
const TITLE_GAP: f32 = SPACE.xxs;
/// Crumbs to the title block under them.
const CRUMBS_GAP: f32 = SPACE.sm;
/// The title block to its actions, beside it and under it.
const ACTIONS_GAP: f32 = SPACE.lg;
const ACTIONS_GAP_NARROW: f32 = SPACE.md;
/// A label to its accessory.
const ACCESSORY_GAP: f32 = SPACE.sm;

/// The width a page is narrow below: a header whose actions would crowd the title.
pub const NARROW_BELOW: f32 = 480.0;

/// Whether a page `width` points wide is narrow: what to pass [`PageHeader::narrow`].
pub fn is_narrow(width: f32) -> bool {
    width < NARROW_BELOW
}

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// `e` in a row keyed `<key>-<name>`, centred across: the caller's own key stays on `e`.
fn slot(key: &str, name: &str, e: El) -> El {
    row().key(part(key, name)).center_y().child(e)
}

/// `PageHeader::new("library", "Library").lead("Every capture").crumbs(trail).actions(add)
/// .narrow(false).build(t)`.
pub struct PageHeader {
    key: String,
    title: String,
    lead: Option<String>,
    crumbs: Option<El>,
    actions: Option<El>,
    narrow: bool,
}

impl PageHeader {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), lead: None, crumbs: None, actions: None, narrow: false }
    }

    /// A muted line (or several, it wraps) under the title: what the page is for.
    pub fn lead(mut self, s: impl Into<String>) -> Self {
        self.lead = Some(s.into());
        self
    }

    /// A trail (a breadcrumb) above the title.
    pub fn crumbs(mut self, e: El) -> Self {
        self.crumbs = Some(e);
        self
    }

    /// Controls at the trailing end, centred on the title block. When the page is
    /// [`narrow`](Self::narrow) they sit under the lead, at the leading edge.
    pub fn actions(mut self, e: El) -> Self {
        self.actions = Some(e);
        self
    }

    /// The page is narrow (see [`is_narrow`]): the actions drop under the lead.
    pub fn narrow(mut self, on: bool) -> Self {
        self.narrow = on;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let mut titles = col().gap(TITLE_GAP).child(t.typeset(TextRole::Headline, self.title).key(part(&key, "title")).role("heading").level(1));
        if let Some(lead) = self.lead {
            titles = titles.child(t.typeset(TextRole::Description, lead).key(part(&key, "lead")).wrap());
        }
        let block = match self.crumbs {
            Some(crumbs) => col().gap(CRUMBS_GAP).child(slot(&key, "crumbs", crumbs)).child(titles),
            None => titles,
        };
        let Some(actions) = self.actions else { return block.key(part(&key, "header")) };
        let actions = slot(&key, "actions", actions);
        if self.narrow {
            return col().key(part(&key, "header")).w_full().gap(ACTIONS_GAP_NARROW).child(block).child(actions);
        }
        // The title block gives way before the actions do: it shrinks and wraps.
        let block = block.grow(1.0).min_w(0.0);
        row().key(part(&key, "header")).w_full().gap(ACTIONS_GAP).center_y().child(block).child(actions)
    }
}

/// `Section::new("recent", "Recent").accessory(link).child(list).build(t)`.
pub struct Section {
    key: String,
    label: String,
    accessory: Option<El>,
    body: Vec<El>,
}

impl Section {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self { key: key.into(), label: label.into(), accessory: None, body: Vec::new() }
    }

    /// A control at the trailing end of the label's line (an "Add" button, a link).
    pub fn accessory(mut self, e: El) -> Self {
        self.accessory = Some(e);
        self
    }

    /// A block of the body.
    pub fn child(mut self, e: El) -> Self {
        self.body.push(e);
        self
    }

    /// Several blocks of the body, in order. Blocks are `label_gap` apart, as the label is from
    /// the first.
    pub fn children(mut self, items: impl IntoIterator<Item = El>) -> Self {
        self.body.extend(items);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let label = t.typeset(TextRole::Label, self.label).key(part(&key, "label")).role("heading").level(2);
        let head = match self.accessory {
            Some(accessory) => row().key(part(&key, "header")).w_full().gap(ACCESSORY_GAP).center_y().child(label.grow(1.0)).child(slot(
                &key,
                "accessory",
                accessory,
            )),
            None => label,
        };
        col().key(key).w_full().gap(t.metrics().label_gap).child(head).children(self.body)
    }
}

/// `Page::new("library").header(header).section(a).section(b).max_width(640.0).build::<App>(t)`.
pub struct Page {
    key: String,
    header: Option<PageHeader>,
    blocks: Vec<El>,
    max_width: Option<f32>,
    bar: Bar,
}

impl Page {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), header: None, blocks: Vec::new(), max_width: None, bar: Bar::ScrollView }
    }

    /// The header at the top of the column.
    pub fn header(mut self, header: PageHeader) -> Self {
        self.header = Some(header);
        self
    }

    /// The next section, under the ones before it.
    pub fn section(mut self, e: El) -> Self {
        self.blocks.push(e);
        self
    }

    /// Several sections, in order.
    pub fn sections(mut self, items: impl IntoIterator<Item = El>) -> Self {
        self.blocks.extend(items);
        self
    }

    /// Any other block of the column; the same as [`section`](Self::section).
    pub fn child(self, e: El) -> Self {
        self.section(e)
    }

    /// At most `w` points wide, centred in the room the page has (the column's padding is inside
    /// `w`). Without it the column fills the width.
    pub fn max_width(mut self, w: f32) -> Self {
        self.max_width = Some(w);
        self
    }

    /// The scroll's bar; [`Bar::ScrollView`]'s overlay thumb unless set.
    pub fn bar(mut self, bar: Bar) -> Self {
        self.bar = bar;
        self
    }

    /// The page, filling the room it is given and scrolling when its column is taller. `S` is
    /// the app state the scroller's measuring runs against.
    pub fn build<S: 'static>(self, t: Theme) -> El {
        let m = t.metrics();
        let column = col().key(self.key.clone()).w_full().px(m.gutter).pt(TOP).pb(BOTTOM).gap(m.section_gap);
        let column = match self.header {
            Some(header) => column.child(header.build(t)),
            None => column,
        };
        let column = column.children(self.blocks);
        let content = match self.max_width {
            Some(w) => row().key(part(&self.key, "rail")).w_full().justify_center().child(column.max_w(w)),
            None => column,
        };
        scroller(part(&self.key, "scroll")).bar(self.bar).build::<S>(t.p, col().w_full().grow(1.0).min_h(0.0), content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info, inside, mount};
    use rune::el;

    const ACTION: (f32, f32) = (96.0, 28.0);

    fn action() -> El {
        el().key("act").size(ACTION.0, ACTION.1)
    }

    fn plain(t: Theme<'static>) -> El {
        PageHeader::new("h", "Library").lead("Every capture, in one place.").build(t).key("header")
    }

    fn titled_only(t: Theme<'static>) -> El {
        PageHeader::new("h", "Library").build(t)
    }

    fn with_actions(t: Theme<'static>) -> El {
        PageHeader::new("h", "Library").lead("Every capture, in one place.").actions(action()).build(t)
    }

    fn with_actions_narrow(t: Theme<'static>) -> El {
        PageHeader::new("h", "Library").lead("Every capture, in one place.").actions(action()).narrow(true).build(t)
    }

    fn with_crumbs(t: Theme<'static>) -> El {
        PageHeader::new("h", "Library").crumbs(el().key("trail").size(120.0, 16.0)).lead("Lead").build(t)
    }

    #[test]
    fn layout_page_header_title_is_the_level_one_heading_in_the_headline_role() {
        for t in both() {
            let rt = mount(t, plain);
            let (title, lead) = (info(&rt, "h-title"), info(&rt, "h-lead"));
            assert_eq!((title.role, title.level), ("heading", Some(1)));
            assert_eq!(title.text.as_deref(), Some("Library"));
            assert_eq!(title.text_color, Some(t.ink(TextRole::Headline)));
            assert_eq!(title.text_style.map(|s| s.size), Some(t.font(TextRole::Headline).size));
            assert!(lead.wrap, "the lead wraps");
            assert_eq!(lead.text_color, Some(t.ink(TextRole::Description)));
            assert_eq!(lead.rect[1], title.rect[1] + title.rect[3] + TITLE_GAP, "the lead sits under the title");
        }
    }

    #[test]
    fn layout_page_header_without_a_lead_or_actions_is_just_the_title() {
        let rt = mount(both()[0], titled_only);
        assert!(!rt.elements().iter().any(|e| matches!(e.key.as_deref(), Some("h-lead" | "h-actions"))));
        assert_eq!(info(&rt, "h-header").rect[3], info(&rt, "h-title").rect[3]);
    }

    #[test]
    fn layout_page_header_actions_are_at_the_trailing_end_centred_on_the_title_block() {
        for t in both() {
            let rt = mount(t, with_actions);
            let (header, actions, act) = (info(&rt, "h-header"), info(&rt, "h-actions"), info(&rt, "act"));
            let (title, lead) = (info(&rt, "h-title"), info(&rt, "h-lead"));
            assert_eq!(act.rect[0] + act.rect[2], header.rect[0] + header.rect[2], "ends where the header ends");
            assert!(act.rect[0] > title.rect[0] + title.rect[2].min(1.0), "beside the title, not under it");
            let block_mid = (title.rect[1] + lead.rect[1] + lead.rect[3]) / 2.0;
            let act_mid = actions.rect[1] + actions.rect[3] / 2.0;
            assert!((block_mid - act_mid).abs() < 0.5, "centred on the block: {block_mid} vs {act_mid}");
        }
    }

    #[test]
    fn layout_page_header_narrow_drops_the_actions_under_the_lead() {
        for t in both() {
            let rt = mount(t, with_actions_narrow);
            let (title, lead, actions, act) = (info(&rt, "h-title"), info(&rt, "h-lead"), info(&rt, "h-actions"), info(&rt, "act"));
            assert_eq!(actions.rect[1], lead.rect[1] + lead.rect[3] + ACTIONS_GAP_NARROW);
            assert_eq!(act.rect[0], title.rect[0], "at the leading edge");
            assert_eq!(info(&rt, "h-header").rect[2], 480.0, "the title block keeps the whole width");
        }
    }

    #[test]
    fn layout_page_header_crumbs_sit_above_the_title() {
        let rt = mount(both()[1], with_crumbs);
        let (crumbs, title) = (info(&rt, "h-crumbs"), info(&rt, "h-title"));
        assert_eq!(title.rect[1], crumbs.rect[1] + crumbs.rect[3] + CRUMBS_GAP);
        assert_eq!(crumbs.rect[0], title.rect[0]);
    }

    #[test]
    fn layout_page_header_is_narrow_below_a_width() {
        assert!(is_narrow(NARROW_BELOW - 1.0) && !is_narrow(NARROW_BELOW));
    }

    fn section(t: Theme<'static>) -> El {
        Section::new("s", "Capture").child(el().key("a").size(200.0, 40.0)).build(t)
    }

    fn section_accessory(t: Theme<'static>) -> El {
        Section::new("s", "Capture")
            .accessory(el().key("acc").size(64.0, 24.0))
            .child(el().key("a").size(200.0, 40.0))
            .child(el().key("b").size(200.0, 40.0))
            .build(t)
    }

    #[test]
    fn layout_section_label_is_a_level_two_heading_over_the_body_a_label_gap_apart() {
        for t in both() {
            let rt = mount(t, section);
            let (label, a) = (info(&rt, "s-label"), info(&rt, "a"));
            assert_eq!((label.role, label.level, label.text.as_deref()), ("heading", Some(2), Some("Capture")));
            assert_eq!(label.text_color, Some(t.ink(TextRole::Label)));
            assert_eq!(a.rect[1], label.rect[1] + label.rect[3] + t.metrics().label_gap);
            assert!(a11y(&rt, "s-label").is_some(), "the label is in the accessibility tree");
        }
    }

    #[test]
    fn layout_section_accessory_ends_the_labels_line() {
        for t in both() {
            let rt = mount(t, section_accessory);
            let (s, label, acc, head) = (info(&rt, "s"), info(&rt, "s-label"), info(&rt, "acc"), info(&rt, "s-header"));
            assert_eq!(acc.rect[0] + acc.rect[2], s.rect[0] + s.rect[2], "at the section's trailing end");
            assert!(acc.rect[0] > label.rect[0]);
            let (am, hm) = (acc.rect[1] + acc.rect[3] / 2.0, head.rect[1] + head.rect[3] / 2.0);
            assert!((am - hm).abs() < 0.5, "centred on the line");
            let (a, b) = (info(&rt, "a"), info(&rt, "b"));
            assert_eq!(a.rect[1], head.rect[1] + head.rect[3] + t.metrics().label_gap);
            assert_eq!(b.rect[1], a.rect[1] + a.rect[3] + t.metrics().label_gap, "blocks are a label gap apart");
        }
    }

    fn page(t: Theme<'static>) -> El {
        Page::new("p")
            .header(PageHeader::new("p", "Library").lead("Lead"))
            .section(Section::new("one", "One").child(el().key("a").size(100.0, 40.0)).build(t))
            .sections([Section::new("two", "Two").child(el().key("b").size(100.0, 40.0)).build(t)])
            .build::<crate::elements::testing::Mounted>(t)
    }

    fn page_narrow_column(t: Theme<'static>) -> El {
        Page::new("p")
            .header(PageHeader::new("p", "Library"))
            .section(el().key("a").size(100.0, 40.0))
            .max_width(320.0)
            .build::<crate::elements::testing::Mounted>(t)
    }

    fn page_tall(t: Theme<'static>) -> El {
        Page::new("p").section(el().key("a").size(100.0, 1200.0)).build::<crate::elements::testing::Mounted>(t)
    }

    #[test]
    fn layout_page_is_a_scroll_over_a_column_on_the_text_rail() {
        for t in both() {
            let rt = mount(t, page);
            let (scroll, column) = (info(&rt, "p-scroll"), info(&rt, "p"));
            let m = t.metrics();
            assert_eq!(scroll.scroll_axes, [false, true]);
            assert_eq!(column.rect[0], scroll.rect[0], "the column fills the width");
            let header = info(&rt, "p-header");
            assert_eq!(header.rect[0], column.rect[0] + m.gutter, "padded by the gutter");
            assert_eq!(header.rect[1], column.rect[1] + SPACE.xl, "the top pad is SPACE.xl");
            let (one, two) = (info(&rt, "one"), info(&rt, "two"));
            assert_eq!(one.rect[1], header.rect[1] + header.rect[3] + m.section_gap);
            assert_eq!(two.rect[1], one.rect[1] + one.rect[3] + m.section_gap);
            assert_eq!(column.rect[1] + column.rect[3], two.rect[1] + two.rect[3] + SPACE.xxxl, "the bottom pad is SPACE.xxxl");
        }
    }

    #[test]
    fn layout_page_scrolls_when_the_column_is_taller_than_the_window() {
        let rt = mount(both()[0], page_tall);
        let (scroll, column) = (info(&rt, "p-scroll"), info(&rt, "p"));
        assert!(column.rect[3] > scroll.rect[3] && scroll.rect[3] <= 360.0, "the column runs past a window-high scroll");
    }

    #[test]
    fn layout_page_max_width_centres_a_column_of_at_most_that_width() {
        for t in both() {
            let rt = mount(t, page_narrow_column);
            let column = info(&rt, "p");
            assert_eq!(column.rect[2], 320.0);
            assert_eq!(column.rect[0], (480.0 - 320.0) / 2.0, "centred in the window");
            assert_eq!(inside(&rt, "p", "p-header").rect[0], column.rect[0] + t.metrics().gutter);
        }
    }

    #[test]
    fn layout_page_max_width_leaves_a_narrower_window_filled() {
        fn small(t: Theme<'static>) -> El {
            Page::new("p").section(el().key("a").size(10.0, 10.0)).max_width(2000.0).build::<crate::elements::testing::Mounted>(t)
        }
        assert_eq!(info(&mount(both()[0], small), "p").rect[2], 480.0);
    }
}
