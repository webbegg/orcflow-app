//! Conversation.
//!
//! All of it together: write a message and the gallery answers.

use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(t, "chat-conversation", "Conversation", "All of it together: write a message and the gallery answers.", Vec::new())
}
