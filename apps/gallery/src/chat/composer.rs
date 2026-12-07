//! Composer.
//!
//! Where the user writes: it grows with the text, sends on Enter and becomes Stop while a reply runs.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "chat-composer",
        "Composer",
        "Where the user writes: it grows with the text, sends on Enter and becomes Stop while a reply runs.",
        Vec::new(),
    )
}
