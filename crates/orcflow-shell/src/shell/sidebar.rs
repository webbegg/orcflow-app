//! The sidebar: a fixed-width column that slides closed, its drag-to-resize edge, and the toggle.

use orcflow_i18n::t;
use orcflow_ui::focus::FocusExt as _;
use orcflow_ui::palette::Pal;
use orcflow_ui::scroller::{Bar, scroller};
use orcflow_ui::style::{HOVER_FADE, INSTANT, UI, UI_MED};
use rune::{Color, Cursor, Drag, El, Phase, Spring, Tx, col, el, icon, row, text};
use rune_theme_opencode::icons as ic;

use super::chrome::chrome;
use crate::App;

pub const SIDEBAR_W: f32 = 240.0;
pub const SIDEBAR_MIN: f32 = 136.0;
pub const SIDEBAR_MAX: f32 = 640.0;
/// The sidebar header's line, where the traffic lights and the toggle sit (no titlebar row).
pub const HEADER_H: f32 = 48.0;
/// Room past the sidebar's edge for the resize handle.
const GAP_ROOM: f32 = 8.0;
const INSET_END: f32 = 8.0;
pub const SPRING: Spring = Spring::new(0.3, 0.0);

/// The sidebar edge's drag: idle, pressed at a width, or dragging from that width.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Resize {
    #[default]
    Idle,
    Pressed(f32),
    Dragging(f32),
}

pub enum ResizeEvent {
    Press(f32),
    Move(f32),
    Release,
    Cancel,
}

/// One step of the resize gesture; returns the new width when it changes. Widths clamp to
/// `SIDEBAR_MIN..=SIDEBAR_MAX`; a cancel restores the width the drag started from.
pub fn resize_step(state: &mut Resize, event: ResizeEvent) -> Option<f32> {
    match (*state, event) {
        (Resize::Idle, ResizeEvent::Press(w)) => *state = Resize::Pressed(w),
        (Resize::Pressed(from) | Resize::Dragging(from), ResizeEvent::Move(dx)) if dx != 0.0 || matches!(*state, Resize::Dragging(_)) => {
            *state = Resize::Dragging(from);
            return Some((from + dx).clamp(SIDEBAR_MIN, SIDEBAR_MAX));
        }
        (Resize::Dragging(from), ResizeEvent::Cancel) => {
            *state = Resize::Idle;
            return Some(from);
        }
        (_, ResizeEvent::Cancel | ResizeEvent::Release) => *state = Resize::Idle,
        _ => {}
    }
    None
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

/// The app's main views, one row each (`sidebar-view-<id>`), the open one selected; a row opens
/// its view. None without views.
fn views(s: &App, p: &Pal) -> Option<El> {
    let views = s.def.views;
    if views.is_empty() {
        return None;
    }
    let open = *s.view;
    let row_of = |v: &'static crate::View| {
        let on = open == Some(v.id) && !crate::windows::over_panel(s);
        let id = v.id;
        row()
            .key(format!("sidebar-view-{id}"))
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
            .on_press_tx(move |s: &mut App, tx: &mut Tx| {
                tx.instant();
                crate::views::open(s, id);
            })
            .child(text((v.title)()).font(UI).color(if on { p.text } else { p.muted }).truncate())
    };
    Some(col().key("sidebar-views").role("tablist").focus_group().gap(2.0).children(views.iter().map(row_of)))
}

/// The 8 pt draggable edge right of the sidebar, invisible at rest.
pub fn resize_handle(w: f32) -> El {
    el().key("sidebar-resize").absolute(w - GAP_ROOM / 2.0, chrome().row_h).w(GAP_ROOM).h_full().cursor(Cursor::ResizeColumn).on_drag(
        |s: &mut App, d: &mut Drag, tx: &mut Tx| {
            tx.instant();
            let event = match d.phase {
                Phase::Down => ResizeEvent::Press(*s.sidebar_w),
                Phase::Move => {
                    let rtl = orcflow_i18n::direction() == orcflow_i18n::Direction::Rtl;
                    ResizeEvent::Move(if rtl { -d.dx } else { d.dx })
                }
                Phase::Up if d.cancelled() => ResizeEvent::Cancel,
                Phase::Up => ResizeEvent::Release,
            };
            if let Some(width) = resize_step(&mut s.sidebar_drag, event) {
                *s.sidebar_w = width;
            }
        },
    )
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
