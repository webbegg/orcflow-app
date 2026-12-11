//! The gap before a part: a pure rule.
//!
//! The timeline spaces its rows by who did what. Each thing the user did stands apart, the
//! assistant's reply reads as one stretch, and what happened to the session sits together. The
//! room is measured between what a reader sees (a line of text, a card's edge), so the app
//! asks [`gap_before`] for each part and lays that much room above it. Ported from
//! opencode-rune's session-view `timeline/rhythm.rs` (MIT, Copyright (c) 2026 Anomaly; see
//! `NOTICE`), keeping its table and none of its row model: the pieces here are only [`Part`]s.
//!
//! | above, below                                                     | gap          |
//! |------------------------------------------------------------------|--------------|
//! | nothing above                                                    | 0            |
//! | a different block, or either is the user's, or anything after a turn's tail | [`BLOCK`] 32 |
//! | the reply's words beside its tool calls, or one call after another | [`ACTIVITY`] 20 |
//! | two replies, or two notices                                      | [`SAME`] 16  |
//! | a turn's tail under its reply or its calls                       | [`TAIL`] 8   |
//! | a run of the user's turns                                        | [`RUN`] 4    |
//!
//! Every value is a step of the spacing scale. Opencode's dividers, compactions, changed-files
//! cards and per-row text insets (which measure from a font's half-leading) are cut: a part
//! here owns its box, and a part that needs to trim its own leading does it itself.

use sleipnir_ui::foundations::SPACE;

/// A turn of the user's, a step of the assistant's, or a thing that happened to the session:
/// what the rhythm tells apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The user's bubble.
    User,
    /// The assistant's words.
    Reply,
    /// The assistant's activity: a tool call or a group of them.
    Tool,
    /// A line about the session: a switch, a notice.
    Notice,
    /// The tail under a turn: its status while it runs, Copy once it is done.
    Tail,
}

/// Around each thing the user did, and wherever a block starts (opencode's `L`).
pub const BLOCK: f32 = SPACE.xxl;
/// Between the assistant's words and its activity, and between one block of activity and the
/// next (opencode's `M`, 20: on the scale, 16 and a step of 4).
pub const ACTIVITY: f32 = SPACE.lg + SPACE.xs;
/// Between two of the same kind, in a block: replies, or a run of notices (opencode's `S`).
pub const SAME: f32 = SPACE.lg;
/// A turn's tail under what it ends: close, as a footer.
pub const TAIL: f32 = SPACE.sm;
/// Between the user's turns in a run, whose corners tighten where they meet.
pub const RUN: f32 = SPACE.xs;

/// The room above `next`, in points, when `prev` is the part above it (`None` for the first
/// part, which has nothing to stand off from).
pub fn gap_before(prev: Option<Part>, next: Part) -> f32 {
    use Part::{Notice, Reply, Tail, Tool, User};
    let Some(prev) = prev else { return 0.0 };
    match (prev, next) {
        (User, User) => RUN,
        // The user's turns stand apart from everything; a turn's tail closes it, so what
        // comes after one starts a block.
        (User, _) | (_, User) | (Tail, _) => BLOCK,
        (Reply | Tool, Tail) => TAIL,
        (Reply, Reply) | (Notice, Notice) => SAME,
        (Reply | Tool, Reply | Tool) => ACTIVITY,
        // Who did it changes: the session's lines and the assistant's work keep apart.
        (Notice, _) | (_, Notice) => BLOCK,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Part::{Notice, Reply, Tail, Tool, User};

    const PARTS: [Part; 5] = [User, Reply, Tool, Notice, Tail];

    #[test]
    fn chat_turn_rhythm_the_first_part_has_nothing_to_stand_off_from() {
        for next in PARTS {
            assert_eq!(gap_before(None, next), 0.0, "{next:?}");
        }
    }

    #[test]
    fn chat_turn_rhythm_table() {
        let table = [
            // The user's turn stands apart; a run of them holds together.
            (User, User, RUN),
            (User, Reply, BLOCK),
            (User, Tool, BLOCK),
            (User, Notice, BLOCK),
            (Reply, User, BLOCK),
            (Tool, User, BLOCK),
            (Notice, User, BLOCK),
            (Tail, User, BLOCK),
            // A reply reads as one stretch with its work.
            (Reply, Reply, SAME),
            (Reply, Tool, ACTIVITY),
            (Tool, Reply, ACTIVITY),
            (Tool, Tool, ACTIVITY),
            // Notices group, and keep apart from the assistant.
            (Notice, Notice, SAME),
            (Notice, Reply, BLOCK),
            (Notice, Tool, BLOCK),
            (Reply, Notice, BLOCK),
            (Tool, Notice, BLOCK),
            (Tail, Notice, BLOCK),
            // A tail sits under what it ends, and ends the block.
            (Reply, Tail, TAIL),
            (Tool, Tail, TAIL),
            (Tail, Reply, BLOCK),
            (Tail, Tool, BLOCK),
            (Tail, Tail, BLOCK),
        ];
        for (prev, next, gap) in table {
            assert_eq!(gap_before(Some(prev), next), gap, "{prev:?} then {next:?}");
        }
    }

    #[test]
    fn chat_turn_rhythm_covers_every_pair_with_a_gap_from_the_scale() {
        let scale = SPACE.steps();
        for prev in PARTS {
            for next in PARTS {
                let gap = gap_before(Some(prev), next);
                assert!(gap > 0.0, "{prev:?} then {next:?} has room");
                assert!(gap <= BLOCK, "{prev:?} then {next:?}: nothing is wider than a block");
                assert_eq!(gap % SPACE.xs, 0.0, "{prev:?} then {next:?} on the 4 pt grid");
            }
        }
        for gap in [BLOCK, SAME, TAIL, RUN] {
            assert!(scale.contains(&gap), "{gap} is a step of the scale");
        }
        assert_eq!(ACTIVITY, 20.0);
    }

    #[test]
    fn chat_turn_rhythm_a_user_turn_stands_apart_more_than_a_reply_reads_on() {
        assert!(gap_before(Some(Reply), User) > gap_before(Some(Reply), Reply));
        assert!(gap_before(Some(Tool), User) > gap_before(Some(Tool), Reply));
        assert!(gap_before(Some(Notice), Notice) < gap_before(Some(Notice), Reply), "notices group");
        assert!(gap_before(Some(Reply), Tail) < gap_before(Some(Reply), Reply), "a tail sits close under its reply");
    }
}
