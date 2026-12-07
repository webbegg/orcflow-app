//! Timeline.
//!
//! A conversation that follows its end while you are there, holds still while you read further up, and offers a way back.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "chat-timeline",
        "Timeline",
        "A conversation that follows its end while you are there, holds still while you read further up, and offers a way back.",
        Vec::new(),
    )
}
