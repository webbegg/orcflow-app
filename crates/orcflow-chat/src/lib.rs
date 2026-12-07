//! Orcflow's chat, an optional crate on `orcflow-ui` (see `docs/ui-library.md`, P7): an app
//! with no chat never builds it. [`timeline`] holds the scroll that follows a conversation's
//! end and the button back to it; [`message`] the user's bubble and the assistant's reply;
//! [`turn`] what sits under a turn (its status while it runs, Copy once it is done) and the
//! rhythm between parts; [`composer`] where the user writes, with its Send and Stop button.
//! What a turn did (P7b): [`tool`] a tool call's row, [`card`] the console and changed files it
//! opens to, [`activity`] a turn's steps folded into one line, [`reveal`] a streaming reply's pace.
//! The input side (P7c): [`suggest`] the `@` mention and `/` command lists over the composer,
//! [`dock`] a permission request or a question taking the composer's place.
//!
//! Each piece is a builder keyed in `new` that ends in `.build(t: Theme) -> El`, like every
//! component: stateless (the transcript, what is open and where the timeline holds belong to
//! the app), named for assistive technology, its parts keyed `<key>-<part>`. Ported from
//! opencode-rune's `session-view` (MIT, see `NOTICE`) with its session model cut: the pieces
//! take plain data and callbacks.

#![forbid(unsafe_code)]

use rune::Direction;

pub mod activity;
pub mod card;
pub mod composer;
pub mod dock;
pub mod message;
pub mod reveal;
pub mod suggest;
pub mod timeline;
pub mod tool;
pub mod turn;

/// The widest a conversation's column reads: the timeline holds its rows to it (centred, with
/// margins in a wider window) and a reply's prose to at most it, so a wide window never
/// stretches a line of text.
pub const READING_W: f32 = 720.0;

/// The direction a row lays out in for a locale that runs right to left (`rtl`): the end of its
/// line is then the left. Every piece that lays out from the line's start (the bubble, a tool
/// call, an activity group) takes it from here, with [`rtl`] for the locale in use.
pub(crate) const fn flow(rtl: bool) -> Direction {
    if rtl { Direction::Rtl } else { Direction::Ltr }
}

/// Whether the locale in use runs right to left: the probe every piece's `build` hands to its
/// `build_in(t, rtl)`, which tests call with either value.
pub(crate) fn rtl() -> bool {
    orcflow_i18n::direction() == orcflow_i18n::Direction::Rtl
}

/// `one` when `n` is 1, else `other`: the plural form of a message with a count.
///
/// `orcflow-i18n` has no plural rules yet, so a message with a count ships two keys, `.one` and
/// `.other` (English's two forms), and this is the one place that picks between them. A locale
/// with other plural categories (few, many, ...) changes it here, once, when the i18n crate
/// grows them. Only the form chosen is built.
pub(crate) fn one_or_other(n: usize, one: impl FnOnce() -> String, other: impl FnOnce() -> String) -> String {
    if n == 1 { one() } else { other() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_flow_follows_the_locale_direction() {
        assert_eq!(flow(false), Direction::Ltr);
        assert_eq!(flow(true), Direction::Rtl);
        assert!(!rtl(), "the default locale reads left to right");
    }

    #[test]
    fn chat_one_or_other_is_one_only_for_exactly_one_and_builds_only_that_form() {
        let pick = |n| one_or_other(n, || "one".to_owned(), || "other".to_owned());
        assert_eq!(pick(1), "one");
        for n in [0, 2, 3, 100] {
            assert_eq!(pick(n), "other", "{n}");
        }
        assert_eq!(one_or_other(1, || "one".to_owned(), || unreachable!("not built")), "one");
        assert_eq!(one_or_other(5, || unreachable!("not built"), || "other".to_owned()), "other");
    }
}
