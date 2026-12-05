//! Menus & popovers.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(t, "menus", "Menus & popovers", "Menus, popovers, hover cards, tooltips, and sheets from an edge.", vec![])
}
