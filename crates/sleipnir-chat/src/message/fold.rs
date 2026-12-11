//! The fold of a long prompt: past [`FOLD_OVER`] lines a prompt shows its first [`FOLD_SHOW`],
//! the last of them fading out above a Read more / Show less toggle. The words are laid out
//! whole and clipped, so selecting and copying still get all of them.
//!
//! Ported from opencode-rune's session-view `fold.rs` (Desktop's "Fold long messages"), cut to
//! what a bubble needs: the line count, the clip and the toggle. Opencode's disclosure spring,
//! its held-in-place scroll anchor and its host-held viewport width are the app's to add.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use rune::text::RichLayoutOptions;
use rune::{El, TextStyle, col};
use sleipnir_i18n::t;
use sleipnir_ui::elements::DisclosureLink;
use sleipnir_ui::foundations::{SPACE, Theme};

/// A prompt of more lines than this folds. iOS's `UserBubbleFold`, as Desktop: with 8 shown a
/// fold always hides at least 5 lines, so a prompt just past the limit never folds away one
/// or two.
pub const FOLD_OVER: usize = 12;
/// How many lines a folded prompt shows.
pub const FOLD_SHOW: usize = 8;
/// The fade at the folded edge (Desktop's mask: the last 40 pt).
pub const FADE: f32 = SPACE.xxl + SPACE.sm;

/// The widest a byte of a text runs in the body font, in ems. A Latin letter or sign (one byte)
/// stays under an em, CJK and emoji (three or four bytes) fill an em or so, and the one outlier,
/// the ligature U+FDFD (three bytes), runs about 4.6 ems: 1.6 per byte. [`cannot_fold`] counts
/// every byte at this width, so it only errs towards measuring. A test measures those probes
/// (`W`, `M`, `@`, a dash, a CJK character, an emoji, U+FDFD) against it.
pub const WIDEST_EM: f32 = 1.6;
/// How many prompts' counts the cache holds before it looks for stale ones to forget.
const MAX_KEPT: usize = 256;
/// A count not used for this many commits is stale once the cache is over [`MAX_KEPT`].
const STALE_AFTER: u64 = 600;

/// What the toggle does when pressed: the state's handler, handed the toggle and whether the
/// fold is open now, to be called with the new `open`.
pub(super) type OnFold = Box<dyn FnOnce(DisclosureLink, bool) -> DisclosureLink>;

/// How many lines `text` lays out to at `width` in `font`: its hard line breaks at least, and
/// its wrapped height when it could be long. A long word with no spaces (a link) breaks inside
/// itself, as the bubble's text does.
///
/// A text that cannot pass [`FOLD_OVER`] lines ([`cannot_fold`]) is not measured: its hard
/// line count comes back, which is at most what it lays out to and no more than `FOLD_OVER`.
pub fn lines(text: &str, width: f32, font: TextStyle) -> usize {
    count(None, text, width, font)
}

/// [`lines`] for the prompt of the bubble keyed `key`, remembering the last count of it: an
/// unchanged prompt at an unchanged width is measured once, not on every build. The memory
/// holds at most [`MAX_KEPT`] bubbles (older ones than [`STALE_AFTER`] commits go once it is
/// over, and all of it if that is not enough); a bubble it forgot is measured again.
pub(super) fn lines_cached(key: &str, text: &str, width: f32, font: TextStyle) -> usize {
    count(Some(key), text, width, font)
}

/// Whether a text of `len` bytes in `hard` hard lines cannot lay out to more than [`FOLD_OVER`]
/// lines at `width`, whatever its words are. Two lines in a row hold more than `width` between
/// them (the second's first piece did not fit on the first), so a paragraph of `w` points
/// takes under `2w / width + 1` lines; its bytes run at most [`WIDEST_EM`] ems each.
pub fn cannot_fold(len: usize, hard: usize, width: f32, font: TextStyle) -> bool {
    let (width, widest) = (width.max(1.0), font.size * WIDEST_EM);
    2.0 * len as f32 * widest + hard as f32 * width <= FOLD_OVER as f32 * width
}

/// The line breaks besides `\n` a layout may honour (a lone carriage return, the vertical tab
/// and form feed, NEL, and the Unicode line and paragraph separators). The bound counts hard
/// lines by `\n` alone, so a text holding any of these is always measured.
const OTHER_BREAKS: [char; 6] = ['\r', '\u{0B}', '\u{0C}', '\u{85}', '\u{2028}', '\u{2029}'];

fn other_breaks(text: &str) -> bool {
    text.contains(OTHER_BREAKS)
}

fn count(key: Option<&str>, text: &str, width: f32, font: TextStyle) -> usize {
    let text = text.trim_end();
    let hard = text.split('\n').count();
    if hard > FOLD_OVER || (!other_breaks(text) && cannot_fold(text.len(), hard, width, font)) {
        return hard;
    }
    let Some(key) = key else { return wrapped(text, hard, width, font) };
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    let want = Counted { bytes: text.len(), hash: hasher.finish(), width: width.to_bits(), size: font.size.to_bits() };
    let now = rune::commit_generation();
    let kept = COUNTS.with_borrow_mut(|c| {
        let entry = c.get_mut(key).filter(|e| e.of == want)?;
        entry.used = now;
        Some(entry.lines)
    });
    if let Some(lines) = kept {
        return lines;
    }
    let lines = wrapped(text, hard, width, font);
    COUNTS.with_borrow_mut(|c| {
        c.insert(key.to_owned(), Entry { of: want, lines, used: now });
        if c.len() > MAX_KEPT {
            c.retain(|_, e| now.saturating_sub(e.used) < STALE_AFTER);
            if c.len() > MAX_KEPT {
                c.clear();
            }
        }
    });
    lines
}

/// What a count was made of: the prompt (its length and hash), the width and the font's size.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Counted {
    bytes: usize,
    hash: u64,
    width: u32,
    size: u32,
}

struct Entry {
    of: Counted,
    lines: usize,
    /// The commit that last asked for it.
    used: u64,
}

thread_local! {
    static COUNTS: RefCell<HashMap<String, Entry>> = RefCell::new(HashMap::new());
    #[cfg(test)]
    static MEASURED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The text laid out at `width`, as the bubble draws it: its lines, at least `hard`.
fn wrapped(text: &str, hard: usize, width: f32, font: TextStyle) -> usize {
    #[cfg(test)]
    MEASURED.with(|n| n.set(n.get() + 1));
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
    use sleipnir_ui::elements::testing::both;
    use sleipnir_ui::foundations::TextRole;

    /// A text of `n` hard lines.
    fn hard(n: usize) -> String {
        (1..=n).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n")
    }

    fn body(t: Theme) -> TextStyle {
        t.font(TextRole::Body)
    }

    /// How many times a count was measured on this thread so far.
    fn measured() -> usize {
        MEASURED.with(|n| n.get())
    }

    /// A prompt of soft-wrapped lines: over twelve at a narrow width, under it at a wide one.
    fn soft() -> String {
        "words that wrap ".repeat(48)
    }

    #[test]
    fn chat_message_fold_the_widest_advance_bounds_every_probe_glyph() {
        for t in both() {
            let font = body(t);
            for probe in ["W", "M", "@", "\u{2014}", "\u{6211}", "\u{1F600}", "\u{FDFD}"] {
                let (w, _) = rune::text::measure_with(probe, &[], font, None, RichLayoutOptions::new());
                let per_byte = w / probe.len() as f32;
                assert!(per_byte <= font.size * WIDEST_EM, "{probe:?} runs {per_byte} pt a byte in a {} pt font", font.size);
            }
        }
    }

    #[test]
    fn chat_message_fold_skips_measuring_a_text_that_cannot_pass_the_limit() {
        let t = both()[0];
        let before = measured();
        assert_eq!(lines("Please fix the build", 300.0, body(t)), 1);
        assert_eq!(lines_cached("k", &hard(5), 300.0, body(t)), 5);
        assert_eq!(measured(), before, "a short prompt is bounded, not measured");
        assert!(cannot_fold(40, 1, 300.0, body(t)));
        assert!(!cannot_fold(10_000, 1, 300.0, body(t)), "a long one is measured");
        assert!(!cannot_fold(1, FOLD_OVER, 300.0, body(t)), "twelve hard lines and a word may wrap past twelve");
        let _ = lines(&soft(), 300.0, body(t));
        assert_eq!(measured(), before + 1);
    }

    #[test]
    fn chat_message_fold_a_text_with_breaks_besides_newline_is_always_measured() {
        // The bound counts hard lines by `\n`; any other break a layout may honour means measuring.
        let t = both()[0];
        for brk in OTHER_BREAKS {
            let text = format!("a{brk}").repeat(FOLD_OVER + 2);
            let before = measured();
            assert_eq!(lines(&text, 546.0, body(t)), wrapped(text.trim_end(), 1, 546.0, body(t)), "{brk:?}: what the layout says");
            assert_eq!(measured(), before + 2, "{brk:?}: measured, not bounded");
        }
    }

    #[test]
    fn chat_message_fold_the_bound_never_hides_a_fold() {
        // Whatever the bound lets go unmeasured really lays out to no more than twelve lines.
        let t = both()[0];
        for width in [40.0, 120.0, 300.0, 546.0] {
            for n in [1, 2, 4, 8, 16, 32, 64] {
                let text = "w".repeat(n) + &" mm@".repeat(n);
                if cannot_fold(text.len(), 1, width, body(t)) {
                    let (_, h) = rune::text::measure_with(&text, &[], body(t), Some(width), RichLayoutOptions::new().wrap_anywhere());
                    assert!((h / body(t).line_px()).round() as usize <= FOLD_OVER, "{n} at {width}");
                }
            }
        }
    }

    #[test]
    fn chat_message_fold_remembers_the_last_count_of_a_bubble() {
        let t = both()[0];
        let text = soft();
        let before = measured();
        let first = lines_cached("cached-a", &text, 300.0, body(t));
        assert_eq!(measured(), before + 1);
        for _ in 0..5 {
            assert_eq!(lines_cached("cached-a", &text, 300.0, body(t)), first);
        }
        assert_eq!(measured(), before + 1, "an unchanged prompt at an unchanged width is not measured again");
        let _ = lines_cached("cached-a", &text, 200.0, body(t));
        assert_eq!(measured(), before + 2, "another width is");
        let _ = lines_cached("cached-a", &format!("{text}x"), 200.0, body(t));
        assert_eq!(measured(), before + 3, "so is another text");
        let _ = lines_cached("cached-b", &text, 200.0, body(t));
        assert_eq!(measured(), before + 4, "each bubble has its own");
        assert_eq!(lines_cached("cached-b", &text, 200.0, body(t)), lines(&text, 200.0, body(t)), "and the count is the plain one");
    }

    #[test]
    fn chat_message_fold_the_memory_of_counts_is_bounded() {
        let t = both()[0];
        let text = soft();
        for i in 0..MAX_KEPT * 3 {
            let _ = lines_cached(&format!("bounded-{i}"), &text, 300.0, body(t));
        }
        assert!(COUNTS.with_borrow(|c| c.len()) <= MAX_KEPT);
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
