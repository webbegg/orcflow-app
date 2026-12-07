//! Flights.
//!
//! An element that flies between two places, and the enter and exit presets.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(t, "flights", "Flights", "One element, two places: it flies between them instead of vanishing and reappearing.", Vec::new())
}
