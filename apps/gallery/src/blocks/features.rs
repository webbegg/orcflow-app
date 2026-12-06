//! Feature store.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "features",
        "Feature store",
        "Features to turn on: a filter bar, cards with their switches in folding groups, and the opt-in screen of one that is off.",
        vec![],
    )
}
