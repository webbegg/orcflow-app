//! Whether a timeline follows its end: a pure machine the app steps.
//!
//! Ported from opencode-rune's session-view `follow.rs` (MIT, see `NOTICE`), with the
//! desktop client's references taken out.
//!
//! - **`Following`**: the newest row holds at the bottom of the view; the timeline's
//!   `stick_bottom` keeps it there.
//! - **`Detached`**: the reader scrolled up; the rows above what shows keep their place.
//! - **`Anchored`**: a pressed disclosure asked the timeline to hold one element where it shows
//!   across its commit (`Tx::keep_on_screen`), so a revealed tool call does not jump away.
//!
//! Off the end, `far` is whether the view stands more than a screen up, which is where the jump
//! button shows ([`Follow::far`]); following, it can't.
//!
//! The timeline reports whether it shows its end ([`Event::AtEnd`]) and whether it stands far
//! up ([`Event::Far`]) through [`Timeline::on_event`](super::scroll::Timeline::on_event); the
//! app keeps the [`Follow`] and calls [`step`] on each:
//!
//! ```ignore
//! Timeline::new("chat", rows)
//!     .following(state.follow.following())
//!     .on_event(|s: &mut App, ev| s.follow = follow::step(std::mem::take(&mut s.follow), ev).0)
//! ```
//!
//! A disclosure is not the timeline's to report: it is a press on a row the app drew, and only
//! that handler has the `Tx` the hold needs (the timeline's `on_event` has none). So the row's
//! own press handler calls [`disclose`], which steps [`Event::Disclosure`] and applies the
//! [`Effect::Keep`] with `Tx::keep_on_screen`, in the same transaction as the change that opens
//! or shuts the row:
//!
//! ```ignore
//! header.on_press_tx(|s: &mut App, tx: &mut Tx| {
//!     s.open = !s.open;
//!     follow::disclose(tx, &mut s.follow, s.open, "call-3", "call-3-header");
//! })
//! ```
//!
//! Nothing in P7a draws a disclosure (tool-call rows are P7b's); the path is here, and tested
//! with a real timeline, for them and for an app's own.

use rune::Tx;

/// Where a timeline holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Follow {
    /// On its end: what lands shows. A timeline starts here.
    #[default]
    Following,
    /// Scrolled up; `far` is whether more than a screen up.
    Detached { far: bool },
    /// Holding one element where it shows; `key` is that element, `far` as in `Detached`.
    Anchored { key: String, far: bool },
}

/// What the timeline or the app reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event<'a> {
    /// The viewport shows its end, or stopped showing it.
    AtEnd(bool),
    /// The viewport stands more than a screen up from its end, or came back within one.
    Far(bool),
    /// A disclosure opens (`opening`) or shuts: `row` is the opened row and `header` the pressed
    /// header, both keys.
    Disclosure { opening: bool, row: &'a str, header: &'a str },
}

/// What the app does after a step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Hold this element where it shows across the commit (`Tx::keep_on_screen`).
    Keep(String),
}

impl Follow {
    /// Whether the timeline follows its end.
    pub fn following(&self) -> bool {
        matches!(self, Follow::Following)
    }

    /// Whether the jump button shows: off the end and more than a screen up.
    pub fn far(&self) -> bool {
        matches!(self, Follow::Detached { far: true } | Follow::Anchored { far: true, .. })
    }
}

/// One transition.
///
/// - Arriving at the end follows it again, whatever held; leaving it detaches. Standing far up
///   is off the end, whichever of the two reports lands first.
/// - A disclosure while following holds nothing: the end holds, so what opens grows up past the
///   pressed row and what shuts lets the rows above come down.
/// - A disclosure while detached or anchored holds what a reader expects to stay still: on
///   opening, the opened row keeps its top; on shutting, the pressed header does.
pub fn step(state: Follow, event: Event) -> (Follow, Option<Effect>) {
    match (state, event) {
        (_, Event::AtEnd(true)) => (Follow::Following, None),
        (Follow::Following, Event::AtEnd(false)) => (Follow::Detached { far: false }, None),
        (state, Event::AtEnd(false)) => (state, None),
        (Follow::Following, Event::Far(false)) => (Follow::Following, None),
        (Follow::Following, Event::Far(true)) => (Follow::Detached { far: true }, None),
        (Follow::Detached { .. }, Event::Far(far)) => (Follow::Detached { far }, None),
        (Follow::Anchored { key, .. }, Event::Far(far)) => (Follow::Anchored { key, far }, None),
        (Follow::Following, Event::Disclosure { .. }) => (Follow::Following, None),
        (state, Event::Disclosure { opening, row, header }) => {
            let key = if opening { row } else { header }.to_owned();
            (Follow::Anchored { key: key.clone(), far: state.far() }, Some(Effect::Keep(key)))
        }
    }
}

/// Applies what a step asked for in the transaction of the handler that caused it.
pub fn apply(tx: &mut Tx, effect: Option<Effect>) {
    if let Some(Effect::Keep(key)) = effect {
        tx.keep_on_screen(key);
    }
}

/// A disclosure's press handler's one call: steps [`Event::Disclosure`] on `follow` and holds
/// what the step says (`row` when `opening`, else `header`) where it shows across the commit.
/// Following, it holds nothing. Call it in the handler that opens or shuts the row.
pub fn disclose(tx: &mut Tx, follow: &mut Follow, opening: bool, row: &str, header: &str) {
    let (next, effect) = step(std::mem::take(follow), Event::Disclosure { opening, row, header });
    *follow = next;
    apply(tx, effect);
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISCLOSE: Event = Event::Disclosure { opening: true, row: "row", header: "header" };
    const SHUT: Event = Event::Disclosure { opening: false, row: "row", header: "header" };

    fn detached(far: bool) -> Follow {
        Follow::Detached { far }
    }

    fn anchored(key: &str, far: bool) -> Follow {
        Follow::Anchored { key: key.to_owned(), far }
    }

    #[test]
    fn chat_timeline_follow_starts_on_its_end_and_does_not_show_the_jump() {
        let f = Follow::default();
        assert!(f.following() && !f.far());
    }

    #[test]
    fn chat_timeline_follow_arriving_at_the_end_follows_again_from_every_state() {
        for from in [Follow::Following, detached(false), detached(true), anchored("k", false), anchored("k", true)] {
            assert_eq!(step(from.clone(), Event::AtEnd(true)), (Follow::Following, None), "{from:?}");
        }
    }

    #[test]
    fn chat_timeline_follow_leaving_the_end_detaches_only_a_following_timeline() {
        assert_eq!(step(Follow::Following, Event::AtEnd(false)), (detached(false), None));
        for held in [detached(false), detached(true), anchored("k", false), anchored("k", true)] {
            assert_eq!(step(held.clone(), Event::AtEnd(false)), (held, None), "off the end stays as it was");
        }
    }

    #[test]
    fn chat_timeline_follow_far_up_is_off_the_end_whichever_report_lands_first() {
        assert_eq!(step(Follow::Following, Event::Far(true)), (detached(true), None));
        assert_eq!(step(Follow::Following, Event::Far(false)), (Follow::Following, None), "near the end it still follows");
        let (off, _) = step(Follow::Following, Event::AtEnd(false));
        assert_eq!(step(off, Event::Far(true)).0, detached(true), "the end report first");
    }

    #[test]
    fn chat_timeline_follow_far_follows_the_reports_when_off_the_end() {
        assert_eq!(step(detached(false), Event::Far(true)), (detached(true), None));
        assert_eq!(step(detached(true), Event::Far(false)), (detached(false), None));
        assert_eq!(step(anchored("k", false), Event::Far(true)), (anchored("k", true), None), "the anchor stays");
        assert_eq!(step(anchored("k", true), Event::Far(false)), (anchored("k", false), None));
    }

    #[test]
    fn chat_timeline_follow_a_disclosure_while_following_holds_nothing() {
        for ev in [DISCLOSE, SHUT] {
            assert_eq!(step(Follow::Following, ev), (Follow::Following, None));
        }
    }

    #[test]
    fn chat_timeline_follow_opening_off_the_end_holds_the_opened_row() {
        assert_eq!(step(detached(true), DISCLOSE), (anchored("row", true), Some(Effect::Keep("row".into()))));
        assert_eq!(step(detached(false), DISCLOSE), (anchored("row", false), Some(Effect::Keep("row".into()))));
        assert_eq!(step(anchored("other", true), DISCLOSE), (anchored("row", true), Some(Effect::Keep("row".into()))));
    }

    #[test]
    fn chat_timeline_follow_shutting_off_the_end_holds_the_pressed_header() {
        assert_eq!(step(detached(false), SHUT), (anchored("header", false), Some(Effect::Keep("header".into()))));
        assert_eq!(step(anchored("row", true), SHUT), (anchored("header", true), Some(Effect::Keep("header".into()))));
    }

    #[test]
    fn chat_timeline_follow_the_jump_shows_only_when_off_the_end_and_far() {
        assert!(!Follow::Following.far());
        assert!(!detached(false).far() && detached(true).far());
        assert!(!anchored("k", false).far() && anchored("k", true).far());
        assert!(!detached(true).following() && !anchored("k", false).following());
    }

    #[test]
    fn chat_timeline_follow_a_walk_up_and_back_ends_where_it_began() {
        let mut f = Follow::default();
        for ev in [Event::AtEnd(false), Event::Far(true), Event::Far(false), Event::AtEnd(true)] {
            f = step(f, ev).0;
        }
        assert_eq!(f, Follow::Following);
    }
}
