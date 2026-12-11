//! DashboardShell: a dashboard app's window, over the library's [`AppShell`].
//!
//! ```ignore
//! DashboardShell::new("app", "Sleipnir")
//!     .mark(IconTile::new(&icons::CUBE).size(TILE_SM).tone(Tone::Accent).build(t))
//!     .nav(SidebarNav::new("app-nav").section(NavSection::new("app-pages").items(pages)).reveal(true).build(t))
//!     .foot(account_row)
//!     .title("Overview")
//!     .actions(Button::new("Export").build(t.k))
//!     .main(DashboardPage::new("home", "Welcome back").stats(strip).panel(panel).build::<App>(t))
//!     .sidebar_width(s.sidebar_w).sidebar_open(s.sidebar_open)
//!     .build::<App>(t)
//! ```
//!
//! - **Composition**: this block fills [`AppShell`]'s slots and adds no behaviour of its own: the
//!   ground, the raised panel, the slide of the sidebar and side regions, the landmarks, the
//!   inert closed regions and the dock are all the library's. [`sidebar_width`], [`sidebar_open`],
//!   [`side`], [`side_width`], [`side_open`], [`side_label`] and [`dock`] pass straight through
//!   (the widths and the open flags are the app's, as is a resize handle on the sidebar's
//!   edge). See [`AppShell`] for their defaults.
//! - **Sidebar**: on the ground, a column the width of the sidebar. At its top the **brand
//!   header**: `t.metrics().header_h` tall, the optional [`mark`](DashboardShell::mark) (any
//!   element, such as an icon tile) then the app's name ([`TextRole::Title`], one line,
//!   truncated), inset so the name stands over the rows' labels. Under it the app's
//!   **navigation**: a built [`SidebarNav`](sleipnir_ui::navigation::sidebar_nav::SidebarNav)
//!   (or any element) in a scroller that takes the room between the header and the foot, so a
//!   long list scrolls and a nav built with `.reveal(true)` has its scroller. At the bottom the
//!   optional **foot** (an account row, a plan note, a version) stays pinned, whatever the nav's
//!   length. Which row is open is the app's: a row's `on_select` stores it and the app passes
//!   the new [`title`](DashboardShell::title) and main region.
//! - **Titlebar**: the band across the panel's top, `t.metrics().header_h` tall, inset by a
//!   row's `row_px`: the current page's title ([`TextRole::Title`], a level 1 `heading`, one
//!   line, truncated) at the leading end and, at the trailing end, optional
//!   [`actions`](DashboardShell::actions) (buttons, a toolbar) centred on the line. The page
//!   under it should not repeat the title as a second level 1: give a home page's header
//!   another line (see [`DashboardPage`](super::page::DashboardPage)).
//! - **Scrolling**: the nav scrolls in the sidebar; the main region is the page's to scroll
//!   ([`DashboardPage`](super::page::DashboardPage) is a scrolling page).
//! - **Accessibility**: the sidebar is a `navigation` landmark named by the app's name; its
//!   visible name and the mark are hidden from the tree (the landmark names them). The
//!   titlebar is [`AppShell`]'s `banner`, the main region its `main`, a side region its
//!   `complementary` when [`side_label`] names it. The nav's own tablists and the foot's
//!   controls keep their names. A closed sidebar is inert and hidden, with everything in it.
//! - **Generic**: `build::<S>(t)` takes the app's state type `S` for the nav's scroller, as
//!   [`Page::build`](sleipnir_ui::layout::page::Page::build) does.
//!
//! Keyed `<key>` (the ground) with [`AppShell`]'s parts (`-sidebar`, `-panel`, `-titlebar`,
//! `-main`, `-side`…), and ours: `<key>-menu` (the sidebar's landmark column), `-brand` with
//! `-mark` and `-name`, `-nav` (the scroller) with `-nav-body`, `-foot`; `-bar` (the titlebar's
//! line) with `-title` and `-actions`.
//!
//! [`sidebar_width`]: DashboardShell::sidebar_width
//! [`sidebar_open`]: DashboardShell::sidebar_open
//! [`side`]: DashboardShell::side
//! [`side_width`]: DashboardShell::side_width
//! [`side_open`]: DashboardShell::side_open
//! [`side_label`]: DashboardShell::side_label
//! [`dock`]: DashboardShell::dock

use rune::{El, col, row};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};
use sleipnir_ui::layout::app_shell::{AppShell, SIDE_WIDTH, SIDEBAR_WIDTH};
use sleipnir_ui::scroller::{Bar, scroller};

/// Inside the sidebar, either side of the nav and the foot: the rows' fill starts here.
const SIDE_PAD: f32 = SPACE.sm;
/// The brand header's inset: the nav's inset and the room a row's label has inside its fill, so
/// the mark and the name stand over the rows' icons and labels.
const BRAND_PX: f32 = SIDE_PAD + SPACE.sm;
/// The mark to the app's name.
const BRAND_GAP: f32 = SPACE.sm;
/// Under the nav's last row and above the foot, and under the foot.
const FOOT_PY: f32 = SPACE.sm;
/// Between the titlebar's title and its actions.
const BAR_GAP: f32 = SPACE.md;

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// `DashboardShell::new("app", "Sleipnir").nav(nav).title("Overview").main(page).build::<App>(t)`.
pub struct DashboardShell {
    key: String,
    name: String,
    mark: Option<El>,
    nav: Option<El>,
    foot: Option<El>,
    title: String,
    actions: Option<El>,
    main: El,
    sidebar_w: f32,
    sidebar_open: bool,
    side: Option<El>,
    side_w: f32,
    side_open: bool,
    side_label: Option<String>,
    dock: Option<El>,
}

impl DashboardShell {
    /// The window keyed `key` for the app called `name`: its sidebar's header and landmark name.
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            mark: None,
            nav: None,
            foot: None,
            title: String::new(),
            actions: None,
            main: rune::el(),
            sidebar_w: SIDEBAR_WIDTH,
            sidebar_open: true,
            side: None,
            side_w: SIDE_WIDTH,
            side_open: true,
            side_label: None,
            dock: None,
        }
    }

    /// The app's mark, before its name in the brand header: any element (an icon tile, a logo).
    /// Decoration: it is hidden from assistive technology.
    pub fn mark(mut self, mark: El) -> Self {
        self.mark = Some(mark);
        self
    }

    /// The app's navigation, built: a `SidebarNav` or any element. It is scrolled in the room
    /// between the brand header and the foot.
    pub fn nav(mut self, nav: El) -> Self {
        self.nav = Some(nav);
        self
    }

    /// An element pinned to the sidebar's bottom (an account row, a version line).
    pub fn foot(mut self, foot: El) -> Self {
        self.foot = Some(foot);
        self
    }

    /// The current page's title, a level 1 heading in the titlebar.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Controls at the titlebar's trailing end.
    pub fn actions(mut self, actions: El) -> Self {
        self.actions = Some(actions);
        self
    }

    /// The main region's content: the current page.
    pub fn main(mut self, main: El) -> Self {
        self.main = main;
        self
    }

    /// The sidebar's width when open (the app's: its resize handle writes it).
    pub fn sidebar_width(mut self, width: f32) -> Self {
        self.sidebar_w = width;
        self
    }

    /// Whether the sidebar is shown.
    pub fn sidebar_open(mut self, open: bool) -> Self {
        self.sidebar_open = open;
        self
    }

    /// A region at the panel's trailing edge (an inspector), passed to [`AppShell::side`].
    pub fn side(mut self, side: El) -> Self {
        self.side = Some(side);
        self
    }

    /// The side region's width when open.
    pub fn side_width(mut self, width: f32) -> Self {
        self.side_w = width;
        self
    }

    /// Whether the side region is shown.
    pub fn side_open(mut self, open: bool) -> Self {
        self.side_open = open;
        self
    }

    /// Names the side region as a `complementary` landmark.
    pub fn side_label(mut self, label: impl Into<String>) -> Self {
        self.side_label = Some(label.into());
        self
    }

    /// A pane across the panel's bottom: a built `BottomDock`.
    pub fn dock(mut self, dock: El) -> Self {
        self.dock = Some(dock);
        self
    }

    /// The window. `S` is the app's state type, for the nav's scroller.
    pub fn build<S: 'static>(self, t: Theme) -> El {
        let Self { key, name, mark, nav, foot, title, actions, main, sidebar_w, sidebar_open, side, side_w, side_open, side_label, dock } = self;
        let menu = col()
            .key(part(&key, "menu"))
            .role("navigation")
            .label(name.clone())
            .w_full()
            .h_full()
            .child(brand(t, &key, &name, mark))
            .child(scrolled_nav::<S>(t, &key, nav))
            .children(pinned(&key, foot));
        let mut shell = AppShell::new(key.clone())
            .sidebar(menu)
            .sidebar_width(sidebar_w)
            .sidebar_open(sidebar_open)
            .titlebar(titlebar(t, &key, title, actions))
            .main(main)
            .side_width(side_w)
            .side_open(side_open);
        if let Some(side) = side {
            shell = shell.side(side);
        }
        if let Some(label) = side_label {
            shell = shell.side_label(label);
        }
        if let Some(dock) = dock {
            shell = shell.dock(dock);
        }
        shell.build(t)
    }
}

/// The brand header's line: the mark, then the app's name.
fn brand(t: Theme, key: &str, name: &str, mark: Option<El>) -> El {
    let mark = mark.map(|m| row().key(part(key, "mark")).center_y().a11y_hidden().child(m));
    row()
        .key(part(key, "brand"))
        .w_full()
        .h(t.metrics().header_h)
        .px(BRAND_PX)
        .gap(BRAND_GAP)
        .center_y()
        .children(mark)
        .child(t.typeset(TextRole::Title, name).key(part(key, "name")).truncate().shrink().min_w(0.0).a11y_hidden())
}

/// The nav in a scroller that takes the room the header and the foot leave.
fn scrolled_nav<S: 'static>(t: Theme, key: &str, nav: Option<El>) -> El {
    let body = col().key(part(key, "nav-body")).w_full().px(SIDE_PAD).children(nav);
    scroller(part(key, "nav")).bar(Bar::ScrollView).build::<S>(t.p, col().w_full().grow(1.0).min_h(0.0), body)
}

/// The foot, in its inset, when there is one.
fn pinned(key: &str, foot: Option<El>) -> Option<El> {
    foot.map(|f| col().key(part(key, "foot")).w_full().px(SIDE_PAD).py(FOOT_PY).child(f))
}

/// The titlebar's line: the page's title, then the actions.
fn titlebar(t: Theme, key: &str, title: String, actions: Option<El>) -> El {
    let m = t.metrics();
    let actions = actions.map(|a| row().key(part(key, "actions")).center_y().child(a));
    let title = t.typeset(TextRole::Title, title).key(part(key, "title")).role("heading").level(1).truncate().grow(1.0).min_w(0.0);
    row().key(part(key, "bar")).w_full().h(m.header_h).px(m.row_px).gap(BAR_GAP).center_y().child(title).children(actions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Tx, el};
    use sleipnir_ui::elements::testing::{Mounted, a11y, both, click, info, inside, mount};
    use sleipnir_ui::layout::dock::BottomDock;
    use sleipnir_ui::navigation::nav_item::NavItem;
    use sleipnir_ui::navigation::sidebar_nav::{NavSection, SidebarNav};

    const W: f32 = 480.0;
    const H: f32 = 360.0;
    const SIDEBAR: f32 = 160.0;
    const ROWS: usize = 3;
    const MANY: usize = 40;

    fn nav(t: Theme<'static>, rows: usize) -> El {
        let items = (0..rows).map(|i| {
            NavItem::new(format!("page-{i}"), format!("Page {i}")).selected(i == 0).on_select(move |s: &mut Mounted, _: &mut Tx| {
                s.log.push(["home", "reports", "team"][i % ROWS]);
            })
        });
        SidebarNav::new("app-nav-list").section(NavSection::new("app-pages").items(items)).reveal(true).build(t)
    }

    fn account() -> El {
        el().key("account").role("button").label("Account").w_full().h(28.0)
    }

    fn window(shell: DashboardShell, t: Theme<'static>) -> El {
        el().w(W).h(H).child(shell.build::<Mounted>(t))
    }

    fn base(rows: usize) -> impl Fn(Theme<'static>) -> DashboardShell {
        move |t| {
            DashboardShell::new("app", "Sleipnir")
                .mark(el().key("logo").size(20.0, 20.0))
                .nav(nav(t, rows))
                .foot(account())
                .title("Overview")
                .actions(el().key("export").role("button").label("Export").size(64.0, 24.0))
                .main(el().key("page").w_full().h_full())
                .sidebar_width(SIDEBAR)
        }
    }

    fn full(t: Theme<'static>) -> El {
        window(base(ROWS)(t), t)
    }

    fn long_nav(t: Theme<'static>) -> El {
        window(base(MANY)(t), t)
    }

    fn bare(t: Theme<'static>) -> El {
        window(DashboardShell::new("app", "Sleipnir").main(el().key("page").w_full().h_full()), t)
    }

    fn sides(t: Theme<'static>) -> El {
        let dock = BottomDock::new("dock", el().key("dock-body")).height(60.0).build(t);
        let shell = base(ROWS)(t).side(el().key("inspector").w_full().h_full()).side_width(100.0).side_label("Details").dock(dock);
        window(shell, t)
    }

    fn closed(t: Theme<'static>) -> El {
        window(base(ROWS)(t).sidebar_open(false).side(el().key("inspector")).side_open(false), t)
    }

    fn y(rt: &rune::Runtime<Mounted>, key: &str) -> [f32; 2] {
        let r = info(rt, key).rect;
        [r[1], r[1] + r[3]]
    }

    #[test]
    fn blocks_dashboard_shell_fills_the_library_app_shell_slots() {
        for t in both() {
            let rt = mount(t, full);
            let (ground, panel) = (info(&rt, "app"), info(&rt, "app-panel"));
            assert_eq!((ground.fill, panel.fill), (t.k.c.bg_deep, t.k.c.bg_base), "the library's ground and raised panel");
            assert_eq!(info(&rt, "app-sidebar").rect, [0.0, 0.0, SIDEBAR, H]);
            for part in ["app-menu", "app-brand", "app-nav", "app-foot"] {
                assert_eq!(inside(&rt, "app-sidebar", part).key.as_deref(), Some(part), "{part} in the sidebar");
            }
            assert_eq!(inside(&rt, "app-titlebar", "app-bar").key.as_deref(), Some("app-bar"));
            assert_eq!(inside(&rt, "app-main", "page").key.as_deref(), Some("page"));
        }
    }

    #[test]
    fn blocks_dashboard_shell_brand_header_is_the_mark_then_the_name() {
        for t in both() {
            let rt = mount(t, full);
            let (brand, mark, name) = (info(&rt, "app-brand"), info(&rt, "logo"), info(&rt, "app-name"));
            assert_eq!(brand.rect[3], t.metrics().header_h);
            assert_eq!(brand.rect[1], 0.0, "at the sidebar's top");
            assert_eq!(mark.rect[0], brand.rect[0] + BRAND_PX, "inset to stand over the rows' labels");
            assert!(mark.rect[0] + mark.rect[2] < name.rect[0], "the mark leads the name");
            assert_eq!((name.text.as_deref(), name.text_color), (Some("Sleipnir"), Some(t.ink(TextRole::Title))));
            let line = brand.rect[1] + brand.rect[3] / 2.0;
            for e in [&mark, &name] {
                assert!((e.rect[1] + e.rect[3] / 2.0 - line).abs() < 0.5, "centred on the header line");
            }
        }
    }

    #[test]
    fn blocks_dashboard_shell_stacks_brand_nav_and_the_foot_pinned_to_the_bottom() {
        for t in both() {
            let rt = mount(t, full);
            let (brand, list, foot, account, menu) =
                (y(&rt, "app-brand"), y(&rt, "app-nav-list"), y(&rt, "app-foot"), y(&rt, "account"), y(&rt, "app-menu"));
            assert!(brand[1] <= list[0], "the nav under the brand");
            assert!(list[1] <= foot[0], "the foot under the nav");
            assert_eq!(foot[1], menu[1], "the foot ends the sidebar");
            assert!(account[1] < foot[1] && account[0] >= foot[0], "the foot's row inside its inset");
            let nav = info(&rt, "app-nav");
            assert_eq!(nav.rect[1], brand[1], "the scroller starts under the header");
            assert_eq!(nav.rect[1] + nav.rect[3], foot[0], "and takes what the foot leaves");
            assert_eq!(info(&rt, "page-0").rect[0], SIDE_PAD, "rows start at the sidebar's inset");
        }
    }

    #[test]
    fn blocks_dashboard_shell_a_long_nav_scrolls_and_the_foot_stays_put() {
        let t = both()[0];
        let (short, long) = (mount(t, full), mount(t, long_nav));
        let nav = info(&long, "app-nav");
        assert_eq!(nav.scroll_axes, [false, true], "the nav scrolls");
        assert!(info(&long, "app-nav-list").rect[3] > nav.rect[3], "the rows run past it");
        assert_eq!(y(&long, "app-foot"), y(&short, "app-foot"), "the foot does not move");
        assert!(y(&long, "app-foot")[1] <= H, "and stays in the window");
    }

    #[test]
    fn blocks_dashboard_shell_titlebar_is_the_page_title_and_trailing_actions() {
        for t in both() {
            let rt = mount(t, full);
            let (bar, title, actions, export) = (info(&rt, "app-bar"), info(&rt, "app-title"), info(&rt, "app-actions"), info(&rt, "export"));
            let m = t.metrics();
            assert_eq!(bar.rect[3], m.header_h);
            assert_eq!((title.role, title.level, title.text.as_deref()), ("heading", Some(1), Some("Overview")));
            assert_eq!(title.text_color, Some(t.ink(TextRole::Title)));
            assert_eq!(title.rect[0], bar.rect[0] + m.row_px, "the title leads, inset by a row's");
            assert_eq!(export.rect[0] + export.rect[2], bar.rect[0] + bar.rect[2] - m.row_px, "the actions end the line");
            assert!(title.rect[0] + title.rect[2] <= actions.rect[0], "beside the title");
            for e in [&title, &actions] {
                assert!((e.rect[1] + e.rect[3] / 2.0 - (bar.rect[1] + bar.rect[3] / 2.0)).abs() < 0.5, "centred on the line");
            }
            assert_eq!(info(&rt, "app-titlebar").role, "banner", "AppShell's band holds it");
        }
    }

    #[test]
    fn blocks_dashboard_shell_a_long_title_gives_way_before_the_actions() {
        fn view(t: Theme<'static>) -> El {
            let title = "A very long page title that cannot possibly fit beside its actions in a narrow window".repeat(2);
            window(base(ROWS)(t).title(title), t)
        }
        let rt = mount(both()[1], view);
        let (title, export, bar) = (info(&rt, "app-title"), info(&rt, "export"), info(&rt, "app-bar"));
        assert!(title.rect[0] + title.rect[2] <= export.rect[0], "the title stops short of the actions");
        assert!(export.rect[0] + export.rect[2] <= bar.rect[0] + bar.rect[2], "which stay in the bar");
    }

    #[test]
    fn blocks_dashboard_shell_pressing_a_nav_row_runs_its_handler() {
        let mut rt = mount(both()[1], full);
        click(&mut rt, "page-2");
        click(&mut rt, "page-1");
        assert_eq!(rt.state.log, ["team", "reports"]);
    }

    #[test]
    fn blocks_dashboard_shell_sidebar_is_one_named_navigation_and_its_texts_are_hidden() {
        let rt = mount(both()[0], full);
        let menu = a11y(&rt, "app-menu").unwrap_or_default();
        assert_eq!((menu["role"].as_str(), menu["name"].as_str()), (Some("navigation"), Some("Sleipnir")), "{menu}");
        for hidden in ["app-name", "app-mark", "logo"] {
            assert!(a11y(&rt, hidden).is_none(), "{hidden} is named by the landmark, out of the tree");
        }
        let title = a11y(&rt, "app-title").unwrap_or_default();
        assert_eq!((title["role"].as_str(), title["level"].as_u64(), title["name"].as_str()), (Some("heading"), Some(1), Some("Overview")));
        for control in [("export", "Export"), ("account", "Account")] {
            let node = a11y(&rt, control.0).unwrap_or_default();
            assert_eq!((node["role"].as_str(), node["name"].as_str()), (Some("button"), Some(control.1)), "{node}");
        }
        let row = a11y(&rt, "page-1").unwrap_or_default();
        assert_eq!((row["role"].as_str(), row["name"].as_str()), (Some("tab"), Some("Page 1")), "{row}");
        assert_eq!(info(&rt, "app-main").role, "main");
    }

    #[test]
    fn blocks_dashboard_shell_every_part_is_optional() {
        let rt = mount(both()[0], bare);
        let keys: Vec<_> = rt.elements().into_iter().filter_map(|e| e.key).collect();
        for part in ["app-mark", "app-foot", "app-actions", "app-side", "app-nav-list"] {
            assert!(!keys.iter().any(|k| k == part), "{part} without its content");
        }
        for part in ["app-brand", "app-name", "app-title", "app-nav", "app-main"] {
            assert!(keys.iter().any(|k| k == part), "{part} always");
        }
        assert_eq!(info(&rt, "app-sidebar").rect[2], SIDEBAR_WIDTH, "the library's default width");
        assert_eq!(info(&rt, "app-title").text.as_deref(), Some(""), "an untitled page");
    }

    #[test]
    fn blocks_dashboard_shell_passes_widths_side_and_dock_to_the_app_shell() {
        let rt = mount(both()[1], sides);
        assert_eq!(info(&rt, "app-sidebar").rect[2], SIDEBAR);
        let side = info(&rt, "app-side");
        assert_eq!((side.rect[2], side.role, side.label.as_deref()), (100.0, "complementary", Some("Details")));
        assert_eq!(inside(&rt, "app-side", "inspector").rect[2], 100.0 - rt.state.t.hair, "its content, past its rule");
        let (dock, panel) = (info(&rt, "dock"), info(&rt, "app-panel"));
        assert!((dock.rect[3] - 60.0).abs() <= rt.state.t.hair, "the dock's height (and its rule): {}", dock.rect[3]);
        assert!(dock.rect[1] + dock.rect[3] <= panel.rect[1] + panel.rect[3], "the dock ends the panel");
        assert!(info(&rt, "app-body").rect[1] + info(&rt, "app-body").rect[3] <= dock.rect[1] + 0.01);
    }

    #[test]
    fn blocks_dashboard_shell_closed_regions_are_inert_and_out_of_the_tree() {
        let mut rt = mount(both()[0], closed);
        for _ in 0..120 {
            rt.frame(1.0 / 60.0);
        }
        let (sidebar, side) = (info(&rt, "app-sidebar"), info(&rt, "app-side"));
        assert_eq!((sidebar.rect[2], side.rect[2]), (0.0, 0.0));
        assert!(sidebar.inert && side.inert);
        for hidden in ["app-menu", "account", "page-0", "inspector"] {
            assert!(a11y(&rt, hidden).is_none(), "{hidden} is hidden");
        }
        assert!(a11y(&rt, "app-title").is_some() && a11y(&rt, "app-main").is_some(), "the page stays");
    }
}
