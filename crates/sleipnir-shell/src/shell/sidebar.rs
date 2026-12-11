//! The sidebar: a fixed-width column that slides closed, its drag-to-resize edge, and the toggle.

use rune::{El, Spring, Tx, col, el, icon, row, text};
use rune_theme_opencode::icons as ic;
use sleipnir_i18n::t;
use sleipnir_ui::focus::FocusExt as _;
use sleipnir_ui::foundations::Theme;
use sleipnir_ui::layout::resize::ResizeHandle;
use sleipnir_ui::navigation::nav_item::NavItem;
use sleipnir_ui::navigation::sidebar_nav::{NavSection, SidebarNav};
use sleipnir_ui::palette::Pal;
use sleipnir_ui::scroller::{Bar, scroller};
use sleipnir_ui::style::{INSTANT, UI_MED};

use super::chrome::chrome;
use crate::App;

pub const SIDEBAR_W: f32 = 240.0;
pub const SIDEBAR_MIN: f32 = 136.0;
pub const SIDEBAR_MAX: f32 = 640.0;
/// The sidebar header's line, where the traffic lights and the toggle sit (no titlebar row).
pub const HEADER_H: f32 = 48.0;
const INSET_END: f32 = 8.0;
pub const SPRING: Spring = Spring::new(0.3, 0.0);

/// The sidebar edge's drag: the library's resize machine ([`sleipnir_ui::layout::resize`]).
pub use sleipnir_ui::layout::resize::{Resize, ResizeEvent};

/// One step of the resize gesture; returns the new width when it changes. Widths clamp to
/// `SIDEBAR_MIN..=SIDEBAR_MAX`; a cancel restores the width the drag started from.
pub fn resize_step(state: &mut Resize, event: ResizeEvent) -> Option<f32> {
    state.step(event, SIDEBAR_MIN..=SIDEBAR_MAX)
}

/// The sidebar: its width animates to 0 when closed, while the content keeps its width and
/// is clipped, so nothing reflows mid-slide.
pub fn sidebar(s: &App, p: &Pal) -> El {
    let open = *s.sidebar_open;
    let w = *s.sidebar_w;
    let header = chrome().sidebar_header().then(|| {
        // Room for the traffic lights, then the toggle at the trailing end; the line drags the window.
        row().key("sidebar-header").w_full().h(HEADER_H).window_drag()
    });
    // The list scrolls when there are more views than the window is tall.
    let body = col()
        .key("sidebar-body")
        .w_full()
        .padding(8.0)
        .gap(2.0)
        .child(text(s.def.name()).font(UI_MED).color(p.text).ml(8.0).h(28.0))
        .children(views(s, p));
    let body = scroller("sidebar-scroll").bar(Bar::ScrollView).build::<App>(p, col().w_full().grow(1.0).min_h(0.0), body);
    let content = col().key("sidebar-content").w(w).h_full().pt(if header.is_some() { 0.0 } else { chrome().top() }).children(header).child(body);
    let aside = col()
        .key("sidebar")
        .role("navigation")
        .label(t!("shell.sidebar"))
        .w(if open { w } else { 0.0 })
        .h_full()
        .clip_rounded(0.0)
        .motion(SPRING)
        .child(content);
    if open { aside } else { aside.inert().a11y_hidden() }
}

/// The app's main views, one row each (`sidebar-view-<id>`), the open one selected and scrolled
/// into sight however it was opened; a row opens its view. A run of views in a group sits
/// under the group's folding heading (`sidebar-group-<id>`); the views before the first group
/// are the section `sidebar-views`, any between groups `sidebar-views-<n>`. None without views.
fn views(s: &App, p: &Pal) -> Option<El> {
    let views = s.def.views;
    if views.is_empty() {
        return None;
    }
    let open = *s.view;
    let row_of = |v: &'static crate::View| {
        let id = v.id;
        NavItem::new(format!("sidebar-view-{id}"), (v.title)())
            .selected(open == Some(id) && !crate::windows::over_panel(s))
            .on_select(move |s: &mut App, _: &mut Tx| crate::views::open(s, id))
    };
    let mut nav = SidebarNav::new("sidebar-nav");
    let mut plain = 0;
    for run in views.chunk_by(|a, b| a.group.map(|g| g.id) == b.group.map(|g| g.id)) {
        let rows = run.iter().map(row_of);
        let section = match run.first().and_then(|v| v.group) {
            Some(group) => {
                let id = group.id;
                NavSection::new(format!("sidebar-group-{id}"))
                    .heading((group.title)())
                    .collapsible(!s.sidebar_folded.contains(&id), move |s: &mut App, _: &mut Tx| crate::views::toggle_group(s, id))
                    .items(rows)
            }
            None => {
                plain += 1;
                let key = if plain == 1 { "sidebar-views".to_owned() } else { format!("sidebar-views-{plain}") };
                NavSection::new(key).items(rows)
            }
        };
        nav = nav.section(section);
    }
    Some(nav.reveal(true).build(Theme::new(p, 1.0)))
}

/// The 8 pt draggable edge right of the sidebar, invisible at rest, below the titlebar row; a
/// double-click puts the sidebar back to its default width.
pub fn resize_handle(p: &Pal, w: f32) -> El {
    ResizeHandle::new("sidebar-resize", w)
        .range(SIDEBAR_MIN, SIDEBAR_MAX)
        .default_width(SIDEBAR_W)
        .inset_start(chrome().row_h)
        .width(w)
        .state(|s: &mut App| (&mut s.sidebar_drag, &mut *s.sidebar_w))
        .build(Theme::new(p, 1.0))
}

/// The toggle: the open glyph or the closed one, cross-fading.
pub fn toggle_button(p: &Pal, open: bool) -> El {
    el().key("sidebar-toggle")
        .role("button")
        .label(t!("shell.sidebar.toggle"))
        .help(t!("shell.sidebar.toggle"))
        .size(28.0, 28.0)
        .radius(6.0)
        .focusable(true)
        .focus_inset(p)
        .hover(p.hover)
        .press(p.pressed)
        .hover_motion(INSTANT, INSTANT)
        .on_press(|s: &mut App| s.toggle_sidebar())
        .child(icon(&ic::LAYOUT_LEFT_FULL, 16.0).color(p.icon_muted).absolute(6.0, 6.0).opacity(if open { 1.0 } else { 0.0 }).opacity_motion(SPRING))
        .child(icon(&ic::LAYOUT_LEFT, 16.0).color(p.icon_muted).absolute(6.0, 6.0).opacity(if open { 0.0 } else { 1.0 }).opacity_motion(SPRING))
}

/// Without a titlebar row the toggle floats on the sidebar header line: at the open sidebar's
/// trailing edge, or past the traffic lights while it is closed, riding the sidebar's spring.
pub fn floating_toggle(p: &Pal, open: bool, w: f32) -> El {
    let lights = chrome().lights_end;
    let x = if open { w - INSET_END - 28.0 } else { lights.max(8.0) + 8.0 };
    toggle_button(p, open).absolute(x, (HEADER_H - 28.0) / 2.0).motion(SPRING)
}
