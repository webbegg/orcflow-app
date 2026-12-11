//! Timeline: the scroll of the conversation.
//!
//! Ported from opencode-rune's session-view `timeline/mod.rs` (MIT, see `NOTICE`): how it wires
//! `stick_bottom`, `scroll_anchor`, `on_at_bottom` and `on_far_from_bottom`. What it cut: the
//! transcript and its row projection, the session header and its stuck group headers, the
//! older-history loading, recall of a place across restarts, the composer lane and its fade, and
//! the virtual list (see below).
//!
//! ```ignore
//! Timeline::new("chat", rows)
//!     .label("Conversation")
//!     .following(state.follow.following())
//!     .empty(empty_state)
//!     .over(JumpToLatest::new("chat-jump").shown(state.follow.far()).on_press_tx(..).build(t))
//!     .on_event(|s: &mut App, ev| s.follow = follow::step(take(&mut s.follow), ev).0)
//!     .build(t)
//! ```
//!
//! - **The app's rows**: a `Vec<El>`, each keyed by the app. They stack in one column held to
//!   [`READING_W`] and centred, so a wide window does not stretch a line of text; the scroll
//!   itself spans the whole width, so the bar sits at the window's edge.
//! - **Following** ([`following`](Timeline::following), the app's [`Follow::following`](
//!   super::follow::Follow::following)): the viewport sticks to its end, so what lands shows.
//!   Not following, the rows above what shows keep their place (`scroll_anchor`) while rows
//!   are added below or grow.
//! - **Events** ([`on_event`](Timeline::on_event)): the scroll reports whether it shows its end
//!   ([`Event::AtEnd`]) and whether it stands more than a screen up, and at least [`FAR_MIN`]
//!   points ([`Event::Far`]). The app steps its [`Follow`](super::follow::Follow) with them. A
//!   row that opens and shuts holds itself where it shows from its own press handler
//!   ([`disclose`](super::follow::disclose)), not from these events.
//! - **Back to the end**: [`jump_to_end`] glides there (it jumps under Reduce Motion), and the
//!   viewport follows again once it lands.
//! - **Empty**: with no rows, the [`empty`](Timeline::empty) element is centred in the area.
//! - **Over**: [`over`](Timeline::over) lays an element (the jump button) centred over the
//!   bottom edge, [`OVER_LIFT`] above it. It takes no room and no presses outside itself.
//! - **Accessibility**: the scroll is a `region` named by [`label`](Timeline::label), with no
//!   Tab stop of its own (a click focuses it, then the scroll keys work); unlabelled it is a
//!   plain scroll. The rows carry their own names.
//!
//! Keyed `<key>` (the area), `<key>-scroll` (the viewport), `<key>-rows`, `<key>-empty` and
//! `<key>-over`.
//!
//! **A plain column, every row built.** The app hands over its rows already built, so a commit
//! builds the whole conversation. For a long one, [`VirtualTimeline`](super::VirtualTimeline)
//! is the same timeline with its rows built from the app's state, only those near the view.

use rune::{El, Tx};
use sleipnir_ui::foundations::{SPACE, Theme};

use super::follow::Event;
use super::frame::Frame;

#[cfg(doc)]
use crate::READING_W;

/// The least distance above the end, in points, that counts as far; past it, far is when the
/// view stands more than its own height (one screen) up.
pub const FAR_MIN: f32 = 400.0;
/// How far the over element's bottom edge stands above the timeline's.
pub const OVER_LIFT: f32 = SPACE.lg;

/// The key of the timeline `key`'s viewport.
pub fn scroll_key(key: &str) -> String {
    format!("{key}-scroll")
}

/// Glides the timeline keyed `key` to its end; the viewport follows its end again once it lands.
/// Under Reduce Motion it jumps. The app also sets its follow state to
/// [`Follow::Following`](super::follow::Follow::Following) in the same handler.
pub fn jump_to_end(tx: &mut Tx, key: &str) {
    tx.scroll_to_bottom(scroll_key(key));
}

/// `Timeline::new("chat", rows).following(true).label("Conversation").on_event(..).build(t)`.
pub struct Timeline {
    frame: Frame,
    rows: Vec<El>,
}

impl Timeline {
    pub fn new(key: impl Into<String>, rows: Vec<El>) -> Self {
        Self { frame: Frame::new(key.into()), rows }
    }

    /// Whether the viewport holds its end (the default). Off, the rows above what shows keep
    /// their place as rows are added.
    pub fn following(mut self, following: bool) -> Self {
        self.frame.following = following;
        self
    }

    /// The scroll's accessible name.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.frame.label = Some(label.into());
        self
    }

    /// What shows, centred, while there are no rows.
    pub fn empty(mut self, empty: El) -> Self {
        self.frame.empty = Some(empty);
        self
    }

    /// An element laid over the bottom edge, centred ([`JumpToLatest`](super::jump::JumpToLatest)).
    pub fn over(mut self, over: El) -> Self {
        self.frame.over = Some(over);
        self
    }

    /// What the scroll reports: whether it shows its end, and whether it stands far from it.
    /// Each is sent when it changes, never per frame; the app steps its follow state.
    ///
    /// Only those two: the handler has no `Tx`. A disclosure ([`Event::Disclosure`]) is the
    /// press handler of the row the app drew, which calls [`disclose`](super::follow::disclose)
    /// to step it and hold the row with `Tx::keep_on_screen`.
    pub fn on_event<S: 'static>(mut self, f: impl Fn(&mut S, Event) + 'static) -> Self {
        self.frame.on_event(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let empty = self.rows.is_empty();
        let rows = self.frame.rows().children(self.rows);
        self.frame.build(t, rows, empty)
    }
}

#[cfg(test)]
mod tests;
