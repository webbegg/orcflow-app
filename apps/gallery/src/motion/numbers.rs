//! Numbers & timers.
//!
//! A number that rolls to a new value and a timer that ticks in place.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "numbers",
        "Numbers & timers",
        "Digits that change without a jump: a count rolls to its new value, a timer ticks without a rebuild.",
        Vec::new(),
    )
}
