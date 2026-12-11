//! RepeatBadge: the `×N` that says a call ran again and again.
//!
//! Ported from opencode-rune's session-view `tools/codemode.rs` (`repeat_badge`; MIT, Copyright
//! (c) 2026 Anomaly; see `NOTICE`), without its Code Mode: the badge takes the count.
//!
//! ```ignore
//! RepeatBadge::new("read-3-repeat", 12).build(t)
//! ```
//!
//! A small chip of tabular digits on `layer_02` with a hairline edge. One accessible name: a
//! `status` reading "Repeated 12 times"; the chip's own `×12` is hidden from the tree.
//! Keyed `<key>`; its words `<key>-text`. [`ToolCall`](super::ToolCall) and
//! [`ToolError`](super::ToolError) draw one, keyed `<key>-repeat`, for a count over one.

use rune::{El, row, text};
use sleipnir_i18n::t;
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};

/// The badge's height.
pub const BADGE_H: f32 = 16.0;
/// The room between the badge's edge and its digits.
const BADGE_PX: f32 = SPACE.xs;

/// The badge's words for `n` repeats: `×12`.
pub fn repeat_text(n: u32) -> String {
    format!("×{n}")
}

/// `RepeatBadge::new("read-repeat", 12).build(t)`.
pub struct RepeatBadge {
    key: String,
    count: u32,
}

impl RepeatBadge {
    /// A badge keyed `key` for a call made `count` times.
    pub fn new(key: impl Into<String>, count: u32) -> Self {
        Self { key: key.into(), count }
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let font = t.tabular(t.font(TextRole::Group));
        row()
            .key(key.clone())
            .role("status")
            .label(t!("chat.tool.repeat", n = self.count))
            .h(BADGE_H)
            .px(BADGE_PX)
            .center()
            .radius(RADIUS.xs)
            .fill(t.k.c.layer_02)
            .border(t.hair, t.border())
            .child(text(repeat_text(self.count)).key(format!("{key}-text")).font(font).color(t.muted()).a11y_hidden())
    }
}

#[cfg(test)]
mod tests;
