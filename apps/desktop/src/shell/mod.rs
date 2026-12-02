//! The window layout: sidebar beside a main panel.

pub mod keys;

use rune::tok::{self, motion, type_};
use rune::{Cx, El, col, el, row, text};

use crate::App;

pub const SIDEBAR_W: f32 = 240.0;
const TOOLBAR_H: f32 = 40.0;

pub fn toggle_sidebar(s: &mut App) {
    *s.sidebar_open = !*s.sidebar_open;
}

pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = tok::theme(cx.system_dark());
    let w = if *s.sidebar_open { *s.sidebar_w } else { 0.0 };

    let sidebar = col()
        .key("sidebar")
        .role("navigation")
        .label("Sidebar")
        .w(w)
        .h_full()
        .clip_rounded(0.0)
        .fill(t.card)
        .motion(motion::SNAPPY)
        // Content keeps its full width and is clipped while the sidebar collapses.
        .child(
            col()
                .key("sidebar-content")
                .w(*s.sidebar_w)
                .h_full()
                .padding(12.0)
                .gap(8.0)
                .child(text("Orcflow").font(type_::TITLE).color(t.text)),
        );

    let toggle = el()
        .key("sidebar-toggle")
        .role("button")
        .label("Toggle sidebar")
        .focusable(true)
        .size(28.0, 28.0)
        .radius(6.0)
        .fill(t.control_off)
        .on_press(toggle_sidebar);

    let toolbar = row().key("toolbar").w_full().h(TOOLBAR_H).padding(6.0).gap(8.0).child(toggle);

    let main = col()
        .key("main")
        .role("main")
        .grow(1.0)
        .h_full()
        .fill(t.bg)
        .child(toolbar)
        .child(col().key("content").grow(1.0).w_full());

    row().w_full().h_full().fill(t.bg).child(sidebar).child(main)
}

#[cfg(test)]
mod tests;
