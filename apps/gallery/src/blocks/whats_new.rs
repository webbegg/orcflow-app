//! What's new & states.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "whats-new",
        "What's new & states",
        "A feed of dated changes grouped by day, and the pages that say a place is empty, unavailable or failed.",
        vec![],
    )
}
