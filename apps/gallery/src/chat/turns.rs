//! Turns.
//!
//! What sits under a turn: what it is doing while it runs, Copy once it is done, and the rhythm between parts.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "chat-turns",
        "Turns",
        "What sits under a turn: what it is doing while it runs, Copy once it is done, and the rhythm between parts.",
        Vec::new(),
    )
}
