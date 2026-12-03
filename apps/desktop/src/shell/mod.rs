//! The window layout: titlebar row (where the platform keeps one), sidebar, and the raised
//! main panel.
//!
//! ```text
//! el "zoom"                         the app's zoom applies here
//!  └ row "window" fill bg_deep
//!     ├ sidebar                     slides closed, content clipped
//!     ├ col "main-content" grow
//!     │   └ col "panel" role=main   radius 10, bg_base, raised, inset 8
//!     ├ titlebar row (pinned top)   or the floating toggle on the sidebar header line
//!     └ sidebar-resize              8 pt drag edge, while open
//! ```

pub mod chrome;
pub mod keys;
pub mod palette;
pub mod sequence;
pub mod sidebar;
pub mod titlebar;
pub mod toast;

use orcflow_ui::palette::{Elevate as _, Pal, pal};
use rune::{Cx, El, col, el, row};

use crate::App;
use chrome::{caption_color, chrome, set_chrome};

pub const PANEL_RADIUS: f32 = 10.0;
const PANEL_INSET: f32 = 8.0;

pub fn view(s: &App, cx: &mut Cx<App>) -> El {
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
    cx.caption_color(caption_color(p.bg_deep));
    cx.foreground(p.text);
    set_chrome(cx.chrome_insets(), zoom);

    let mut layer = Vec::new();
    let shell = shell(s, p, cx, &mut layer);
    let overlays = s.kernel.overlay_dispatcher.render_all(s, cx);
    el().key("zoom").w_full().h_full().child(shell).children(layer).children(overlays)
}

fn shell(s: &App, p: &Pal, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let open = *s.sidebar_open;
    let w = *s.sidebar_w;
    let ch = chrome();
    let panel = col()
        .key("panel")
        .role("main")
        .grow(1.0)
        .ml(if open { 0.0 } else { PANEL_INSET })
        .mt(ch.top())
        .mr(PANEL_INSET)
        .mb(PANEL_INSET)
        .radius(PANEL_RADIUS)
        .fill(p.bg_base)
        .elevate(p.raised)
        .clip_soft(0.0)
        .motion(sidebar::SPRING)
        .children(crate::settings::is_open(s).then(|| crate::settings::screen(s, p, cx, layer)));
    let main = col().key("main-content").grow(1.0).min_w(0.0).h_full().child(panel);

    let mut window = row()
        .key("window")
        .role("window")
        .w_full()
        .h_full()
        .fill(p.bg_deep)
        .child(sidebar::sidebar(s, p))
        .child(main);
    match titlebar::titlebar(s, p, cx) {
        Some(bar) => window = window.child(el().key("titlebar-band").role("banner").absolute(0.0, 0.0).w_full().child(bar)),
        None => window = window.child(sidebar::floating_toggle(p, open, w)),
    }
    if open {
        window = window.child(sidebar::resize_handle(w));
    }
    window
}

#[cfg(test)]
mod overlay_tests;
#[cfg(test)]
mod tests;
