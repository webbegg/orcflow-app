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
//! **A plain column, not `virtual_rows`.** Rune's `virtual_rows` builds each row from the app's
//! state on demand (`Fn(&S, usize) -> El`), which a stateless builder over a `Vec<El>` cannot
//! offer, and every row would still be built up front. A long conversation wants it: a follow-up
//! (an app-state-bound `VirtualTimeline` over the same follow machine).

use std::rc::Rc;

use orcflow_ui::foundations::{SPACE, Theme};
use orcflow_ui::scroller::{Bar, scroller};
use rune::{El, ScrollFade, Tx, col};

use super::follow::Event;

use crate::READING_W;
/// Room beside the rows when the window is narrower than [`READING_W`], and above and below.
const SIDE: f32 = SPACE.lg;
const PAD_Y: f32 = SPACE.lg;
/// The least distance above the end, in points, that counts as far; past it, far is when the
/// view stands more than its own height (one screen) up.
pub const FAR_MIN: f32 = 400.0;
/// How far the over element's bottom edge stands above the timeline's.
pub const OVER_LIFT: f32 = SPACE.lg;
/// How far an edge fades into rows running on past it.
const FADE: f32 = SPACE.lg;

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

type Watch = Box<dyn FnOnce(El) -> El>;

/// `Timeline::new("chat", rows).following(true).label("Conversation").on_event(..).build(t)`.
pub struct Timeline {
    key: String,
    rows: Vec<El>,
    following: bool,
    label: Option<String>,
    empty: Option<El>,
    over: Option<El>,
    watch: Option<Watch>,
}

impl Timeline {
    pub fn new(key: impl Into<String>, rows: Vec<El>) -> Self {
        Self { key: key.into(), rows, following: true, label: None, empty: None, over: None, watch: None }
    }

    /// Whether the viewport holds its end (the default). Off, the rows above what shows keep
    /// their place as rows are added.
    pub fn following(mut self, following: bool) -> Self {
        self.following = following;
        self
    }

    /// The scroll's accessible name.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// What shows, centred, while there are no rows.
    pub fn empty(mut self, empty: El) -> Self {
        self.empty = Some(empty);
        self
    }

    /// An element laid over the bottom edge, centred ([`JumpToLatest`](super::jump::JumpToLatest)).
    pub fn over(mut self, over: El) -> Self {
        self.over = Some(over);
        self
    }

    /// What the scroll reports: whether it shows its end, and whether it stands far from it.
    /// Each is sent when it changes, never per frame; the app steps its follow state.
    ///
    /// Only those two: the handler has no `Tx`. A disclosure ([`Event::Disclosure`]) is the
    /// press handler of the row the app drew, which calls [`disclose`](super::follow::disclose)
    /// to step it and hold the row with `Tx::keep_on_screen`.
    pub fn on_event<S: 'static>(mut self, f: impl Fn(&mut S, Event) + 'static) -> Self {
        let f = Rc::new(f);
        let at_end = f.clone();
        self.watch = Some(Box::new(move |viewport| {
            viewport
                .on_at_bottom(move |s: &mut S, at| at_end(s, Event::AtEnd(at)))
                .on_far_from_bottom(FAR_MIN, move |s: &mut S, far| f(s, Event::Far(far)))
        }));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let body = match (self.rows.is_empty(), self.empty) {
            (true, Some(empty)) => col().key(format!("{key}-empty")).grow(1.0).shrink().w_full().center().child(empty),
            _ => {
                let rows = col().key(format!("{key}-rows")).w_full().max_w(READING_W).px(SIDE).py(PAD_Y).children(self.rows);
                let mut viewport =
                    col().grow(1.0).shrink().w_full().items_center().scroll_fade(ScrollFade::strength(FADE)).scroll_margin(FADE).scroll_anchor();
                if let Some(label) = self.label {
                    viewport = viewport.role("region").label(label).focusable(true).tab_index(-1).no_focus_ring();
                }
                if let Some(watch) = self.watch {
                    viewport = watch(viewport);
                }
                let mut scroll = scroller(scroll_key(&key)).bar(Bar::ScrollView);
                if self.following {
                    scroll = scroll.stick_bottom();
                }

                scroll.build::<()>(t.p, viewport, rows)
            }
        };
        let over = self.over.map(|over| col().key(format!("{key}-over")).pin(Some(0.0), None, Some(0.0), Some(OVER_LIFT)).items_center().child(over));
        col().key(key).grow(1.0).shrink().w_full().child(body).children(over)
    }
}

#[cfg(test)]
mod tests;
