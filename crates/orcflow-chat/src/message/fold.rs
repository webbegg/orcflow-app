//! The fold of a long prompt: past [`FOLD_OVER`] lines a prompt shows its first [`FOLD_SHOW`],
//! the last of them fading out above a Read more / Show less toggle. The words are laid out
//! whole and clipped, so selecting and copying still get all of them.
//!
//! Ported from opencode-rune's session-view `fold.rs` (Desktop's "Fold long messages"), cut to
//! what a bubble needs: the line count, the clip and the toggle. Opencode's disclosure spring,
//! its held-in-place scroll anchor and its host-held viewport width are the app's to add.

use orcflow_i18n::t;
use orcflow_ui::elements::DisclosureLink;
use orcflow_ui::foundations::{SPACE, Theme};
use rune::text::RichLayoutOptions;
use rune::{El, TextStyle, col};

/// A prompt of more lines than this folds. iOS's `UserBubbleFold`, as Desktop: with 8 shown a
/// fold always hides at least 5 lines, so a prompt just past the limit never folds away one
/// or two.
pub const FOLD_OVER: usize = 12;
/// How many lines a folded prompt shows.
pub const FOLD_SHOW: usize = 8;
/// The fade at the folded edge (Desktop's mask: the last 40 pt).
pub const FADE: f32 = SPACE.xxl + SPACE.sm;

/// What the toggle does when pressed: the state's handler, handed the toggle and whether the
/// fold is open now, to be called with the new `open`.
pub(super) type OnFold = Box<dyn FnOnce(DisclosureLink, bool) -> DisclosureLink>;

/// How many lines `text` lays out to at `width` in `font`: its hard line breaks at least, and
/// its wrapped height when it could be long. A long word with no spaces (a link) breaks inside
/// itself, as the bubble's text does.
pub fn lines(text: &str, width: f32, font: TextStyle) -> usize {
    let text = text.trim_end();
    let hard = text.split('\n').count();
    // A line holds at least one character: a text of at most `FOLD_OVER` of them cannot pass it.
    if hard > FOLD_OVER || text.len() <= FOLD_OVER {
        return hard;
    }
    let (_, height) = rune::text::measure_with(text, &[], font, Some(width.max(1.0)), RichLayoutOptions::new().wrap_anywhere());
    hard.max((height / font.line_px()).round() as usize)
}

/// Whether a prompt of `lines` lines folds.
pub const fn folds(lines: usize) -> bool {
    lines > FOLD_OVER
}

/// `words` clipped to [`FOLD_SHOW`] lines of `font`, fading out at the bottom edge: keyed
/// `<key>-fold`.
pub(super) fn clipped(key: &str, words: El, font: TextStyle) -> El {
    col().key(format!("{key}-fold")).max_h(FOLD_SHOW as f32 * font.line_px()).clip_fade_linear(0.0, 0.0, 0.0, FADE).child(words)
}

/// The toggle under a folded prompt, keyed `<key>-toggle`: Read more while it is `open == false`,
/// Show less once open; `on_fold` wires its press.
pub(super) fn toggle(t: Theme, key: &str, open: bool, on_fold: OnFold) -> El {
    let label = if open { t!("chat.fold.less") } else { t!("chat.fold.more") };
    on_fold(DisclosureLink::new(label).open(open), open).build(t).key(format!("{key}-toggle"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use orcflow_ui::elements::testing::both;
    use orcflow_ui::foundations::TextRole;

    /// A text of `n` hard lines.
    fn hard(n: usize) -> String {
        (1..=n).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n")
    }

    fn body(t: Theme) -> TextStyle {
        t.font(TextRole::Body)
    }

    #[test]
    fn chat_message_fold_counts_hard_lines_and_folds_only_past_the_limit() {
        let t = both()[0];
        assert_eq!(lines("one", 300.0, body(t)), 1);
        assert_eq!(lines("", 300.0, body(t)), 1);
        assert_eq!(lines(&hard(FOLD_OVER), 300.0, body(t)), FOLD_OVER);
        assert!(!folds(lines(&hard(FOLD_OVER), 300.0, body(t))), "twelve lines are shown whole");
        assert!(folds(lines(&hard(FOLD_OVER + 1), 300.0, body(t))), "thirteen fold");
        assert_eq!(lines(&format!("{}\n\n\n", hard(3)), 300.0, body(t)), 3, "trailing breaks add nothing");
    }

    #[test]
    fn chat_message_fold_counts_wrapped_lines_at_the_bubbles_width() {
        let t = both()[0];
        let para = "words that wrap ".repeat(60);
        let narrow = lines(&para, 160.0, body(t));
        let wide = lines(&para, 560.0, body(t));
        assert!(folds(narrow), "{narrow} lines at 160 pt");
        assert!(narrow > wide && wide >= 2, "{narrow} lines narrow, {wide} wide");
        let one_word = "x".repeat(400);
        assert!(lines(&one_word, 160.0, body(t)) > 1, "a long word breaks inside itself");
        assert_eq!(lines("short", 160.0, body(t)), 1);
    }
}
