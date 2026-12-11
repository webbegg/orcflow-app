//! What a view shows in place of code: while the file loads, when it is not text, when it is not
//! there and when reading it failed. One quiet line, centred in the view's ground; the failed
//! one carries its reason.
//!
//! Ported from opencode-rune's `opencode-code-view` (`non_text_view`, MIT, see `NOTICE`), which
//! drew a failed read as a headline over a detail; here it is the one line, the app's `what` and
//! `why` read as a sentence.

use rune::{Align, El, col, text};
use sleipnir_i18n::t;
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};

use crate::doc::{CodeDoc, Content};
use crate::look::CodeLook;

/// The widest the line gets before it wraps (and centres), so a long reason stays a line you can read.
pub const LINE_MAX_W: f32 = 448.0;

/// What the view says of a doc that holds no text: `None` when it holds one.
pub fn message(doc: &CodeDoc) -> Option<String> {
    Some(match doc.content() {
        Content::Text => return None,
        Content::Loading => t!("editor.view.loading").to_owned(),
        Content::Binary { size } => t!("editor.view.binary", size = size),
        Content::Missing => t!("editor.view.missing", name = doc.name()),
        Content::Failed { what, why } => failed(what, why),
    })
}

/// `what` and `why` as one sentence: `"Could not read main.rs: Permission denied"`; either alone
/// when the other is empty.
pub fn failed(what: &str, why: &str) -> String {
    match (what.trim(), why.trim()) {
        (what, "") => what.to_owned(),
        ("", why) => why.to_owned(),
        (what, why) => format!("{what}: {why}"),
    }
}

/// The view of a doc that holds no text, keyed `key` (its line `<key>-message`), or `None` when
/// it holds one.
pub fn build(t: Theme, look: &CodeLook, key: &str, doc: &CodeDoc) -> Option<El> {
    let message = message(doc)?;
    let line = text(message)
        .key(format!("{key}-message"))
        .font(t.font(TextRole::Description))
        .color(look.muted)
        .wrap()
        .max_w(LINE_MAX_W)
        .align(Align::Center);
    Some(col().key(key.to_owned()).role("status").w_full().grow(1.0).min_h(0.0).fill(look.ground).center().px(SPACE.xl).child(line))
}

#[cfg(test)]
mod tests;
