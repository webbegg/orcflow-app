//! Buttons & links (writer A fills this page).

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "buttons",
        "Buttons & links",
        "The kit's buttons in every variant, groups and split buttons, links, disclosure arrows and labelled dividers.",
        vec![],
    )
}
