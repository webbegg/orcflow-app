//! AppShell: a window's ground and the raised panel that stands on it, with their slots.
//!
//! The ground is the theme's deep background; the sidebar sits straight on it at the leading
//! edge. The main panel is the base background raised off the ground, inset [`INSET`] from the
//! window's edges (flush with the sidebar when one is open), rounded by [`RADIUS.xl`](RADIUS),
//! outlined by a hairline. It stacks, top to bottom: the titlebar band and a rule under it, the
//! body (the main region and, at its trailing edge behind a rule, an optional side region), and
//! an optional dock.
//!
//! ```ignore
//! AppShell::new("shell")
//!     .sidebar(sidebar).sidebar_width(s.sidebar_w).sidebar_open(s.sidebar_open)
//!     .titlebar(bar)
//!     .main(page)
//!     .side(inspector).side_open(s.inspector_open)
//!     .dock(BottomDock::new("terminal", terminal).height(s.dock_h).open(s.dock_open).build(t))
//!     .build(t)
//! ```
//!
//! **Plain composition, not the kit's `SplitView`.** `SplitView` owns its panes' widths in a
//! `PaneState` and brings its own grips, titlebar inset for the traffic lights, hover peek and
//! toggle button, none of which a library layout should decide. AppShell is stateless: the
//! widths and the open flags come from the caller, so the shell's own fields
//! (`sidebar_w`, `sidebar_open`), a [`ResizeHandle`](super::resize::ResizeHandle) on the
//! sidebar's edge and the app's toggle drive it as they did before. An app that wants the
//! kit's peeking sidebar uses `SplitView` directly. Both lay out the same ground and panel.
//!
//! The sidebar and side regions slide on [`motion::PANEL`] as their width or open flag changes
//! (Rune shortens it under Reduce motion), their content keeping its width and clipped so
//! nothing reflows mid-slide; a closed one is inert and hidden from assistive technology. Give a
//! [`ResizeHandle`](super::resize::ResizeHandle) its place in the parent that holds the shell,
//! or over the sidebar's edge, as the app does today: drags commit instantly.
//!
//! Parts are keyed `{key}` (the ground), `{key}-sidebar` and `{key}-sidebar-content`,
//! `{key}-stage`, `{key}-panel`, `{key}-titlebar` (`banner`) and `{key}-titlebar-rule`,
//! `{key}-body`, `{key}-main` (`main`), `{key}-side`, `{key}-side-content` and
//! `{key}-side-rule`, and the dock under its own key.

use rune::{El, col, el, row};

use crate::foundations::{Elevation, METRICS, RADIUS, SPACE, Theme, motion};

/// The ground showing around the panel: its top, trailing and bottom edges, and its leading one
/// when there is no open sidebar.
pub const INSET: f32 = SPACE.sm;
/// The sidebar's width when none is given.
pub const SIDEBAR_WIDTH: f32 = 240.0;
/// The side region's width when none is given: a list column's.
pub const SIDE_WIDTH: f32 = METRICS.list_w;

/// `AppShell::new("shell").sidebar(s).titlebar(b).main(m).build(t)`.
pub struct AppShell {
    key: String,
    sidebar: Option<El>,
    sidebar_w: f32,
    sidebar_open: bool,
    titlebar: Option<El>,
    main: El,
    side: Option<El>,
    side_w: f32,
    side_open: bool,
    side_label: Option<String>,
    dock: Option<El>,
}

impl AppShell {
    /// A shell keyed `key` (its parts are keyed from it): nothing in it yet.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            sidebar: None,
            sidebar_w: SIDEBAR_WIDTH,
            sidebar_open: true,
            titlebar: None,
            main: el(),
            side: None,
            side_w: SIDE_WIDTH,
            side_open: true,
            side_label: None,
            dock: None,
        }
    }

    /// The sidebar, on the ground at the leading edge. It gives its own landmark and name.
    pub fn sidebar(mut self, sidebar: El) -> Self {
        self.sidebar = Some(sidebar);
        self
    }

    /// The sidebar's width when open; [`SIDEBAR_WIDTH`] by default.
    pub fn sidebar_width(mut self, width: f32) -> Self {
        self.sidebar_w = width.max(0.0);
        self
    }

    /// Whether the sidebar is shown; shown by default. Closed, it slides to nothing and the
    /// panel's leading edge takes the inset.
    pub fn sidebar_open(mut self, open: bool) -> Self {
        self.sidebar_open = open;
        self
    }

    /// The band across the top of the panel, a `banner`: a title row, a toolbar.
    pub fn titlebar(mut self, bar: El) -> Self {
        self.titlebar = Some(bar);
        self
    }

    /// The main region, a `main` landmark filling what the others leave.
    pub fn main(mut self, main: El) -> Self {
        self.main = main;
        self
    }

    /// A region at the panel's trailing edge, beside the main one (an inspector, a review).
    pub fn side(mut self, side: El) -> Self {
        self.side = Some(side);
        self
    }

    /// The side region's width when open; [`SIDE_WIDTH`] by default.
    pub fn side_width(mut self, width: f32) -> Self {
        self.side_w = width.max(0.0);
        self
    }

    /// Whether the side region is shown; shown by default.
    pub fn side_open(mut self, open: bool) -> Self {
        self.side_open = open;
        self
    }

    /// Names the side region as a `complementary` landmark. Without it the region is a plain
    /// container and its content gives its own role.
    pub fn side_label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.side_label = (!label.trim().is_empty()).then_some(label);
        self
    }

    /// A pane across the bottom of the panel, under both regions: a built [`BottomDock`].
    ///
    /// [`BottomDock`]: super::dock::BottomDock
    pub fn dock(mut self, dock: El) -> Self {
        self.dock = Some(dock);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let key = self.key;
        let part = |name: &str| format!("{key}-{name}");
        let sidebar_shown = self.sidebar.is_some() && self.sidebar_open;

        let sidebar = self.sidebar.map(|content| {
            let slot = col()
                .key(part("sidebar"))
                .role("none")
                .w(if self.sidebar_open { self.sidebar_w } else { 0.0 })
                .h_full()
                .clip_soft(0.0)
                .motion(motion::PANEL)
                .child(col().key(part("sidebar-content")).w(self.sidebar_w).h_full().child(content));
            if self.sidebar_open { slot } else { slot.inert().a11y_hidden() }
        });

        let titlebar = self.titlebar.map(|bar| {
            col()
                .key(part("titlebar"))
                .role("banner")
                .w_full()
                .child(bar)
                .child(el().key(part("titlebar-rule")).w_full().h(t.hair).fill(t.p.border_muted).a11y_hidden())
        });

        let main = col().key(part("main")).role("main").grow(1.0).min_w(0.0).h_full().child(self.main);
        let side = self.side.map(|content| {
            let rule = el().key(part("side-rule")).w(t.hair).h_full().fill(t.p.border_muted).a11y_hidden();
            let inner = row().key(part("side-content")).w(self.side_w).h_full().child(rule).child(col().grow(1.0).min_w(0.0).h_full().child(content));
            let slot =
                col().key(part("side")).w(if self.side_open { self.side_w } else { 0.0 }).h_full().clip_soft(0.0).motion(motion::PANEL).child(inner);
            let slot = match self.side_label {
                Some(label) => slot.role("complementary").label(label),
                None => slot.role("none"),
            };
            if self.side_open { slot } else { slot.inert().a11y_hidden() }
        });
        let body = row().key(part("body")).w_full().grow(1.0).min_h(0.0).child(main).children(side);

        // The hairline is the panel's border, with its children inside it so no fill paints over it.
        let panel = col()
            .key(part("panel"))
            .role("none")
            .grow(1.0)
            .min_h(0.0)
            .ml(if sidebar_shown { 0.0 } else { INSET })
            .mt(INSET)
            .mr(INSET)
            .mb(INSET)
            .radius(RADIUS.xl)
            .fill(c.bg_base)
            .border(t.hair, t.p.border)
            .padding(t.hair)
            .clip_soft(0.0)
            .motion(motion::PANEL)
            .children(titlebar)
            .child(body)
            .children(self.dock);
        let panel = t.elevate(panel, Elevation::Raised);
        let stage = col().key(part("stage")).grow(1.0).min_w(0.0).h_full().child(panel);

        // The OS window is the accessibility tree's root; the ground adds nothing to it.
        row().key(key.clone()).role("none").w_full().h_full().fill(c.bg_deep).children(sidebar).child(stage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info, mount};
    use crate::layout::dock::BottomDock;

    const W: f32 = 480.0;
    const H: f32 = 360.0;
    const SIDEBAR: f32 = 120.0;
    const SIDE: f32 = 100.0;
    const DOCK: f32 = 60.0;
    const BAR: f32 = 40.0;

    fn full(t: Theme<'static>, sidebar_open: bool, side_open: bool) -> El {
        let dock = BottomDock::new("dock", el().key("dock-body")).height(DOCK).build(t);
        let shell = AppShell::new("shell")
            .sidebar(col().key("nav").role("navigation").label("Views").w_full().h_full())
            .sidebar_width(SIDEBAR)
            .sidebar_open(sidebar_open)
            .titlebar(el().key("bar").w_full().h(BAR))
            .main(el().key("page").w_full().h_full())
            .side(el().key("inspector").w_full().h_full().role("group").label("Inspector"))
            .side_width(SIDE)
            .side_open(side_open)
            .side_label("Details")
            .dock(dock);
        el().w(W).h(H).child(shell.build(t))
    }

    fn open(t: Theme<'static>) -> El {
        full(t, true, true)
    }

    fn near(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01)
    }

    #[test]
    fn layout_app_shell_stands_a_raised_panel_on_the_deep_ground() {
        for t in both() {
            let rt = mount(t, open);
            let (ground, panel) = (info(&rt, "shell"), info(&rt, "shell-panel"));
            assert_eq!(ground.fill, t.k.c.bg_deep, "dark: {}", t.dark());
            assert_eq!(ground.rect, [0.0, 0.0, W, H]);
            assert_eq!(panel.fill, t.k.c.bg_base);
            assert_eq!(panel.radius, RADIUS.xl);
            assert_eq!(panel.border_color, Some(t.p.border), "outlined by a hairline");
            assert!(panel.clips);
            assert_ne!(ground.fill, panel.fill, "the panel is lifted off the ground");
        }
    }

    #[test]
    fn layout_app_shell_panel_is_inset_from_the_window_and_flush_with_the_open_sidebar() {
        let rt = mount(both()[0], open);
        let panel = info(&rt, "shell-panel").rect;
        assert!(near(panel, [SIDEBAR, INSET, W - SIDEBAR - INSET, H - 2.0 * INSET]), "{panel:?}");
        assert_eq!(INSET, SPACE.sm);
        // No sidebar: the ground shows on its leading side too.
        let rt = mount(both()[0], |t| el().w(W).h(H).child(AppShell::new("shell").main(el().key("page")).build(t)));
        let panel = info(&rt, "shell-panel").rect;
        assert!(near(panel, [INSET, INSET, W - 2.0 * INSET, H - 2.0 * INSET]), "{panel:?}");
    }

    #[test]
    fn layout_app_shell_stacks_titlebar_main_side_and_dock_in_the_panel() {
        let t = both()[0];
        let rt = mount(t, open);
        let panel = info(&rt, "shell-panel").rect;
        let (bar, rule, body, main, side, dock) = (
            info(&rt, "shell-titlebar").rect,
            info(&rt, "shell-titlebar-rule").rect,
            info(&rt, "shell-body").rect,
            info(&rt, "shell-main").rect,
            info(&rt, "shell-side").rect,
            info(&rt, "dock").rect,
        );
        let (left, right, top, bottom) = (panel[0] + t.hair, panel[0] + panel[2] - t.hair, panel[1] + t.hair, panel[1] + panel[3] - t.hair);
        assert!(near(bar, [left, top, right - left, BAR + t.hair]), "the band fills the panel's top: {bar:?}");
        assert_eq!(rule[1], top + BAR, "a hairline under it");
        assert!((body[1] - (bar[1] + bar[3])).abs() < 0.01, "the body follows the band");
        assert!((dock[1] + dock[3] - bottom).abs() < 0.01, "the dock ends the panel: {dock:?}");
        assert!((body[1] + body[3] - dock[1]).abs() < 0.01, "and the body ends where it starts");
        assert_eq!(side[2], SIDE, "the side region at its width");
        assert!((side[0] + side[2] - right).abs() < 0.01, "at the panel's trailing edge");
        assert!((main[0] + main[2] - side[0]).abs() < 0.01, "the main region takes the rest");
        assert_eq!(dock[2], right - left, "the dock spans both regions");
    }

    #[test]
    fn layout_app_shell_regions_have_their_landmark_roles() {
        let rt = mount(both()[0], open);
        assert_eq!(info(&rt, "shell-titlebar").role, "banner");
        assert_eq!(info(&rt, "shell-main").role, "main");
        let side = info(&rt, "shell-side");
        assert_eq!((side.role, side.label.as_deref()), ("complementary", Some("Details")));
        assert!(a11y(&rt, "shell-main").is_some() && a11y(&rt, "shell-titlebar").is_some());
        assert_eq!(info(&rt, "nav").role, "navigation", "the sidebar's own landmark is kept");
        assert_eq!(info(&rt, "shell-sidebar").role, "none", "the slot adds none of its own");
        // An unnamed side region is a plain container.
        let rt = mount(both()[0], |t| el().w(W).h(H).child(AppShell::new("shell").side(el().key("s")).build(t)));
        assert_eq!(info(&rt, "shell-side").role, "none");
    }

    #[test]
    fn layout_app_shell_the_sidebar_sits_on_the_ground_at_its_width() {
        let rt = mount(both()[1], open);
        assert_eq!(info(&rt, "shell-sidebar").rect, [0.0, 0.0, SIDEBAR, H], "the full height, on the ground");
        assert_eq!(info(&rt, "shell-sidebar-content").rect[2], SIDEBAR);
        assert_eq!(info(&rt, "nav").rect[2], SIDEBAR);
        assert_eq!(SIDEBAR_WIDTH, 240.0);
    }

    #[test]
    fn layout_app_shell_closed_regions_are_flat_inert_and_hidden_from_assistive_technology() {
        let mut rt = mount(both()[0], |t| full(t, false, false));
        for _ in 0..120 {
            rt.frame(1.0 / 60.0);
        }
        let (sidebar, side) = (info(&rt, "shell-sidebar"), info(&rt, "shell-side"));
        assert_eq!((sidebar.rect[2], side.rect[2]), (0.0, 0.0));
        assert!(sidebar.inert && side.inert);
        assert!(a11y(&rt, "shell-sidebar").is_none() && a11y(&rt, "nav").is_none(), "the sidebar is hidden");
        assert!(a11y(&rt, "shell-side").is_none() && a11y(&rt, "inspector").is_none(), "and the side region");
        // The content keeps its width while it is gone, clipped.
        assert_eq!((info(&rt, "shell-sidebar-content").rect[2], info(&rt, "shell-side-content").rect[2]), (SIDEBAR, SIDE));
        // The panel's leading edge takes the inset.
        let panel = info(&rt, "shell-panel").rect;
        assert!(near(panel, [INSET, INSET, W - 2.0 * INSET, H - 2.0 * INSET]), "{panel:?}");
        assert!(a11y(&rt, "shell-main").is_some(), "the main region stays");
    }

    #[test]
    fn layout_app_shell_slots_are_all_optional() {
        let rt = mount(both()[0], |t| el().w(W).h(H).child(AppShell::new("bare").main(el().key("page").w_full().h_full()).build(t)));
        let keys: Vec<_> = rt.elements().into_iter().filter_map(|e| e.key).collect();
        for part in ["bare-sidebar", "bare-titlebar", "bare-titlebar-rule", "bare-side", "bare-side-rule"] {
            assert!(!keys.iter().any(|k| k == part), "{part} without its content");
        }
        assert_eq!(info(&rt, "page").rect[2], W - 2.0 * INSET - 2.0 * rt.state.t.hair, "the main region fills the panel");
    }
}
