//! The titlebar row, where the platform keeps one (Windows; Linux under Rune's own frame):
//! the sidebar toggle at its start, the caption buttons at its end. Its gaps move the window.

use orcflow_ui::palette::{Pal, kit};
use rune::{Cx, El};
use rune_kit::shell::WindowTitlebar;

use super::chrome::chrome;
use super::sidebar::toggle_button;
use crate::App;

pub fn titlebar(s: &App, p: &Pal, cx: &mut Cx<App>) -> Option<El> {
    let chrome = chrome();
    if chrome.row_h == 0.0 {
        return None;
    }
    let bar = WindowTitlebar::from_insets(cx.chrome_insets())
        .key("titlebar")
        .height(chrome.row_h)
        .leading_padding(10.0)
        .fill(p.bg_deep)
        .leading(toggle_button(p, *s.sidebar_open));
    Some(bar.build(kit(p)))
}
