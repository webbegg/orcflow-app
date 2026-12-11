//! DashboardPage: a dashboard's home page, a header, a stats row and panels, on the library's
//! [`Page`].
//!
//! ```ignore
//! DashboardPage::new("home", "Welcome back")
//!     .lead("Here is what happened while you were away.")
//!     .actions(Button::new("Refresh").build(t.k))
//!     .stats(StatStrip::new("home-stats").stat(Stat::new("Dictations", "1,284")).build(t))
//!     .panel(Panel::new("recent", "Recent").accessory(link).child(list))
//!     .panel(Panel::new("week", "This week").child(DailyBars::new("week-bars").days(&counts).build(t)))
//!     .narrow(is_narrow(width))
//!     .build::<App>(t)
//! ```
//!
//! - **Page**: [`Page`]'s scrolling column on the text rail (its gutters, its section gap), with a
//!   [`PageHeader`] first: the title, an optional lead and optional actions, which drop under the
//!   lead when the page is narrow. The title is the page's level 1 `heading` unless the shell's
//!   titlebar already says it: [`DashboardShell`](super::shell::DashboardShell) puts the
//!   current page's title there, so give the header another line (a greeting, "Overview").
//!   `.max_width(w)` holds the column to at most `w`, centred.
//! - **Stats**: an optional row under the header: the app's built
//!   [`StatStrip`](sleipnir_ui::data::stat_strip::StatStrip) (or
//!   [`StatTiles`](sleipnir_ui::data::stat_tiles::StatTiles), or any element) at the column's
//!   width. It keeps its own name and keys.
//! - **Panels**: [`Panel`]s in order, left to right and top to bottom, in **two equal columns**
//!   [`PANEL_GAP`] apart, or in one when the page is [`narrow`](DashboardPage::narrow). The page
//!   does not measure itself: **the caller says when it is narrow**, as it does for
//!   [`PageHeader::narrow`] (from [`is_narrow`](sleipnir_ui::layout::page::is_narrow) on the
//!   width it knows). Panels in a row are as tall as the tallest of them. An odd last panel keeps
//!   the column's width: the row's other half stays empty.
//! - **Panel**: a card on the page's own ground (the base background) with a hairline edge in
//!   the quiet border on `RADIUS.lg`, [`PANEL_PAD`] inside: a header line, the title
//!   ([`TextRole::Label`], one line, truncated) with the optional accessory (a link, a button, a
//!   menu) at its trailing end, then the body, [`BODY_GAP`] under it. The body is any element;
//!   it takes the card's inner width.
//! - **Accessibility**: a panel is a `group` named by its title, which is a level 2 `heading`
//!   inside it (the page's headings nest: title, then each panel). The accessory is a control of
//!   its own with its own name; the body keeps what it gives.
//! - **Generic**: `build::<S>(t)` takes the app's state type `S` for the page's scroller, as
//!   [`Page::build`] does.
//!
//! Keyed as [`Page`] keys it (`<key>` the column, `-scroll`, `-rail` with a max width) and
//! [`PageHeader`] (`<key>-header` with `-title`, `-lead` and `-actions`); ours: `<key>-stats`
//! (the slot around the stats), `<key>-panels` (the grid) with `<key>-row-<i>` for each line and
//! `<key>-fill-<i>` for the empty cell of an odd last line. A panel is keyed by the app (its key is
//! the card) with `<panel>-header`, `-title`, `-accessory` and `-body`.

use rune::{El, col, row};
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::layout::page::{Page, PageHeader};

/// How many panels sit in a row on a wide page.
pub const COLUMNS: usize = 2;
/// Between panels, across and down.
pub const PANEL_GAP: f32 = SPACE.lg;
/// A panel's inside room.
pub const PANEL_PAD: f32 = SPACE.lg;
/// A panel's header line to its body.
pub const BODY_GAP: f32 = SPACE.md;
/// A panel's title to its accessory.
const ACCESSORY_GAP: f32 = SPACE.sm;

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// How many panels a row holds: [`COLUMNS`], or one on a narrow page. Pure.
pub fn columns(narrow: bool) -> usize {
    if narrow { 1 } else { COLUMNS }
}

/// `Panel::new("recent", "Recent").accessory(link).child(body)`: a titled card for a dashboard.
pub struct Panel {
    key: String,
    title: String,
    accessory: Option<El>,
    body: Vec<El>,
}

impl Panel {
    /// The card keyed `key` (unique on its page), titled `title`.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), accessory: None, body: Vec::new() }
    }

    /// A control at the trailing end of the title's line (a "View all" link, a menu).
    pub fn accessory(mut self, e: El) -> Self {
        self.accessory = Some(e);
        self
    }

    /// A block of the body, under the ones before it.
    pub fn child(mut self, e: El) -> Self {
        self.body.push(e);
        self
    }

    /// Several blocks of the body, in order.
    pub fn children(mut self, items: impl IntoIterator<Item = El>) -> Self {
        self.body.extend(items);
        self
    }

    /// The card, as wide as its parent gives it.
    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let title_key = part(&key, "title");
        let title = t.typeset(TextRole::Label, self.title).key(title_key.clone()).role("heading").level(2).truncate().grow(1.0).min_w(0.0);
        let accessory = self.accessory.map(|a| row().key(part(&key, "accessory")).center_y().child(a));
        let header = row().key(part(&key, "header")).w_full().gap(ACCESSORY_GAP).center_y().child(title).children(accessory);
        let body = col().key(part(&key, "body")).w_full().min_w(0.0).children(self.body);
        col()
            .key(key)
            .role("group")
            .labelled_by(title_key)
            .min_w(0.0)
            .padding(PANEL_PAD)
            .gap(BODY_GAP)
            .radius(RADIUS.lg)
            .fill(t.k.c.bg_base)
            .border(t.hair, t.border_muted())
            .child(header)
            .child(body)
    }
}

/// `DashboardPage::new("home", "Overview").lead(..).stats(strip).panel(..).narrow(false)
/// .build::<App>(t)`.
pub struct DashboardPage {
    key: String,
    title: String,
    lead: Option<String>,
    actions: Option<El>,
    stats: Option<El>,
    panels: Vec<Panel>,
    narrow: bool,
    max_width: Option<f32>,
}

impl DashboardPage {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), lead: None, actions: None, stats: None, panels: Vec::new(), narrow: false, max_width: None }
    }

    /// A muted line under the title.
    pub fn lead(mut self, lead: impl Into<String>) -> Self {
        self.lead = Some(lead.into());
        self
    }

    /// Controls at the header's trailing end (under the lead when the page is narrow).
    pub fn actions(mut self, actions: El) -> Self {
        self.actions = Some(actions);
        self
    }

    /// The stats row under the header: a built `StatStrip` or `StatTiles`.
    pub fn stats(mut self, stats: El) -> Self {
        self.stats = Some(stats);
        self
    }

    /// The next panel.
    pub fn panel(mut self, panel: Panel) -> Self {
        self.panels.push(panel);
        self
    }

    /// Several panels, in order.
    pub fn panels(mut self, panels: impl IntoIterator<Item = Panel>) -> Self {
        self.panels.extend(panels);
        self
    }

    /// The page is narrow (see `sleipnir_ui::layout::page::is_narrow`): one column of panels, and
    /// the header's actions under its lead.
    pub fn narrow(mut self, on: bool) -> Self {
        self.narrow = on;
        self
    }

    /// At most `w` points wide, centred in the room the page has.
    pub fn max_width(mut self, w: f32) -> Self {
        self.max_width = Some(w);
        self
    }

    /// The page, filling the room it is given and scrolling when its column is taller. `S` is
    /// the app state the page's scroller measures against.
    pub fn build<S: 'static>(self, t: Theme) -> El {
        let key = self.key;
        let mut header = PageHeader::new(key.clone(), self.title).narrow(self.narrow);
        if let Some(lead) = self.lead {
            header = header.lead(lead);
        }
        if let Some(actions) = self.actions {
            header = header.actions(actions);
        }
        let mut page = Page::new(key.clone()).header(header);
        if let Some(stats) = self.stats {
            page = page.section(col().key(part(&key, "stats")).w_full().child(stats));
        }
        if !self.panels.is_empty() {
            page = page.section(grid(t, &key, self.panels, self.narrow));
        }
        if let Some(w) = self.max_width {
            page = page.max_width(w);
        }
        page.build::<S>(t)
    }
}

/// The panels in rows of [`columns`] equal cells, [`PANEL_GAP`] apart.
fn grid(t: Theme, key: &str, panels: Vec<Panel>, narrow: bool) -> El {
    let per_row = columns(narrow);
    // Each cell is a bare column that takes an equal share (a padded panel's own width would be
    // added to its share), and its panel fills it.
    let cell = || col().w(0.0).grow(1.0).min_w(0.0);
    let mut cells = panels.into_iter().map(|p| cell().child(p.build(t).w_full().grow(1.0))).peekable();
    let mut grid = col().key(part(key, "panels")).w_full().gap(PANEL_GAP);
    let mut n = 0;
    while cells.peek().is_some() {
        let line: Vec<El> = cells.by_ref().take(per_row).collect();
        let short = per_row - line.len();
        let mut line = row().key(format!("{key}-row-{n}")).w_full().gap(PANEL_GAP).items_stretch().children(line);
        // The empty cells of a short last row, so its panels keep the column's width.
        for i in 0..short {
            line = line.child(cell().key(format!("{key}-fill-{i}")).a11y_hidden());
        }
        grid = grid.child(line);
        n += 1;
    }
    grid
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::el;
    use sleipnir_ui::elements::testing::{Mounted, a11y, both, info, inside, mount};
    use sleipnir_ui::layout::page::NARROW_BELOW;

    /// The mount window's width.
    const WINDOW_W: f32 = 480.0;
    const STATS_H: f32 = 48.0;
    const SHORT: f32 = 40.0;
    const TALL: f32 = 90.0;

    fn body(key: &'static str, h: f32) -> El {
        el().key(key).w_full().h(h)
    }

    fn panel(key: &'static str, title: &str, inner: &'static str, h: f32) -> Panel {
        Panel::new(key, title).child(body(inner, h))
    }

    fn page(t: Theme<'static>, panels: usize, narrow: bool) -> El {
        let all = [
            panel("p0", "Recent", "b0", SHORT),
            panel("p1", "This week", "b1", TALL),
            panel("p2", "Facts", "b2", SHORT),
            panel("p3", "Activity", "b3", SHORT),
        ];
        DashboardPage::new("h", "Welcome back")
            .lead("What happened while you were away.")
            .stats(el().key("stats").w_full().h(STATS_H))
            .panels(all.into_iter().take(panels))
            .narrow(narrow)
            .build::<Mounted>(t)
    }

    fn four(t: Theme<'static>) -> El {
        page(t, 4, false)
    }

    fn three(t: Theme<'static>) -> El {
        page(t, 3, false)
    }

    fn four_narrow(t: Theme<'static>) -> El {
        page(t, 4, true)
    }

    fn header_only(t: Theme<'static>) -> El {
        DashboardPage::new("h", "Welcome back").build::<Mounted>(t)
    }

    fn with_actions(t: Theme<'static>) -> El {
        DashboardPage::new("h", "Welcome back").lead("Lead").actions(el().key("act").size(80.0, 28.0)).build::<Mounted>(t)
    }

    fn with_actions_narrow(t: Theme<'static>) -> El {
        DashboardPage::new("h", "Welcome back").lead("Lead").actions(el().key("act").size(80.0, 28.0)).narrow(true).build::<Mounted>(t)
    }

    fn accessory(t: Theme<'static>) -> El {
        let long = "A panel title much too long to fit in the card beside its accessory control".repeat(2);
        let panel = Panel::new("p0", long).accessory(el().key("all").role("button").label("View all").size(64.0, 24.0)).child(body("b0", SHORT));
        DashboardPage::new("h", "Home").panel(panel).narrow(true).build::<Mounted>(t)
    }

    fn rect(rt: &rune::Runtime<Mounted>, key: &str) -> [f32; 4] {
        info(rt, key).rect
    }

    #[test]
    fn blocks_dashboard_page_columns_are_two_or_one_when_narrow() {
        assert_eq!((columns(false), columns(true)), (COLUMNS, 1));
        assert_eq!(COLUMNS, 2);
    }

    #[test]
    fn blocks_dashboard_page_header_is_the_page_headers_title_lead_and_actions() {
        for t in both() {
            let rt = mount(t, with_actions);
            let (title, lead, act, header) = (info(&rt, "h-title"), info(&rt, "h-lead"), info(&rt, "act"), info(&rt, "h-header"));
            assert_eq!((title.role, title.level, title.text.as_deref()), ("heading", Some(1), Some("Welcome back")));
            assert_eq!(lead.text.as_deref(), Some("Lead"));
            assert_eq!(act.rect[0] + act.rect[2], header.rect[0] + header.rect[2], "the actions end the header");
            assert_eq!(header.rect[0], rect(&rt, "h")[0] + t.metrics().gutter, "on the page's text rail");
            assert_eq!(info(&rt, "h-scroll").scroll_axes, [false, true], "on the library's scrolling page");
        }
    }

    #[test]
    fn blocks_dashboard_page_narrow_drops_the_actions_under_the_lead() {
        let rt = mount(both()[0], with_actions_narrow);
        let (lead, act) = (rect(&rt, "h-lead"), rect(&rt, "act"));
        assert!(act[1] >= lead[1] + lead[3], "under the lead: {act:?} {lead:?}");
        assert_eq!(act[0], rect(&rt, "h-title")[0], "at the leading edge");
    }

    #[test]
    fn blocks_dashboard_page_stats_sit_between_the_header_and_the_panels() {
        for t in both() {
            let rt = mount(t, four);
            let (header, stats, slot, grid) = (rect(&rt, "h-header"), rect(&rt, "stats"), rect(&rt, "h-stats"), rect(&rt, "h-panels"));
            let gap = t.metrics().section_gap;
            assert_eq!(slot[1], header[1] + header[3] + gap, "a section gap under the header");
            assert_eq!((stats[1], stats[2], stats[3]), (slot[1], slot[2], STATS_H), "the strip fills the column");
            assert_eq!(grid[1], slot[1] + slot[3] + gap, "the panels a section gap under it");
            assert_eq!(inside(&rt, "h-stats", "stats").key.as_deref(), Some("stats"));
        }
    }

    #[test]
    fn blocks_dashboard_page_without_stats_or_panels_there_is_only_the_header() {
        let rt = mount(both()[0], header_only);
        let keys: Vec<_> = rt.elements().into_iter().filter_map(|e| e.key).collect();
        for part in ["h-stats", "h-panels", "h-row-0", "h-lead", "h-actions"] {
            assert!(!keys.iter().any(|k| k == part), "{part} without its content");
        }
        assert!(keys.iter().any(|k| k == "h-title"));
    }

    #[test]
    fn blocks_dashboard_page_panels_stand_in_two_equal_columns() {
        for t in both() {
            let rt = mount(t, four);
            let (a, b, c, d) = (rect(&rt, "p0"), rect(&rt, "p1"), rect(&rt, "p2"), rect(&rt, "p3"));
            let grid = rect(&rt, "h-panels");
            assert_eq!((a[1], b[1]), (grid[1], grid[1]), "two to a row");
            assert_eq!(a[2], b[2], "equal columns");
            assert_eq!(a[0], grid[0]);
            assert_eq!(b[0], a[0] + a[2] + PANEL_GAP, "a gap apart");
            assert_eq!(b[0] + b[2], grid[0] + grid[2], "filling the column");
            assert_eq!((c[0], d[0], c[2], d[2]), (a[0], b[0], a[2], b[2]), "the next row on the same columns");
            assert_eq!(c[1], a[1] + a[3].max(b[3]) + PANEL_GAP, "rows a gap apart");
            assert!((grid[2] - (WINDOW_W - 2.0 * t.metrics().gutter)).abs() < 0.01);
        }
    }

    #[test]
    fn blocks_dashboard_page_panels_in_a_row_are_as_tall_as_the_tallest() {
        let rt = mount(both()[0], four);
        let (a, b) = (rect(&rt, "p0"), rect(&rt, "p1"));
        assert_eq!(a[3], b[3], "{a:?} {b:?}");
        assert!(b[3] > TALL, "the taller one sets it");
        assert!(rect(&rt, "p2")[3] < b[3], "the next row is its own");
    }

    #[test]
    fn blocks_dashboard_page_an_odd_last_panel_keeps_the_column_width() {
        for t in both() {
            let rt = mount(t, three);
            let (a, c, fill) = (rect(&rt, "p0"), rect(&rt, "p2"), rect(&rt, "h-fill-0"));
            assert_eq!((c[0], c[2]), (a[0], a[2]), "the same column and width as above");
            assert_eq!(fill[0], rect(&rt, "p1")[0], "the empty half where the second would be");
            assert_eq!(fill[2], a[2]);
            let keys: Vec<_> = rt.elements().into_iter().filter_map(|e| e.key).collect();
            assert_eq!(keys.iter().filter(|k| k.starts_with("h-fill")).count(), 1);
            assert!(a11y(&rt, "h-fill-0").is_none(), "the filler is out of the tree");
        }
        let even = mount(both()[0], four);
        assert!(!even.elements().iter().any(|e| e.key.as_deref().is_some_and(|k| k.starts_with("h-fill"))), "none for an even count");
    }

    #[test]
    fn blocks_dashboard_page_narrow_stacks_the_panels_in_one_full_width_column() {
        for t in both() {
            let rt = mount(t, four_narrow);
            let grid = rect(&rt, "h-panels");
            let mut next = grid[1];
            for key in ["p0", "p1", "p2", "p3"] {
                let r = rect(&rt, key);
                assert_eq!((r[0], r[1], r[2]), (grid[0], next, grid[2]), "{key} in the one column");
                next = r[1] + r[3] + PANEL_GAP;
            }
            assert!(grid[2] < NARROW_BELOW, "the mount window is a narrow page");
        }
    }

    #[test]
    fn blocks_dashboard_page_a_panel_is_a_hairline_card_on_the_token_surface() {
        for t in both() {
            let rt = mount(t, four);
            let p = info(&rt, "p0");
            assert_eq!((p.fill, p.radius, p.border_color), (t.k.c.bg_base, RADIUS.lg, Some(t.border_muted())));
            let (header, title, body) = (rect(&rt, "p0-header"), info(&rt, "p0-title"), rect(&rt, "p0-body"));
            assert!(header[0] >= p.rect[0] + PANEL_PAD && header[1] >= p.rect[1] + PANEL_PAD, "padded inside");
            assert_eq!(body[1], header[1] + header[3] + BODY_GAP, "the body under the header");
            assert_eq!(body[0], header[0]);
            assert_eq!(title.text_color, Some(t.ink(TextRole::Label)));
            assert_eq!(inside(&rt, "p0-body", "b0").key.as_deref(), Some("b0"));
            assert_eq!(rect(&rt, "b0")[2], body[2], "the body takes the card's inner width");
        }
    }

    #[test]
    fn blocks_dashboard_page_a_panel_is_a_group_named_by_its_level_two_title() {
        let rt = mount(both()[1], four);
        let title = a11y(&rt, "p1-title").unwrap_or_default();
        assert_eq!((title["role"].as_str(), title["level"].as_u64(), title["name"].as_str()), (Some("heading"), Some(2), Some("This week")));
        let group = a11y(&rt, "p1").unwrap_or_default();
        assert_eq!((group["role"].as_str(), group["name"].as_str()), (Some("group"), Some("This week")), "{group}");
    }

    #[test]
    fn blocks_dashboard_page_an_accessory_ends_the_title_line_and_the_title_truncates() {
        for t in both() {
            let rt = mount(t, accessory);
            let (p, header, title, acc) = (rect(&rt, "p0"), rect(&rt, "p0-header"), rect(&rt, "p0-title"), rect(&rt, "all"));
            assert_eq!(acc[0] + acc[2], header[0] + header[2], "at the header's trailing end");
            assert!(title[0] + title[2] <= acc[0], "the title gives way");
            assert!(acc[0] + acc[2] <= p[0] + p[2] - PANEL_PAD, "inside the card");
            let (am, hm) = (acc[1] + acc[3] / 2.0, header[1] + header[3] / 2.0);
            assert!((am - hm).abs() < 0.5, "centred on the line");
            let node = a11y(&rt, "all").unwrap_or_default();
            assert_eq!((node["role"].as_str(), node["name"].as_str()), (Some("button"), Some("View all")));
        }
    }

    #[test]
    fn blocks_dashboard_page_max_width_holds_a_centred_column() {
        fn view(t: Theme<'static>) -> El {
            DashboardPage::new("h", "Home").panel(Panel::new("p0", "One").child(body("b0", SHORT))).max_width(320.0).build::<Mounted>(t)
        }
        let rt = mount(both()[0], view);
        let column = rect(&rt, "h");
        assert_eq!((column[0], column[2]), ((WINDOW_W - 320.0) / 2.0, 320.0));
    }
}
