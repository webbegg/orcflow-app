//! The window layout: titlebar row (where the platform keeps one), sidebar, and the raised
//! main panel.
//!
//! ```text
//! el "zoom"                         the app's zoom applies here
//!  └ row "window" fill bg_deep
//!     ├ drag-inset (pinned top)     the inset above the panel, beneath the rest; moves the window
//!     ├ sidebar                     slides closed, content clipped
//!     ├ col "main-content" grow
//!     │   └ col "panel" role=main   radius 10, bg_base, raised, inset 8: settings, else the open view
//!     ├ titlebar row (pinned top)   or the floating toggle on the sidebar header line
//!     └ sidebar-resize              8 pt drag edge, while open
//! ```
//!
//! A window whose layout is `"settings"` has the settings screen in place of all that:
//!
//! ```text
//! el "zoom"
//!  └ col "window" fill bg_base
//!     ├ settings-header             macOS: the traffic lights' line, the window's title centred; drags the window
//!     ├ settings                    the rail and the page, below the chrome
//!     └ titlebar row (pinned top)   the window's title in place of the sidebar toggle
//! ```

pub mod chrome;
pub mod keys;
pub mod palette;
pub mod sequence;
pub mod sidebar;
pub mod titlebar;
pub mod toast;

use rune::{Cx, El, col, el, row, text};
use sleipnir_ui::palette::{Elevate as _, Pal, pal};
use sleipnir_ui::style::UI_MED;

use crate::App;
use crate::config::Layout;
use chrome::{caption_ink, chrome, set_chrome};

pub const PANEL_RADIUS: f32 = 10.0;
const PANEL_INSET: f32 = 8.0;
/// From the window's edges, for what floats over it: the toasts, the key hints.
pub const FLOAT_INSET: f32 = 20.0;

/// A full-window layer, inset from the edges, that puts its child at `at`. A top corner starts
/// below the titlebar, clear of the window's controls.
pub fn floating_layer(key: &'static str, at: sleipnir_settings::Corner, zoom: f32) -> El {
    use sleipnir_settings::Corner;
    let layer = col().key(key).absolute(0.0, 0.0).w_full().h_full().padding(FLOAT_INSET);
    let layer = match at {
        // The layer is drawn zoomed; the titlebar holds its height when zoomed out.
        Corner::TopLeft | Corner::TopRight => layer.justify_start().pt(chrome::titlebar_height(zoom) / zoom),
        _ => layer.justify_end(),
    };
    match at {
        Corner::BottomLeft | Corner::TopLeft => layer.items_start(),
        Corner::BottomCenter => layer.items_center(),
        Corner::BottomRight | Corner::TopRight => layer.items_end(),
    }
}

/// The main window: its layout, and the palette and toasts while it is in front.
pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    let layout = s.def.window().layout;
    window(s, cx, layout)
}

/// The settings window beside the main one ([`crate::windows`]): the `"settings"` layout.
pub fn settings_view(s: &App, cx: &mut Cx<App>) -> El {
    window(s, cx, Layout::Settings)
}

fn window(s: &App, cx: &mut Cx<App>, layout: Layout) -> El {
    let zoom = s.zoom();
    cx.zoom(zoom);
    let reduce = s.settings.reduce_motion.resolve(cx.system_reduced_motion());
    cx.reduced_motion(reduce);
    crate::settings::sync_theme(s);
    let p = pal(crate::settings::dark(s, cx));
    if cfg!(target_os = "macos") {
        cx.set_titlebar(chrome::mac_titlebar(zoom));
    } else {
        cx.titlebar_height(chrome::titlebar_height(zoom));
    }
    cx.caption_color(caption_ink(p));
    cx.foreground(p.text);
    set_chrome(cx.chrome_insets(), zoom);

    let mut layer = Vec::new();
    let shell = match layout {
        Layout::Shell => shell(s, p, cx, &mut layer),
        Layout::Settings => settings_window(s, p, cx, &mut layer),
    };
    // Two windows share the palette and the toasts: the one in front shows them.
    let overlays = if *s.front == layout { s.kernel.overlay_dispatcher.render_all(s, cx) } else { Vec::new() };
    el().key("zoom").w_full().h_full().child(shell).children(layer).children(overlays)
}

/// Whether the main window has a sidebar: its layout is `"shell"`.
pub fn has_sidebar(s: &App) -> bool {
    s.def.window().layout == Layout::Shell
}

/// Settings while open over the panel, else the app's open view, else nothing.
fn panel_content(s: &App, p: &Pal, cx: &mut Cx<App>, layer: &mut Vec<El>) -> Option<El> {
    if crate::windows::over_panel(s) {
        return Some(crate::settings::screen(s, p, cx, layer));
    }
    crate::views::current(s).map(|v| (v.render)(s, p, cx, layer))
}

fn shell(s: &App, p: &Pal, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let open = *s.sidebar_open;
    let w = *s.sidebar_w;
    let ch = chrome();
    let panel = col()
        .key("panel")
        .role("main")
        .grow(1.0)
        // Never taller than the room left: a long page scrolls inside it.
        .min_h(0.0)
        .ml(if open { 0.0 } else { PANEL_INSET })
        .mt(ch.top())
        .mr(PANEL_INSET)
        .mb(PANEL_INSET)
        .radius(PANEL_RADIUS)
        .fill(p.bg_base)
        .elevate(p.raised)
        .clip_soft(0.0)
        .motion(sidebar::SPRING)
        .children(panel_content(s, p, cx, layer));
    let main = col().key("main-content").grow(1.0).min_w(0.0).h_full().child(panel);

    let mut window =
        row().key("window").role("window").w_full().h_full().fill(p.bg_deep).child(drag_inset(&ch)).child(sidebar::sidebar(s, p)).child(main);
    match titlebar::titlebar(p, cx, Some(sidebar::toggle_button(p, open)), p.bg_deep) {
        Some(bar) => window = window.child(el().key("titlebar-band").role("banner").absolute(0.0, 0.0).w_full().child(bar)),
        None => window = window.child(sidebar::floating_toggle(p, open, w)),
    }
    if open {
        window = window.child(sidebar::resize_handle(p, w));
    }
    window
}

/// The settings window's title, as its titlebar shows it: its `title` in the app's config.
fn window_title(s: &App, p: &Pal) -> Option<El> {
    let title = s.def.config.get().settings_window()?.title.clone();
    Some(text(title).key("settings-window-title").font(UI_MED).color(p.muted).truncate())
}

/// The empty inset above the sidebar and panel, up to the caption buttons: it moves the window,
/// as a titlebar does. On macOS only `.window_drag()` regions do (`LAUNCH_CHROME`), and with the
/// sidebar closed (its header line with it) this is the one left. It lies beneath everything
/// else in the window, so nothing the sidebar or panel puts there loses a press to it. Under a
/// titlebar row the row covers it and drags itself; the panel's 1 pt outline below still moves
/// the window.
fn drag_inset(ch: &chrome::WindowChrome) -> El {
    el().key("drag-inset").pin(Some(0.0), Some(0.0), Some(ch.caption_w), None).h(ch.top()).window_drag().a11y_hidden()
}

/// The `"settings"` layout: the settings screen fills the window, below its chrome.
fn settings_window(s: &App, p: &Pal, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let ch = chrome();
    let bar = titlebar::titlebar(p, cx, window_title(s, p), p.bg_base);
    // macOS keeps no row: the traffic lights get a line of their own, which moves the window,
    // with the window's title centred, kept as clear of the lights on the other side.
    let header = (bar.is_none() && ch.lights_end > 0.0).then(|| {
        let line = row().key("settings-header").w_full().h(sidebar::HEADER_H).px(ch.lights_end + 8.0).center().window_drag();
        line.children(window_title(s, p))
    });
    let top = if header.is_some() { 0.0 } else { ch.top() };
    let body = col().key("settings-body").w_full().grow(1.0).min_h(0.0).mt(top).child(crate::settings::screen(s, p, cx, layer));
    let window = col().key("window").role("window").w_full().h_full().fill(p.bg_base).children(header).child(body);
    match bar {
        Some(bar) => window.child(el().key("titlebar-band").role("banner").absolute(0.0, 0.0).w_full().child(bar)),
        None => window,
    }
}

#[cfg(test)]
mod notify_route_tests;
#[cfg(test)]
mod overlay_tests;
#[cfg(test)]
mod tests;
