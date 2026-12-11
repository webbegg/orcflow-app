//! The titlebar row, where the platform keeps one (Windows; Linux under Rune's own frame):
//! `leading` at its start (the sidebar toggle, or the settings window's title), the caption
//! buttons at its end. Its gaps move the window.

use rune::{Cx, El};
use rune_kit::shell::WindowTitlebar;
use sleipnir_ui::palette::{Pal, kit};

use super::chrome::chrome;
use crate::App;

/// The row over `fill`, led by `leading` when there is one.
pub fn titlebar(p: &Pal, cx: &mut Cx<App>, leading: Option<El>, fill: rune::Color) -> Option<El> {
    let chrome = chrome();
    if chrome.row_h == 0.0 {
        return None;
    }
    let bar = WindowTitlebar::from_insets(cx.chrome_insets()).key("titlebar").height(chrome.row_h).leading_padding(10.0).fill(fill);
    let bar = match leading {
        Some(el) => bar.leading(el),
        None => bar,
    };
    Some(bar.build(kit(p)))
}
