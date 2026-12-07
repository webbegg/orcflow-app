//! Words.
//!
//! A status word that rises into place and a word that glides to a new one.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(t, "words", "Words", "A word that changes in place: the old one leaves before the new one arrives.", Vec::new())
}
