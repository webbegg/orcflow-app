//! Lists.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "lists",
        "Lists",
        "Rows under their day headings, a source list whose selection is the focus, rows whose actions show on hover, and the bar over a selection.",
        vec![],
    )
}
