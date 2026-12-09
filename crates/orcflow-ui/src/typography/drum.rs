//! Drum: a status word that rises into place while the old one leaves through the top, both
//! at full opacity, softened only by a tight linear mask: the word's line has a few points of
//! pad above and below it, where the mask ramps, and a trailing ramp to the right of it. The
//! slot's width leads: it springs to the new word's width on the frame the roll starts.
//!
//! ```ignore
//! Drum::new("status", "Thinking").role(TextRole::Row).tone(Tone::Accent).build(t)
//! ```
//!
//! - **A new word** rolls up through the mask on an interruptible [`Live`] track, so a change
//!   that arrives mid-roll carries the roll's velocity on instead of restarting it. Words are
//!   kept two changes past the one showing, so an interrupted roll has something to pass.
//! - **A burst of updates** that lands before a frame builds once, so only the last word is
//!   ever built: the old one leaves and the last arrives, none between.
//! - **Prefix-extend** (`"Thinking"` → `"Thinking hard"` and back; on unless `.extend(false)`):
//!   the word stays and only the slot's width glides, uncovering or covering the letters at
//!   its trailing edge.
//! - **Reduce Motion**: Rune lets a travel jump and shortens the slot's glide, so the new word
//!   is simply there.
//! - **Accessibility**: the drum is one `text` named by its current word; the reel, with the
//!   word that is leaving, is hidden from assistive technology.
//!
//! Ported from opencode-ui's `drum.rs` and `roll.rs` (MIT, Copyright (c) 2026 Anomaly; see
//! `NOTICE`), keyed in `new`, themed by [`TextRole`] and [`Tone`], with Reduce Motion left to
//! Rune. The memory a roll needs across builds (the words, the reel) is a shelf the window
//! keeps (`rune::runtime_slot`, which goes with its window, as rune-kit's own components keep
//! theirs), keyed by the drum's key: build every drum of a window under a key of its own. A
//! window's drum therefore starts at rest on its first frame, whatever other windows or earlier
//! runtimes showed under the same key. The shelf forgets by age: once it holds more than
//! `MAX_KEPT` drums, those not built for `STALE_AFTER` of the window's commits go
//! (`rune::runtime_commit_generation` counts them), never one built in the latest commit. A
//! drum in a subtree Rune keeps without building (`memo`) ages like any other, and one that
//! comes back after being forgotten starts at rest instead of rolling.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use rune::{El, Live, Spring, Transition, el, row, text};

use crate::foundations::motion::INSTANT;
use crate::foundations::{TextRole, Theme, Tone};

/// The spring of a roll and of a slot's width: opencode's `ROLL` and `SLIDE`, Motion's
/// `{ visualDuration: 0.30, bounce: 0 }`, which is `Spring::new(0.36, 0.0)`. Under
/// `width_leads` the width runs 0.78 times as long, so it arrives first.
pub(super) const GLIDE: Spring = Spring::new(0.36, 0.0);
/// The pad above and below a word's line, where the mask's vertical ramps live, so a resting
/// word's ascenders and descenders stay opaque (opencode's `WORD_PAD`).
pub(super) const WORD_PAD: f32 = 3.0;
/// The trailing padding that holds the mask's horizontal ramp, so resting text never sits in
/// it (opencode's `EDGE_X`). It takes no room in the layout: it is cancelled by a negative
/// margin.
pub(super) const EDGE_X: f32 = 12.0;
/// How many words past the one showing a drum keeps, for a roll that is interrupted.
const KEEP_BEHIND: i64 = 2;
/// The slot's left pad: a point of room where the mask's horizontal ramp never reaches, so a
/// glyph that overhangs its advance at the word's left edge is not clipped. A negative margin
/// of the same size takes it out of the layout.
const LEFT_PAD: f32 = 1.0;
/// A word's line with its pad above and below: the height of a face's row and the pitch of the
/// reel (opencode's `WORD_PAD` twice).
const PADS: f32 = 2.0 * WORD_PAD;
/// How many drums, or swaps, the shelf holds before it looks for stale ones to forget.
pub(super) const MAX_KEPT: usize = 512;
/// A drum, or swap, not built for this many commits (about ten seconds of animation) is stale
/// once the shelf is over [`MAX_KEPT`].
pub(super) const STALE_AFTER: u64 = 600;

/// What a window's keyed components of one kind remember across builds, a map of
/// `key -> memory`: each build clones the memory it found at the start of the commit (`rune::memo::snapshot`, so a
/// view that runs twice in one commit, as layout asks, sees one history), steps the clone and
/// writes it back. Over [`MAX_KEPT`] entries, at most once per commit, entries not built for
/// [`STALE_AFTER`] commits are forgotten: none that this commit built.
pub(super) struct Shelf<M> {
    slots: HashMap<String, Slot<M>>,
    /// The commit that last looked for stale entries.
    trimmed: Option<u64>,
}

#[derive(Default)]
struct Slot<M> {
    /// The commit that last built it.
    used: u64,
    memory: M,
}

impl<M> Default for Shelf<M> {
    fn default() -> Self {
        Self { slots: HashMap::new(), trimmed: None }
    }
}

impl<M: Clone + Default + 'static> Shelf<M> {
    /// Steps the memory of `key` in the shelf of the window being built (new and default when
    /// unseen) and returns what `step` says. Outside a window's build (a unit test) the shelf
    /// is one Rune keeps for the thread.
    pub(super) fn update<R>(key: &str, step: impl FnOnce(&mut M) -> R) -> R {
        // `runtime_slot` and `runtime_commit_generation` are `#[doc(hidden)]` at the pinned
        // Rune, as is every way to name the window a view is built in; rune-kit keeps its own
        // components' memory in them (anomalyco/rune#4058). A Rune bump fails to compile, not
        // silently, if they go.
        let shelf = rune::runtime_slot(Self::default, None);
        let mut shelf = shelf.borrow_mut();
        shelf.update_at(rune::runtime_commit_generation(), key, step)
    }

    /// [`Self::update`] in this shelf, in the window's commit `now`.
    pub(super) fn update_at<R>(&mut self, now: u64, key: &str, step: impl FnOnce(&mut M) -> R) -> R {
        let slot = self.slots.entry(key.to_owned()).or_default();
        slot.used = now;
        // The snapshot's scope is the commit, and a commit is one window's.
        let mut next = (*rune::memo::snapshot(key, &slot.memory)).clone();
        let out = step(&mut next);
        slot.memory = next;
        if self.slots.len() > MAX_KEPT && self.trimmed != Some(now) {
            self.trimmed = Some(now);
            self.slots.retain(|_, s| now.saturating_sub(s.used) < STALE_AFTER);
        }
        out
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.slots.len()
    }
}

/// Which transitions have written their [`Live`]s. A `Live` is an `Arc`-shared handle, so the
/// clone a build steps writes to the same source as the memory it was cloned from; a view that
/// runs twice in one commit steps two clones of one snapshot to the same transition, and this
/// (shared in the same way, so it is the one thing the clones agree on) lets the first write it
/// and the second find it written.
#[derive(Clone, Default)]
pub(super) struct Applied(Rc<Cell<u64>>);

impl Applied {
    /// True the first time it is asked about transition number `step` (they count up from 1).
    pub(super) fn once(&self, step: u64) -> bool {
        let first = step > self.0.get();
        if first {
            self.0.set(step);
            #[cfg(test)]
            WRITES.with(|n| n.set(n.get() + 1));
        }
        first
    }
}

#[cfg(test)]
thread_local! {
    /// How many transitions have written their `Live`s on this thread.
    static WRITES: Cell<u32> = const { Cell::new(0) };
}

/// How many transitions have written their `Live`s on this thread so far.
#[cfg(test)]
pub(super) fn writes() -> u32 {
    WRITES.with(Cell::get)
}

#[derive(Clone)]
struct Memory {
    /// The words on the reel, by position: the current one last.
    faces: Vec<(i64, String)>,
    /// The position of the current word.
    target: i64,
    text: String,
    /// Where the reel is: `[0, -target * pitch]`, the offset an interrupted roll carries on.
    reel: Live<[f32; 2]>,
    seen: bool,
    /// How many times the reel was written (the first word and each roll).
    step: u64,
    applied: Applied,
}

impl Default for Memory {
    fn default() -> Self {
        Self { faces: Vec::new(), target: 0, text: String::new(), reel: Live::new([0.0, 0.0]), seen: false, step: 0, applied: Applied::default() }
    }
}

/// True when `old` and `new` are one a prefix of the other (`"Thinking"` and `"Thinking
/// hard"`, `"a.rs"` and `"a.rs, b.rs"`), ignoring outer space: the word stays and its width
/// glides.
fn prefix_related(old: &str, new: &str) -> bool {
    let (a, b) = (old.trim(), new.trim());
    !a.is_empty() && !b.is_empty() && (a.starts_with(b) || b.starts_with(a))
}

/// Takes `text` into the memory: the first one lands, an extension edits the current word in
/// place, anything else is a new word on the reel and the reel's new target.
fn advance(m: &mut Memory, text: &str, extend: bool, pitch: f32) {
    if !m.seen {
        m.seen = true;
        m.target = 0;
        m.text = text.to_owned();
        m.faces = vec![(0, text.to_owned())];
        m.step += 1;
        if m.applied.once(m.step) {
            m.reel.snap([0.0, 0.0]);
        }
    } else if m.text != text {
        let related = extend && prefix_related(&m.text, text);
        m.text = text.to_owned();
        if related {
            if let Some(face) = m.faces.iter_mut().find(|(p, _)| *p == m.target) {
                face.1 = text.to_owned();
            }
        } else {
            m.target += 1;
            m.faces.push((m.target, text.to_owned()));
            let oldest = m.target - KEEP_BEHIND;
            m.faces.retain(|(p, _)| *p >= oldest);
            m.step += 1;
            if m.applied.once(m.step) {
                m.reel.set([0.0, -(m.target as f32) * pitch]);
            }
        }
    }
}

/// `Drum::new("status", "Thinking").build(t)`: a word that rises into place in a slot as wide
/// as it, sized to its line and a few points of mask pad (which take no room).
pub struct Drum {
    key: String,
    text: String,
    role: TextRole,
    tone: Option<Tone>,
    lead: f32,
    extend: bool,
    shrink: bool,
}

impl Drum {
    pub fn new(key: impl Into<String>, text: impl Into<String>) -> Self {
        Self { key: key.into(), text: text.into(), role: TextRole::Row, tone: None, lead: 0.0, extend: true, shrink: false }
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

    /// A gap, in points, before the word inside the slot, which opens and closes with it:
    /// room for a heading beside the word that is not there while it is empty.
    pub fn lead(mut self, points: f32) -> Self {
        self.lead = points.max(0.0);
        self
    }

    /// Whether a word that only gains or loses letters at its end (`"Thinking"` →
    /// `"Thinking hard"`) stays put while its slot glides (on, the default), or rolls like any
    /// other change.
    pub fn extend(mut self, on: bool) -> Self {
        self.extend = on;
        self
    }

    /// Lets the slot shrink below its word, which then truncates with a fade: a status in a
    /// row that can be narrow.
    pub fn shrink(mut self, on: bool) -> Self {
        self.shrink = on;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let font = t.font(self.role);
        let ink = self.tone.map_or_else(|| t.ink(self.role), |x| t.tone(x).fg);
        let line = font.line_px();
        let pitch = line + PADS;
        let measure = |s: &str| if s.is_empty() { 0.0 } else { rune::text::measure(s, &[], font, None).0 };
        let content_w = if self.text.is_empty() { 0.0 } else { self.lead + measure(&self.text) };
        // Rune sizes the border box: the slot's left pad and its trailing pad are inside
        // `slot_w`, and the margins that cancel them leave the layout advance at `content_w`.
        let slot_w = content_w + LEFT_PAD + EDGE_X;

        let (faces, reel) = Shelf::update(&self.key, |m: &mut Memory| {
            advance(m, &self.text, self.extend, pitch);
            (m.faces.clone(), m.reel.clone())
        });

        let mut strip = el()
            .key("reel")
            .pin(Some(1.0), Some(0.0), Some(EDGE_X), None)
            .h(pitch)
            .frame_motion(INSTANT)
            .live_offset(reel.smooth_with(GLIDE))
            .transition(Transition::identity())
            .a11y_hidden();

        for (p, words) in &faces {
            let word = text(words.clone()).key("word").font(font).color(ink);
            let word = if self.shrink { word.shrink().min_w(0.0).truncate_fade() } else { word };
            let face = row().key(format!("face{p}")).h(line).center_y().transition(Transition::none());
            let y = *p as f32 * pitch + WORD_PAD;
            let face = if self.shrink { face.pin(Some(self.lead), Some(y), Some(0.0), None) } else { face.absolute(self.lead, y).w(measure(words)) };
            strip = strip.child(face.child(word));
        }

        let slot = row()
            .key(self.key)
            .role("text")
            .label(self.text)
            .w(slot_w)
            .h(pitch)
            .mt(-WORD_PAD)
            .mb(-WORD_PAD)
            .pl(LEFT_PAD)
            .ml(-LEFT_PAD)
            .pr(EDGE_X)
            .mr(-EDGE_X)
            .motion(GLIDE)
            .width_leads()
            .animated_changes()
            .clip_fade_linear(0.0, WORD_PAD, EDGE_X, WORD_PAD)
            .child(strip);
        if self.shrink { slot.shrink().min_w(0.0) } else { slot }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info, inside};
    use rune::{Cx, Env, Runtime, col};

    /// What a test window holds: the theme, a drum's word and another drum's.
    struct Demo {
        t: Theme<'static>,
        word: String,
        other: String,
        extend: bool,
        /// Builds the first drum an extra time and drops it, as a view that runs twice in a commit.
        twice: bool,
    }

    fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
        if s.twice {
            let _ = Drum::new("status", s.word.clone()).extend(s.extend).build(s.t);
        }
        let status = Drum::new("status", s.word.clone()).extend(s.extend).build(s.t);
        let other = Drum::new("other", s.other.clone()).role(TextRole::Meta).tone(Tone::Accent).lead(8.0).build(s.t);
        col().items_start().child(rune::row().child(status).child(el().key("after").size(4.0, 4.0))).child(other)
    }

    fn mount_with(t: Theme<'static>, word: &str, extend: bool) -> Runtime<Demo> {
        let state = Demo { t, word: word.into(), other: "Idle".into(), extend, twice: false };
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

    fn pitch(t: Theme) -> f32 {
        t.font(TextRole::Row).line_px() + PADS
    }

    /// Where the face keyed `face` is in the drum keyed `key`, from the top of its slot.
    fn face_y(rt: &Runtime<Demo>, key: &str, face: &str) -> f32 {
        inside(rt, key, face).rect[1] - info(rt, key).rect[1]
    }

    fn has(rt: &Runtime<Demo>, key: &str, face: &str) -> bool {
        let p = info(rt, key).path;
        rt.elements().iter().any(|e| e.key.as_deref() == Some(face) && e.path.starts_with(&p))
    }

    fn texts(rt: &Runtime<Demo>) -> Vec<String> {
        rt.elements().into_iter().filter_map(|e| e.text).collect()
    }

    #[test]
    fn typography_drum_rests_on_its_word_and_advances_by_exactly_its_width() {
        for t in both() {
            let rt = mount(t, "Thinking");
            let (slot, after) = (info(&rt, "status"), info(&rt, "after"));
            assert_eq!(slot.role, "text");
            assert!((after.rect[0] - slot.rect[0] - LEFT_PAD - width(t, "Thinking")).abs() < 0.01, "the mask's padding takes no room");
            assert_eq!(slot.rect[3], pitch(t), "a line and its two pads");
            assert!((face_y(&rt, "status", "face0") - WORD_PAD).abs() < 0.01);
            assert_eq!(inside(&rt, "status", "face0").rect[2], width(t, "Thinking"));
            assert_eq!(inside(&rt, "status", "word").text.as_deref(), Some("Thinking"));
        }
    }

    #[test]
    fn typography_drum_inks_come_from_the_role_and_the_tone() {
        for t in both() {
            let rt = mount(t, "Thinking");
            assert_eq!(inside(&rt, "status", "word").text_color, Some(t.ink(TextRole::Row)));
            assert_eq!(inside(&rt, "other", "word").text_color, Some(t.tone(Tone::Accent).fg));
            let lead = inside(&rt, "other", "face0").rect[0] - info(&rt, "other").rect[0];
            assert!((lead - LEFT_PAD - 8.0).abs() < 0.01, "the lead sits before the word: {lead}");
        }
    }

    #[test]
    fn typography_drum_a_new_word_rises_into_place_and_the_old_one_leaves_above() {
        for t in both() {
            let mut rt = mount(t, "Thinking");
            say(&mut rt, "Reading");
            for _ in 0..4 {
                rt.frame(1.0 / 60.0);
            }
            let mid = face_y(&rt, "status", "face1");
            assert!(mid > WORD_PAD + 0.5 && mid < WORD_PAD + pitch(t), "the new word is on its way up: {mid}");
            let frames = settle(&mut rt);
            assert!(frames >= 3, "it takes time: {frames} frames");
            assert!((face_y(&rt, "status", "face1") - WORD_PAD).abs() < 0.05, "the new word rests in place");
            assert!(face_y(&rt, "status", "face0") < 0.0, "the old word left through the top");
            assert_eq!(inside(&rt, "status", "word").opacity, 1.0, "words stay opaque: the linear mask softens them");
            assert!(info(&rt, "status").clips, "a mask holds the roll inside its slot");
        }
    }

    #[test]
    fn typography_drum_its_width_leads_the_roll() {
        let t = both()[0];
        let mut rt = mount(t, "Hi");
        say(&mut rt, "Thinking about it");
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        let (from, to) = (width(t, "Hi"), width(t, "Thinking about it"));
        let grown = (info(&rt, "status").rect[2] - LEFT_PAD - EDGE_X - from) / (to - from);
        let risen = 1.0 - (face_y(&rt, "status", "face1") - WORD_PAD) / pitch(t);
        assert!(grown > risen, "the slot has grown {grown:.2} of its way while the word has risen {risen:.2}");
        settle(&mut rt);
        assert!((info(&rt, "status").rect[2] - LEFT_PAD - EDGE_X - to).abs() < 0.05);
    }

    #[test]
    fn typography_drum_prefix_extend_only_the_width_moves() {
        for t in both() {
            let mut rt = mount(t, "Thinking");
            say(&mut rt, "Thinking hard");
            rt.frame(1.0 / 60.0);
            assert_eq!(face_y(&rt, "status", "face0"), WORD_PAD, "the word stays where it is");
            assert!(!has(&rt, "status", "face1"), "no second word rolls in");
            settle(&mut rt);
            assert_eq!(inside(&rt, "status", "word").text.as_deref(), Some("Thinking hard"));
            assert!((info(&rt, "status").rect[2] - LEFT_PAD - EDGE_X - width(t, "Thinking hard")).abs() < 0.05, "the slot grew to it");
            say(&mut rt, "Thinking");
            settle(&mut rt);
            assert!(!has(&rt, "status", "face1"), "and back again the same way");
            assert!((info(&rt, "status").rect[2] - LEFT_PAD - EDGE_X - width(t, "Thinking")).abs() < 0.05);
        }
    }

    #[test]
    fn typography_drum_without_extend_a_longer_word_rolls_like_any_other() {
        let mut rt = mount_with(both()[0], "Thinking", false);
        say(&mut rt, "Thinking hard");
        rt.frame(1.0 / 60.0);
        assert!(has(&rt, "status", "face1"), "it rolls in as a second word");
    }

    #[test]
    fn typography_drum_a_burst_of_updates_shows_only_the_last_word() {
        for t in both() {
            let mut rt = mount(t, "Thinking");
            for w in ["Reading", "Editing", "Running", "Done"] {
                say(&mut rt, w);
            }
            rt.frame(1.0 / 60.0);
            let seen = texts(&rt);
            for skipped in ["Reading", "Editing", "Running"] {
                assert!(!seen.iter().any(|s| s == skipped), "{skipped} was never built: {seen:?}");
            }
            settle(&mut rt);
            assert_eq!(inside(&rt, "status", "face1").rect[2], width(t, "Done"));
            assert!((face_y(&rt, "status", "face1") - WORD_PAD).abs() < 0.05, "the last word rests in place");
            assert!(face_y(&rt, "status", "face0") < 0.0, "the first has left");
        }
    }

    #[test]
    fn typography_drum_keeps_only_the_words_an_interrupted_roll_can_pass() {
        let mut rt = mount(both()[0], "A");
        for w in ["B", "C", "D", "E"] {
            say(&mut rt, w);
            settle(&mut rt);
        }
        let seen = texts(&rt);
        assert!(!seen.iter().any(|s| s == "A" || s == "B"), "only the last three words stay: {seen:?}");
        assert!(["C", "D", "E"].iter().all(|w| seen.iter().any(|s| s == w)));
    }

    #[test]
    fn typography_drum_under_reduce_motion_the_new_word_lands_with_no_roll() {
        let frames = |reduced: bool| {
            let mut rt = mount(both()[0], "Thinking");
            rt.set_system_reduced_motion(reduced);
            say(&mut rt, "Reading");
            let n = settle(&mut rt);
            assert!((face_y(&rt, "status", "face1") - WORD_PAD).abs() < 0.05);
            n
        };
        let (moving, reduced) = (frames(false), frames(true));
        assert!(reduced <= 3, "it settles at once: {reduced} frames");
        assert!(reduced < moving, "against {moving} frames when moving");

        let mut rt = mount(both()[0], "Thinking");
        rt.set_system_reduced_motion(true);
        say(&mut rt, "Reading");
        rt.frame(1.0 / 60.0);
        let y = face_y(&rt, "status", "face1");
        assert!((y - WORD_PAD).abs() < 0.05, "no word is caught half way up: {y}");
    }

    #[test]
    fn typography_drum_has_one_accessible_name_the_current_word() {
        for t in both() {
            let mut rt = mount(t, "Thinking");
            let node = a11y(&rt, "status").expect("the drum is in the accessibility tree");
            assert_eq!((node["role"].as_str(), node["name"].as_str()), (Some("label"), Some("Thinking")), "{node}");
            assert!(a11y(&rt, "reel").is_none() && a11y(&rt, "face0").is_none(), "its parts are hidden");
            say(&mut rt, "Reading");
            rt.frame(1.0 / 60.0);
            let node = a11y(&rt, "status").expect("still there");
            assert_eq!(node["name"].as_str(), Some("Reading"), "mid-roll it already names the new word");
            let tree = rt.accessibility_json().to_string();
            assert_eq!(tree.matches("Thinking").count(), 0, "the leaving word is not read: {tree}");
            assert_eq!(tree.matches("Reading").count(), 1, "the new word is read once: {tree}");
        }
    }

    #[test]
    fn typography_drum_each_key_keeps_its_own_memory() {
        let mut rt = mount(both()[0], "Thinking");
        say(&mut rt, "Reading");
        rt.frame(1.0 / 60.0);
        assert!(has(&rt, "status", "face1") && !has(&rt, "other", "face1"), "only the drum that changed rolled");
        rt.update(|s, _| s.other = "Busy".into());
        rt.frame(1.0 / 60.0);
        assert!(has(&rt, "other", "face1"), "the other rolls on its own");
        assert!(has(&rt, "status", "face1") && !has(&rt, "status", "face2"), "and the first was left alone");
    }

    #[test]
    fn typography_drum_two_runtimes_with_one_key_stay_independent() {
        let t = both()[0];
        let mut a = mount(t, "Thinking");
        let mut b = mount(t, "Reading");
        for _ in 0..3 {
            a.frame(1.0 / 60.0);
            b.frame(1.0 / 60.0);
        }
        assert!(!has(&a, "status", "face1") && !has(&b, "status", "face1"), "neither saw the other's word as a change");
        assert_eq!(inside(&a, "status", "word").text.as_deref(), Some("Thinking"));
        assert_eq!(inside(&b, "status", "word").text.as_deref(), Some("Reading"));
        say(&mut a, "Done");
        a.frame(1.0 / 60.0);
        b.frame(1.0 / 60.0);
        assert!(has(&a, "status", "face1") && !has(&b, "status", "face1"), "a change rolls in its own window only");
    }

    #[test]
    fn typography_drum_a_new_runtime_lands_at_rest_on_its_first_frame() {
        let t = both()[0];
        let mut old = mount(t, "Thinking");
        say(&mut old, "Reading");
        settle(&mut old);
        let rt = mount(t, "Done");
        assert!(!has(&rt, "status", "face1"), "no word rolls in on a window's first frame");
        assert!((face_y(&rt, "status", "face0") - WORD_PAD).abs() < 0.01, "it is at rest");
        assert_eq!(inside(&rt, "status", "word").text.as_deref(), Some("Done"));
    }

    #[test]
    fn typography_drum_a_view_built_twice_in_one_commit_makes_one_transition() {
        let mut rt = mount(both()[0], "Thinking");
        rt.state.twice = true;
        let before = writes();
        say(&mut rt, "Reading");
        rt.frame(1.0 / 60.0);
        assert_eq!(writes() - before, 1, "the reel was sent to the new word once, not once per build");
        assert!(has(&rt, "status", "face1") && !has(&rt, "status", "face2"), "one word rolled in");
        settle(&mut rt);
        assert!((face_y(&rt, "status", "face1") - WORD_PAD).abs() < 0.05);
    }

    #[test]
    fn typography_drum_a_windows_memory_goes_with_it() {
        type Kept = std::rc::Weak<std::cell::RefCell<Shelf<Memory>>>;
        struct Probe {
            t: Theme<'static>,
            shelf: std::cell::RefCell<Kept>,
        }
        fn probe(s: &Probe, _: &mut Cx<Probe>) -> El {
            let drum = Drum::new("status", "Thinking").build(s.t);
            *s.shelf.borrow_mut() = Rc::downgrade(&rune::runtime_slot(Shelf::<Memory>::default, None));
            drum
        }
        let t = both()[0];
        let mut rt = Runtime::new(Probe { t, shelf: Default::default() }, probe, (240.0, 120.0), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        let shelf = rt.state.shelf.borrow().clone();
        assert_eq!(shelf.upgrade().map(|s| s.borrow().len()), Some(1), "the window's shelf holds its drum");
        drop(rt);
        assert!(shelf.upgrade().is_none(), "and goes with the window");
    }

    #[test]
    fn typography_drum_and_a_swap_under_one_key_keep_their_own_memory() {
        struct Pair {
            t: Theme<'static>,
            count: String,
        }
        fn pair(s: &Pair, _: &mut Cx<Pair>) -> El {
            let drum = Drum::new("k", "Thinking").build(s.t);
            let swap = super::super::inline_swap::InlineSwap::new("k", s.count.clone()).build(s.t);
            col().child(col().key("a").child(drum)).child(col().key("b").child(swap))
        }
        let t = both()[0];
        let mut rt = Runtime::new(Pair { t, count: "3 files".into() }, pair, (480.0, 360.0), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt.update(|s, _| s.count = "4 files".into());
        rt.frame(1.0 / 60.0);
        let drum = info(&rt, "a").path;
        let rolled = rt.elements().iter().any(|e| e.key.as_deref() == Some("face1") && e.path.starts_with(&drum));
        assert!(!rolled, "the swap's new words did not roll the drum");
        assert_eq!(inside(&rt, "a", "word").text.as_deref(), Some("Thinking"));
    }

    #[test]
    fn typography_drum_memory_is_kept_per_key() {
        let mut shelf: Shelf<u8> = Shelf::default();
        shelf.update_at(1, "k", |m| *m = 7);
        assert_eq!(shelf.update_at(1, "j", |m| *m), 0, "another key starts with nothing");
        assert_eq!(shelf.update_at(2, "k", |m| *m), 7, "and the first kept its own");
    }

    #[test]
    fn typography_drum_memory_forgets_keys_unbuilt_for_a_while_and_never_one_in_use() {
        let mut shelf: Shelf<u8> = Shelf::default();
        let first = 10;
        shelf.update_at(first, "keep", |m| *m = 7);
        for i in 0..MAX_KEPT * 3 {
            shelf.update_at(first, &format!("k{i}"), |m| *m = 1);
        }
        assert_eq!(shelf.len(), MAX_KEPT * 3 + 1, "every key the latest commit built stays, past the bound");
        shelf.update_at(first + STALE_AFTER - 1, "keep", |_| ());
        assert_eq!(shelf.len(), MAX_KEPT * 3 + 1, "not stale yet");
        shelf.update_at(first + STALE_AFTER, "keep", |_| ());
        assert_eq!(shelf.len(), 1, "those not built for a while went");
        assert_eq!(shelf.update_at(first + STALE_AFTER + 1, "keep", |m| *m), 7, "the one still built survives");
    }
}
