//! InlineSwap: a word in a line of text that glides in width and dissolves into its
//! replacement: no vertical travel, no pop. The slot's width springs to the new word's, with
//! a soft linear ramp at its trailing edge, while the letters fade.
//!
//! ```ignore
//! InlineSwap::new("count", "3 files").role(TextRole::Description).build(t)
//! ```
//!
//! - **A new word** (`"Explored"` → `"Ran"`): the old one fades out quickly, the new one
//!   waits a moment and fades in once it is gone, so the two are never both legible. The
//!   slot's width glides to the new word's meanwhile.
//! - **A burst of updates** that lands before a frame builds once: the old word leaves and
//!   the last arrives, none between.
//! - **A prefix change** (`"Thinking"` → `"Thinking hard"` and back; on unless
//!   `.extend(false)`): the shared prefix stays at full opacity and only the added or removed
//!   suffix fades, as the width glides.
//! - **Reduce Motion**: the slot's width lands at once and nothing else travels, but the
//!   words still dissolve: the old one fades out and the new one fades in after its hold, a
//!   short crossfade (about a quarter of a second) rather than a snap, so the change is still
//!   seen to happen.
//! - **Accessibility**: the swap is one `text` named by its current word; the layers, with the
//!   word that is leaving, are hidden from assistive technology.
//!
//! Ported from opencode-ui's `inline.rs` (MIT, Copyright (c) 2026 Anomaly; see `NOTICE`),
//! keyed in `new`, themed by [`TextRole`] and [`Tone`], with Reduce Motion left to Rune. What
//! a swap remembers across builds (its words and the two fades) is kept as a [`Drum`](super::drum::Drum)'s
//! is: in a thread-local shelf by the window and the swap's key, so build every swap of a window
//! under a key of its own; a window's swap starts at rest, and the shelf forgets swaps that
//! have not been built for a while.

use std::cell::RefCell;
use std::time::Duration;

use rune::{Anim, Curve, Easing, El, Live, Transition, el, row, text};

use super::drum::{Applied, EDGE_X, GLIDE, Shelf};
use crate::foundations::motion::INSTANT;
use crate::foundations::{TextRole, Theme, Tone};

/// The word leaving fades out over this long (opencode's `SWAP_OUT`, ease-out in reverse) and
/// is gone before [`HOLD`] and the next word's fade are through. Shorter than the library's
/// `SWAP_OUT` spring on purpose: the new word is held back only [`HOLD`].
const OUT_SECS: f32 = 0.08;
/// The word arriving fades in over this long (opencode's `SWAP_IN`).
const IN_SECS: f32 = 0.16;
/// An added suffix fades in over this long (opencode's `SUFFIX_IN`).
const SUFFIX_SECS: f32 = 0.18;
/// How long the new word waits before it starts to fade in: the old one is leaving (opencode's
/// `SWAP_IN_HOLD`).
const HOLD: Duration = Duration::from_millis(65);
const FADE_OUT: Anim = Anim::new(Curve::tween(OUT_SECS, Easing::EXIT));
const FADE_IN: Anim = Anim::new(Curve::tween(IN_SECS, Easing::EASE_OUT));
const FADE_SUFFIX: Anim = Anim::new(Curve::tween(SUFFIX_SECS, Easing::EASE_OUT));

#[derive(Clone)]
struct Memory {
    /// What stays put: the whole word, or the prefix shared with the last one.
    base: String,
    /// What fades in after `base`: the whole new word, or a suffix.
    added: String,
    /// What fades out: the whole old word, or the suffix that left.
    outgoing: String,
    /// Where `outgoing` starts, from the slot's lead: after `base`.
    outgoing_x: f32,
    /// The word as the app last gave it.
    full: String,
    /// Whether the last change was a prefix one (its fade in is a suffix's).
    suffix: bool,
    in_op: Live<f32>,
    out_op: Live<f32>,
    seen: bool,
    /// How many times the fades were written (the first word and each change).
    step: u64,
    applied: Applied,
}

impl Default for Memory {
    fn default() -> Self {
        Self {
            base: String::new(),
            added: String::new(),
            outgoing: String::new(),
            outgoing_x: 0.0,
            full: String::new(),
            suffix: false,
            in_op: Live::new(1.0),
            out_op: Live::new(0.0),
            seen: false,
            step: 0,
            applied: Applied::default(),
        }
    }
}

thread_local! {
    static SWAPS: RefCell<Shelf<Memory>> = RefCell::default();
}

/// Takes `text` into the memory: the first lands; a word that grows or shrinks at its end
/// keeps its prefix and fades the rest; any other is swapped whole.
fn advance(m: &mut Memory, text: &str, extend: bool, measure: impl Fn(&str) -> f32) {
    if !m.seen {
        m.seen = true;
        m.base = text.to_owned();
        m.full = text.to_owned();
        m.added.clear();
        m.outgoing.clear();
        m.outgoing_x = 0.0;
        m.suffix = false;
        m.step += 1;
        if m.applied.once(m.step) {
            m.in_op.snap(1.0);
            m.out_op.snap(0.0);
        }
    } else if m.full != text {
        m.step += 1;
        let write = m.applied.once(m.step);
        if extend && !m.full.trim().is_empty() && text.starts_with(&m.full) {
            // Growing (" file" -> " files"): the old word stays whole and the new tail fades in.
            m.suffix = true;
            m.added = text[m.full.len()..].to_owned();
            m.base = std::mem::replace(&mut m.full, text.to_owned());
            m.outgoing.clear();
            m.outgoing_x = 0.0;
            if write {
                m.out_op.snap(0.0);
                m.in_op.pulse(0.0, 1.0, Duration::ZERO);
            }
        } else if extend && !text.trim().is_empty() && m.full.starts_with(text) {
            // Shrinking (" files" -> " file"): the tail that goes fades out.
            m.suffix = true;
            m.outgoing = m.full[text.len()..].to_owned();
            m.outgoing_x = measure(text);
            m.base = text.to_owned();
            m.full = text.to_owned();
            m.added.clear();
            if write {
                m.in_op.snap(1.0);
                m.out_op.pulse(1.0, 0.0, Duration::ZERO);
            }
        } else {
            // Another word: the old one fades out, the new one fades in once it is gone.
            m.suffix = false;
            m.outgoing = std::mem::replace(&mut m.full, text.to_owned());
            m.outgoing_x = 0.0;
            m.base.clear();
            m.added = text.to_owned();
            if write {
                m.out_op.pulse(1.0, 0.0, Duration::ZERO);
                m.in_op.pulse(0.0, 1.0, HOLD);
            }
        }
    }
}

/// `InlineSwap::new("count", "3 files").build(t)`: a word whose slot is as wide as it, that
/// glides and dissolves when the text changes.
pub struct InlineSwap {
    key: String,
    text: String,
    role: TextRole,
    tone: Option<Tone>,
    lead: f32,
    trail: f32,
    extend: bool,
}

impl InlineSwap {
    pub fn new(key: impl Into<String>, text: impl Into<String>) -> Self {
        Self { key: key.into(), text: text.into(), role: TextRole::Row, tone: None, lead: 0.0, trail: 0.0, extend: true }
    }

    /// The word's type, a row's by default; its ink is the role's.
    pub fn role(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    /// Takes the ink of `tone` instead of the role's.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// A gap, in points, before the word, inside the slot.
    pub fn lead(mut self, points: f32) -> Self {
        self.lead = points.max(0.0);
        self
    }

    /// A gap, in points, after the word, inside the slot.
    pub fn trail(mut self, points: f32) -> Self {
        self.trail = points.max(0.0);
        self
    }

    /// Whether a word that only gains or loses letters at its end (`" file"` ↔ `" files"`)
    /// keeps its prefix still and fades only those letters (on, the default), or is swapped
    /// whole like any other change.
    pub fn extend(mut self, on: bool) -> Self {
        self.extend = on;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let font = t.font(self.role);
        let ink = self.tone.map_or_else(|| t.ink(self.role), |x| t.tone(x).fg);
        let line = font.line_px();
        let measure = |s: &str| if s.is_empty() { 0.0 } else { rune::text::measure(s, &[], font, None).0 };
        // The trailing pad holds the mask's ramp; the margin that cancels it keeps the layout
        // advance at the lead, the word and the trail.
        let box_w = self.lead + measure(&self.text) + self.trail + EDGE_X;

        let m = SWAPS.with_borrow_mut(|shelf| {
            shelf.update(&self.key, |m| {
                advance(m, &self.text, self.extend, measure);
                m.clone()
            })
        });
        let fade_in = if m.suffix { FADE_SUFFIX } else { FADE_IN };
        let base_w = measure(&m.base);

        let layer = |key: &'static str, words: String, x: f32| {
            let w = measure(&words);
            row()
                .key(key)
                .absolute(self.lead + x, 0.0)
                .w(w)
                .h(line)
                .center_y()
                .transition(Transition::none())
                .child(text(words).key("word").font(font).color(ink))
        };
        let base = layer("base", m.base.clone(), 0.0);
        let out =
            layer("out", m.outgoing.clone(), m.outgoing_x).frame_motion(INSTANT).live_opacity(m.out_op.smooth_with(INSTANT).rest_with(FADE_OUT));
        let incoming = layer("in", m.added.clone(), base_w).frame_motion(INSTANT).live_opacity(m.in_op.smooth_with(INSTANT).rest_with(fade_in));

        let layers = el().key("layers").w_full().h(line).a11y_hidden().child(base).child(out).child(incoming);
        row()
            .key(self.key)
            .role("text")
            .label(self.text)
            .w(box_w)
            .h(line)
            .pr(EDGE_X)
            .mr(-EDGE_X)
            .motion(GLIDE)
            .animated_changes()
            .clip_fade_linear(0.0, 0.0, EDGE_X, 0.0)
            .child(layers)
    }
}

#[cfg(test)]
mod tests {
    use super::super::drum::writes;
    use super::*;
    use crate::elements::testing::{a11y, both, info, inside};
    use rune::{Cx, Env, Runtime, col};

    /// What a test window holds: the theme and the words of two swaps.
    struct Demo {
        t: Theme<'static>,
        word: String,
        other: String,
        extend: bool,
        /// Builds the first swap an extra time and drops it, as a view that runs twice in a commit.
        twice: bool,
    }

    fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
        if s.twice {
            let _ = InlineSwap::new("swap", s.word.clone()).extend(s.extend).lead(2.0).trail(3.0).build(s.t);
        }
        let swap = InlineSwap::new("swap", s.word.clone()).extend(s.extend).lead(2.0).trail(3.0).build(s.t);
        let other = InlineSwap::new("other", s.other.clone()).role(TextRole::Meta).tone(Tone::Accent).build(s.t);
        col().items_start().child(rune::row().child(swap).child(el().key("after").size(4.0, 4.0))).child(other)
    }

    fn mount_with(t: Theme<'static>, word: &str, extend: bool) -> Runtime<Demo> {
        let state = Demo { t, word: word.into(), other: "Copy".into(), extend, twice: false };
        let mut rt = Runtime::new(state, view, (480.0, 360.0), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt
    }

    fn mount(t: Theme<'static>, word: &str) -> Runtime<Demo> {
        mount_with(t, word, true)
    }

    fn say(rt: &mut Runtime<Demo>, word: &str) {
        rt.update(|s, _| s.word = word.into());
    }

    /// Frames of 1/60 s until nothing moves; how many it took.
    fn settle(rt: &mut Runtime<Demo>) -> usize {
        (0..600).position(|_| !rt.frame(1.0 / 60.0)).expect("it comes to rest")
    }

    fn width(t: Theme, words: &str) -> f32 {
        rune::text::measure(words, &[], t.font(TextRole::Row), None).0
    }

    /// What the layer `layer` of the swap `swap` says, and how opaque it is.
    fn layer(rt: &Runtime<Demo>, swap: &str, layer: &str) -> (String, f32) {
        let l = inside(rt, swap, layer);
        let word = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("word") && e.path.starts_with(&l.path) && e.path != l.path);
        (word.and_then(|w| w.text).unwrap_or_default(), l.opacity)
    }

    #[test]
    fn typography_inline_swap_rests_on_its_word_and_advances_by_exactly_its_width() {
        for t in both() {
            let rt = mount(t, "Explored");
            let (slot, after) = (info(&rt, "swap"), info(&rt, "after"));
            assert_eq!(slot.role, "text");
            assert!((after.rect[0] - slot.rect[0] - (2.0 + width(t, "Explored") + 3.0)).abs() < 0.01, "lead, word and trail, not the ramp");
            assert_eq!(layer(&rt, "swap", "base"), ("Explored".into(), 1.0));
            assert_eq!(layer(&rt, "swap", "in").0, "");
            assert_eq!(layer(&rt, "swap", "out"), (String::new(), 0.0));
        }
    }

    #[test]
    fn typography_inline_swap_inks_come_from_the_role_and_the_tone() {
        for t in both() {
            let rt = mount(t, "Explored");
            let ink = |swap: &str| {
                let l = inside(&rt, swap, "base");
                rt.elements().into_iter().find(|e| e.key.as_deref() == Some("word") && e.path.starts_with(&l.path)).and_then(|e| e.text_color)
            };
            assert_eq!(ink("swap"), Some(t.ink(TextRole::Row)));
            assert_eq!(ink("other"), Some(t.tone(Tone::Accent).fg));
        }
    }

    #[test]
    fn typography_inline_swap_the_old_word_leaves_before_the_new_one_arrives() {
        for t in both() {
            let mut rt = mount(t, "Explored");
            say(&mut rt, "Ran");
            let (mut both_legible, mut out_seen, mut frames) = (0.0f32, false, 0);
            while rt.frame(1.0 / 60.0) && frames < 600 {
                frames += 1;
                let (old, new) = (layer(&rt, "swap", "out"), layer(&rt, "swap", "in"));
                assert_eq!((old.0.as_str(), new.0.as_str()), ("Explored", "Ran"));
                out_seen |= old.1 > 0.1;
                both_legible = both_legible.max(old.1.min(new.1));
            }
            assert!(out_seen && frames >= 5, "the old word is seen going, over {frames} frames");
            assert!(both_legible < 0.25, "the two are never both legible: {both_legible}");
            assert_eq!(layer(&rt, "swap", "in"), ("Ran".into(), 1.0));
            assert_eq!(layer(&rt, "swap", "out").1, 0.0);
            assert!((info(&rt, "swap").rect[2] - (2.0 + width(t, "Ran") + 3.0 + EDGE_X)).abs() < 0.05, "the slot glided to the new word");
        }
    }

    #[test]
    fn typography_inline_swap_its_width_glides_while_the_words_change() {
        let t = both()[0];
        let mut rt = mount(t, "Explored");
        let (from, to) = (info(&rt, "swap").rect[2], 2.0 + width(t, "Ran") + 3.0 + EDGE_X);
        say(&mut rt, "Ran");
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        let mid = info(&rt, "swap").rect[2];
        assert!(mid < from - 0.5 && mid > to + 0.5, "{mid} is between {from} and {to}");
    }

    #[test]
    fn typography_inline_swap_prefix_extend_fades_only_the_suffix() {
        for t in both() {
            let mut rt = mount(t, "Thinking");
            say(&mut rt, "Thinking hard");
            let mut seen_partial = false;
            for _ in 0..3 {
                rt.frame(1.0 / 60.0);
                assert_eq!(layer(&rt, "swap", "base"), ("Thinking".into(), 1.0), "the prefix does not move or fade");
                let (added, op) = layer(&rt, "swap", "in");
                assert_eq!(added, " hard");
                seen_partial |= op > 0.0 && op < 1.0;
            }
            assert!(seen_partial, "the suffix is on its way in");
            settle(&mut rt);
            assert_eq!(layer(&rt, "swap", "in"), (" hard".into(), 1.0));
            assert_eq!(layer(&rt, "swap", "out").1, 0.0, "nothing leaves");
            let (base, tail) = (inside(&rt, "swap", "base").rect, inside(&rt, "swap", "in").rect);
            assert!((tail[0] - (base[0] + base[2])).abs() < 0.05, "the suffix follows the prefix");
        }
    }

    #[test]
    fn typography_inline_swap_prefix_shrink_fades_only_the_suffix_out() {
        let mut rt = mount(both()[0], "Thinking hard");
        say(&mut rt, "Thinking");
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(layer(&rt, "swap", "base"), ("Thinking".into(), 1.0));
        let (gone, op) = layer(&rt, "swap", "out");
        assert_eq!(gone, " hard");
        assert!(op > 0.0 && op < 1.0, "the suffix is on its way out: {op}");
        settle(&mut rt);
        assert_eq!(layer(&rt, "swap", "out").1, 0.0);
        assert_eq!(layer(&rt, "swap", "in").0, "");
    }

    #[test]
    fn typography_inline_swap_without_extend_a_longer_word_is_swapped_whole() {
        let mut rt = mount_with(both()[0], "Thinking", false);
        say(&mut rt, "Thinking hard");
        rt.frame(1.0 / 60.0);
        assert_eq!((layer(&rt, "swap", "out").0.as_str(), layer(&rt, "swap", "in").0.as_str()), ("Thinking", "Thinking hard"));
        assert_eq!(layer(&rt, "swap", "base").0, "");
    }

    #[test]
    fn typography_inline_swap_a_burst_of_updates_shows_only_the_last_word() {
        for t in both() {
            let mut rt = mount(t, "Explored");
            for w in ["Ran", "Edited", "Read", "Done"] {
                say(&mut rt, w);
            }
            let mut every = Vec::new();
            for _ in 0..40 {
                rt.frame(1.0 / 60.0);
                every.extend(rt.elements().into_iter().filter_map(|e| e.text));
            }
            for skipped in ["Ran", "Edited", "Read"] {
                assert!(!every.iter().any(|s| s == skipped), "{skipped} was never built");
            }
            assert_eq!((layer(&rt, "swap", "out").0.as_str(), layer(&rt, "swap", "out").1), ("Explored", 0.0), "the old word has left");
            assert_eq!(layer(&rt, "swap", "in"), ("Done".into(), 1.0), "the last arrived");
        }
    }

    #[test]
    fn typography_inline_swap_under_reduce_motion_the_width_snaps_and_only_the_fades_remain() {
        let t = both()[0];
        let run = |reduced: bool| {
            let mut rt = mount(t, "Explored");
            rt.set_system_reduced_motion(reduced);
            say(&mut rt, "Ran");
            rt.frame(1.0 / 60.0);
            let first = info(&rt, "swap").rect[2];
            let n = settle(&mut rt);
            assert_eq!(layer(&rt, "swap", "in"), ("Ran".into(), 1.0));
            assert_eq!(layer(&rt, "swap", "out").1, 0.0);
            let last = 2.0 + width(t, "Ran") + 3.0 + EDGE_X;
            assert!((info(&rt, "swap").rect[2] - last).abs() < 0.05);
            ((first - last).abs(), n)
        };
        let ((moving_gap, moving), (reduced_gap, reduced)) = (run(false), run(true));
        assert!(moving_gap > 1.0, "the slot is still on its way after a frame: {moving_gap}");
        assert!(reduced_gap < 0.05, "under Reduce motion the slot is the new word's width at once: {reduced_gap}");
        // Rune lets opacity briefly fade under Reduce motion: the dissolve stays, the glide goes.
        assert!(reduced < moving && reduced <= 15, "{reduced} frames against {moving}");
    }

    #[test]
    fn typography_inline_swap_has_one_accessible_name_the_current_word() {
        for t in both() {
            let mut rt = mount(t, "Explored");
            let node = a11y(&rt, "swap").expect("the swap is in the accessibility tree");
            assert_eq!((node["role"].as_str(), node["name"].as_str()), (Some("label"), Some("Explored")), "{node}");
            assert!(a11y(&rt, "layers").is_none() && a11y(&rt, "base").is_none(), "its layers are hidden");
            say(&mut rt, "Ran");
            rt.frame(1.0 / 60.0);
            assert_eq!(
                a11y(&rt, "swap").and_then(|n| n["name"].as_str().map(str::to_owned)).as_deref(),
                Some("Ran"),
                "mid-swap it already names the new word"
            );
            let tree = rt.accessibility_json().to_string();
            assert_eq!(tree.matches("Explored").count(), 0, "the leaving word is not read: {tree}");
            assert_eq!(tree.matches("Ran").count(), 1, "the new word is read once: {tree}");
        }
    }

    #[test]
    fn typography_inline_swap_two_runtimes_with_one_key_stay_independent() {
        let t = both()[0];
        let mut a = mount(t, "Explored");
        let mut b = mount(t, "Ran");
        for _ in 0..3 {
            a.frame(1.0 / 60.0);
            b.frame(1.0 / 60.0);
        }
        assert_eq!(layer(&a, "swap", "base"), ("Explored".into(), 1.0));
        assert_eq!(layer(&b, "swap", "base"), ("Ran".into(), 1.0));
        assert_eq!((layer(&a, "swap", "out").1, layer(&b, "swap", "out").1), (0.0, 0.0), "neither dissolves the other's word");
        say(&mut a, "Done");
        a.frame(1.0 / 60.0);
        b.frame(1.0 / 60.0);
        assert_eq!(layer(&a, "swap", "out").0, "Explored");
        assert_eq!(layer(&b, "swap", "out"), (String::new(), 0.0), "a change dissolves in its own window only");
    }

    #[test]
    fn typography_inline_swap_a_new_runtime_lands_at_rest_on_its_first_frame() {
        let t = both()[0];
        let mut old = mount(t, "Explored");
        say(&mut old, "Ran");
        settle(&mut old);
        let rt = mount(t, "Done");
        assert_eq!(layer(&rt, "swap", "base"), ("Done".into(), 1.0), "the word is simply there");
        assert_eq!(layer(&rt, "swap", "out"), (String::new(), 0.0));
        assert_eq!(layer(&rt, "swap", "in").0, "");
    }

    #[test]
    fn typography_inline_swap_a_view_built_twice_in_one_commit_makes_one_transition() {
        for (from, to) in [("Explored", "Ran"), ("Thinking", "Thinking hard"), ("Thinking hard", "Thinking")] {
            let mut rt = mount(both()[0], from);
            rt.state.twice = true;
            let before = writes();
            say(&mut rt, to);
            rt.frame(1.0 / 60.0);
            assert_eq!(writes() - before, 1, "{from:?} to {to:?}: the fades were started once, not once per build");
            settle(&mut rt);
            assert_eq!(layer(&rt, "swap", "out").1, 0.0);
            assert_eq!(layer(&rt, "swap", "in").1, 1.0);
        }
    }

    #[test]
    fn typography_inline_swap_each_key_keeps_its_own_memory() {
        let mut rt = mount(both()[0], "Explored");
        say(&mut rt, "Ran");
        rt.frame(1.0 / 60.0);
        assert_eq!(layer(&rt, "swap", "out").0, "Explored");
        assert_eq!((layer(&rt, "other", "out").0.as_str(), layer(&rt, "other", "base").0.as_str()), ("", "Copy"), "the other did not move");
        rt.update(|s, _| s.other = "Copy all".into());
        rt.frame(1.0 / 60.0);
        assert_eq!(layer(&rt, "other", "base").0, "Copy", "a longer word keeps its prefix");
        assert_eq!(layer(&rt, "other", "in").0, " all");
        assert_eq!(layer(&rt, "swap", "out").0, "Explored", "and the first was left alone");
    }
}
