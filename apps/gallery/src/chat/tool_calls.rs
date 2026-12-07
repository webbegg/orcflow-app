//! Tool calls.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

/// The Tool calls page (a stub until its writer fills it).
pub fn page_view(_s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(t, "chat-tool-calls", "Tool calls", "A tool call's row and what it opens to, and a failed call's card.", Vec::new())
}
