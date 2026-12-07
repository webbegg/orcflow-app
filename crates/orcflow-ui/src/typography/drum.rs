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
//! Rune. The memory a roll needs across builds (the words, the reel) is a thread-local
//! shelf keyed by the drum's key: build every drum under a key of its own, and a view
//! that builds drums under ever-new keys keeps at most `MAX_KEPT` of them (the least recently
//! built go first).

use std::cell::RefCell;
use std::collections::HashMap;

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
/// How many drums, or swaps, the memory keeps before it drops the least recently built.
pub(super) const MAX_KEPT: usize = 512;

/// What a keyed component remembers across builds, a bounded map of `key -> memory`: each
/// build clones the memory it found at the start of the commit (`rune::memo::snapshot`, so a
/// view that runs twice in one commit, as layout asks, sees one history), steps the clone and
/// writes it back. Past [`MAX_KEPT`] entries the least recently built three in four are kept.
pub(super) struct Shelf<M> {
    slots: HashMap<String, Slot<M>>,
    tick: u64,
}

#[derive(Default)]
struct Slot<M> {
    used: u64,
    memory: M,
}

impl<M> Default for Shelf<M> {
    fn default() -> Self {
        Self { slots: HashMap::new(), tick: 0 }
    }
}

impl<M: Clone + Default + 'static> Shelf<M> {
    /// Steps the memory of `key` (new and default when unseen) and returns what `step` says.
    pub(super) fn update<R>(&mut self, key: &str, step: impl FnOnce(&mut M) -> R) -> R {
        self.tick += 1;
        let slot = self.slots.entry(key.to_owned()).or_default();
        slot.used = self.tick;
        let mut next = (*rune::memo::snapshot(key, &slot.memory)).clone();
        let out = step(&mut next);
        slot.memory = next;
        self.trim(key);
        out
    }

    fn trim(&mut self, keep: &str) {
        if self.slots.len() <= MAX_KEPT {
            return;
        }
        let mut order: Vec<(u64, String)> = self.slots.iter().filter(|(k, _)| k.as_str() != keep).map(|(k, s)| (s.used, k.clone())).collect();
        order.sort_unstable();
        for (_, k) in order {
            if self.slots.len() <= MAX_KEPT * 3 / 4 {
                break;
            }
            self.slots.remove(&k);
        }
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.slots.len()
    }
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
}

impl Default for Memory {
    fn default() -> Self {
        Self { faces: Vec::new(), target: 0, text: String::new(), reel: Live::new([0.0, 0.0]), seen: false }
    }
}

thread_local! {
    static DRUMS: RefCell<Shelf<Memory>> = RefCell::default();
}

/// Forgets every drum: a test's new window starts with none, as a new app does.
#[cfg(test)]
fn forget_all() {
    DRUMS.with_borrow_mut(|shelf| *shelf = Shelf::default());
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
        m.reel.snap([0.0, 0.0]);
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
            m.reel.set([0.0, -(m.target as f32) * pitch]);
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
        let pitch = line + 2.0 * WORD_PAD;
        let measure = |s: &str| if s.is_empty() { 0.0 } else { rune::text::measure(s, &[], font, None).0 };
        let content_w = if self.text.is_empty() { 0.0 } else { self.lead + measure(&self.text) };
        // Rune sizes the border box: the slot's 1 pt left pad and its trailing pad are inside
        // `slot_w`, and the margins that cancel them leave the layout advance at `content_w`.
        let slot_w = content_w + 1.0 + EDGE_X;

        let (faces, reel) = DRUMS.with_borrow_mut(|shelf| {
            shelf.update(&self.key, |m| {
                advance(m, &self.text, self.extend, pitch);
                (m.faces.clone(), m.reel.clone())
            })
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
            .pl(1.0)
            .ml(-1.0)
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
    }

    fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
        let status = Drum::new("status", s.word.clone()).extend(s.extend).build(s.t);
        let other = Drum::new("other", s.other.clone()).role(TextRole::Meta).tone(Tone::Accent).lead(8.0).build(s.t);
        col().items_start().child(rune::row().child(status).child(el().key("after").size(4.0, 4.0))).child(other)
    }

    fn mount_with(t: Theme<'static>, word: &str, extend: bool) -> Runtime<Demo> {
        forget_all();
        let state = Demo { t, word: word.into(), other: "Idle".into(), extend };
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
        t.font(TextRole::Row).line_px() + 2.0 * WORD_PAD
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
            assert!((after.rect[0] - slot.rect[0] - 1.0 - width(t, "Thinking")).abs() < 0.01, "the mask's padding takes no room");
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
            assert!((lead - 1.0 - 8.0).abs() < 0.01, "the lead sits before the word: {lead}");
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
        let grown = (info(&rt, "status").rect[2] - 1.0 - EDGE_X - from) / (to - from);
        let risen = 1.0 - (face_y(&rt, "status", "face1") - WORD_PAD) / pitch(t);
        assert!(grown > risen, "the slot has grown {grown:.2} of its way while the word has risen {risen:.2}");
        settle(&mut rt);
        assert!((info(&rt, "status").rect[2] - 1.0 - EDGE_X - to).abs() < 0.05);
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
            assert!((info(&rt, "status").rect[2] - 1.0 - EDGE_X - width(t, "Thinking hard")).abs() < 0.05, "the slot grew to it");
            say(&mut rt, "Thinking");
            settle(&mut rt);
            assert!(!has(&rt, "status", "face1"), "and back again the same way");
            assert!((info(&rt, "status").rect[2] - 1.0 - EDGE_X - width(t, "Thinking")).abs() < 0.05);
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
    fn typography_drum_memory_is_bounded_and_drops_the_longest_unbuilt_keys() {
        let mut shelf: Shelf<u8> = Shelf::default();
        for i in 0..MAX_KEPT * 3 {
            shelf.update(&format!("k{i}"), |m| *m = 1);
            assert!(shelf.len() <= MAX_KEPT, "{} kept after {i}", shelf.len());
        }
        shelf.update("keep", |m| *m = 7);
        for i in 0..MAX_KEPT {
            shelf.update("keep", |_| ());
            shelf.update(&format!("n{i}"), |m| *m = 1);
        }
        assert_eq!(shelf.update("keep", |m| *m), 7, "a key in use survives");
    }
}
