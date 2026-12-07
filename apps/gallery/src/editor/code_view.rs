//! Code view.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

/// The Code view page (a stub until its writer fills it).
pub fn page_view(_s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(t, "editor-code-view", "Code view", "A file to read: numbered lines, coloured code, a selection of lines.", Vec::new())
}
