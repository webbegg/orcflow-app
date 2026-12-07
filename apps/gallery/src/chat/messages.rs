//! Messages.
//!
//! The user speaks in bubbles at the end of the line; the assistant replies in prose across the column.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "chat-messages",
        "Messages",
        "The user speaks in bubbles at the end of the line; the assistant replies in prose across the column.",
        Vec::new(),
    )
}
