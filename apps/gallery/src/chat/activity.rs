//! Activity.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

/// The Activity page (a stub until its writer fills it).
pub fn page_view(_s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(t, "chat-activity", "Activity", "A turn's steps folded into one line that says what was done.", Vec::new())
}
