//! ToolCall: one tool call's row, and what it opens to.
//!
//! Ported from opencode-rune's session-view `tools/mod.rs` (`trigger`, `disclosure`, `Phase`;
//! MIT, Copyright (c) 2026 Anomaly; see `NOTICE`) and its `disclosure.rs`, with its session
//! model cut: the call takes plain data, the app draws the body, and what is open is the
//! app's. Without the source's shutting ghosts (D21): a shut call mounts no body.
//!
//! ```ignore
//! ToolCall::new("read-3", "Read")
//!     .subject("src/main.rs")
//!     .phase(Phase::Running)
//!     .open(app.open.contains("read-3"))
//!     .body(listing)                       // the app's element, drawn while open
//!     .on_toggle(|s: &mut App, open, _| s.set_open("read-3", open))
//!     .build(t)
//! ```
//!
//! - **The row** is a 28 pt trigger ([`TRIGGER_H`](super::TRIGGER_H)): the tool's *title* in the
//!   muted ink, its *subject* (a path, a pattern, a command) bright, fade-truncated and on one
//!   line, optional `key=value` *arguments*, a muted *count* ("· 12 matches"), a [`Tag`] and a
//!   `×N` [`RepeatBadge`] for a call made again and again. The words give way to the arrow.
//! - **Phases**: [`Phase::Pending`] and [`Phase::Running`] shimmer the title
//!   (`feedback::ShimmerText`); [`Phase::Stopped`] (a call its turn ended before it finished)
//!   never does, so an idle window draws nothing that moves; [`Phase::Errored`] wears a danger
//!   "Failed" tag unless the app gave its own (an app that keeps the error's text uses
//!   [`ToolError`](super::ToolError)).
//! - **The arrow** (`elements::DisclosureArrow`) shows on hover or keyboard focus, and stays
//!   while open (`style::hover_reveal`; always shown where the pointer cannot hover).
//! - **Open**: the app's body sits [`BODY_INSET`](super::BODY_INSET) in from the row's start,
//!   under it. The app holds `open`; [`on_toggle`](ToolCall::on_toggle) asks for the state the
//!   press wants. A call with no `on_toggle` has nothing to open: a still row, no arrow, no body.
//! - **Accessibility**: the trigger is one `button` named by the title and the subject, reading
//!   expanded or collapsed (Enter and Space press it), busy while it runs, described by its phase ("Running", "Stopped",
//!   "Failed"; none once completed). The words inside it are hidden from the tree; a tag and a
//!   badge keep their own names. A still row is a `group` with the same name.
//! - **Direction**: rows lay out from the line's start, so the arrow ends it at the left in a
//!   right-to-left locale, and the body hangs from the right (the crate's `flow`).
//! - **One line**: a subject and each argument are one line of at most [`LINE_MAX`] characters:
//!   lines are joined and runs of whitespace are one space each (`grep "a  b"` reads
//!   `grep "a b"`, in the row and in the button's name), and what is longer is cut on a
//!   character, a `…` in place of the rest, before it reaches the text shaper.
//! - **Reduce Motion**: the arrow's reveal lands at once when the view says
//!   [`reduced_motion`](ToolCall::reduced_motion) (its turn is a spring, which Rune shortens
//!   itself); the shimmer rests.
//!
//! Keyed `<key>`; parts `<key>-trigger` (the button), `<key>-words`, `<key>-title`,
//! `<key>-subject`, `<key>-arg-<i>`, `<key>-count`, `<key>-tag`, `<key>-repeat`, `<key>-arrow`
//! and `<key>-body`. Stateless. Cut from opencode: the per-tool dispatch and its rows (read,
//! search, fetch, skill and generic lists), the side-panel and `</>` action buttons, the code
//! subject's link, Code Mode's namespace chip, and measuring a subject to move it into the body
//! when the row cuts it.

use rune::{Direction, El, Tx, col, el, row, text};
use sleipnir_i18n::t;
use sleipnir_ui::elements::{DisclosureArrow, Tag};
use sleipnir_ui::feedback::ShimmerText;
use sleipnir_ui::focus::FocusExt;
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme, Tone, motion};
use sleipnir_ui::style::{align_baseline, hover_reveal};

use super::{BODY_TOP, RepeatBadge, TRIGGER_H, WORDS_GAP, inset};
use crate::card::plain::{LINE_MAX, one_line_max};
use crate::{flow, rtl};
use sleipnir_i18n::one_or_other;

/// The room the arrow takes at the end of the row: its glyph with space around.
const ARROW_BOX: f32 = SPACE.xl;

/// Where a call is in its run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The model is still writing the call: its title shimmers.
    Pending,
    /// The call is running: its title shimmers.
    Running,
    /// Pending or running when its turn ended: it never finished, and never shimmers.
    Stopped,
    Completed,
    /// The call failed.
    Errored,
}

impl Phase {
    /// Still under way: its title shimmers and it reads as busy.
    pub const fn busy(self) -> bool {
        matches!(self, Phase::Pending | Phase::Running)
    }

    /// What assistive technology is told of the phase; nothing for a completed call.
    fn word(self) -> Option<&'static str> {
        match self {
            Phase::Pending => Some(t!("chat.tool.pending")),
            Phase::Running => Some(t!("chat.tool.running")),
            Phase::Stopped => Some(t!("chat.tool.stopped")),
            Phase::Errored => Some(t!("chat.tool.failed")),
            Phase::Completed => None,
        }
    }
}

/// "1 match", "12 matches": what a search found, as the count after a call's subject says it.
pub fn matches_label(n: usize) -> String {
    one_or_other(n, || t!("chat.tool.matches.one", n = n), || t!("chat.tool.matches.other", n = n))
}

/// What pressing the trigger does, given whether the call is open now.
type OnToggle = Box<dyn FnOnce(El, bool) -> El>;

/// `ToolCall::new("read-3", "Read").subject("src/main.rs").build(t)`.
pub struct ToolCall {
    key: String,
    title: String,
    subject: Option<String>,
    code: bool,
    args: Vec<String>,
    count: Option<usize>,
    tag: Option<(String, Tone)>,
    repeat: u32,
    phase: Phase,
    open: bool,
    body: Option<El>,
    on_toggle: Option<OnToggle>,
    reduced: bool,
}

impl ToolCall {
    /// A call keyed `key` whose tool is called `title` ("Read", "Run command").
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            subject: None,
            code: false,
            args: Vec::new(),
            count: None,
            tag: None,
            repeat: 0,
            phase: Phase::Completed,
            open: false,
            body: None,
            on_toggle: None,
            reduced: false,
        }
    }

    /// What the call worked on: a path, a pattern, a command. Shown bright, on one line, fading
    /// where the row runs out. Its lines are joined and its runs of whitespace are one space each
    /// (`grep "a  b"` reads `grep "a b"`, in the row and in the button's name), and it keeps at
    /// most [`LINE_MAX`] characters, the cut marked by a `…`.
    ///
    /// [`LINE_MAX`]: crate::card::plain::LINE_MAX
    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    /// The subject is code (a shell command): set in the code font, always left to right.
    pub fn code(mut self, code: bool) -> Self {
        self.code = code;
        self
    }

    /// Arguments after the subject, each `key=value`, bright, on one line each: as the
    /// [subject](Self::subject), whitespace runs collapse to one space and each keeps at most
    /// [`LINE_MAX`](crate::card::plain::LINE_MAX) characters.
    pub fn args(mut self, args: impl IntoIterator<Item = String>) -> Self {
        self.args = args.into_iter().collect();
        self
    }

    /// How many matches a search found: "· 12 matches", muted, after the words.
    pub fn count(mut self, n: usize) -> Self {
        self.count = Some(n);
        self
    }

    /// A [`Tag`] at the end of the words: how a command ended, say.
    pub fn tag(mut self, label: impl Into<String>, tone: Tone) -> Self {
        self.tag = Some((label.into(), tone));
        self
    }

    /// The call was made `n` times in a row: a `×N` badge when `n` is over one.
    pub fn repeat(mut self, n: u32) -> Self {
        self.repeat = n;
        self
    }

    /// Where the call is in its run (completed unless said).
    pub fn phase(mut self, phase: Phase) -> Self {
        self.phase = phase;
        self
    }

    /// Whether the app holds this call open: its body shows.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// What the call opens to, drawn under the row while [`open`](Self::open): the app's own
    /// element (a console, a diff, a list).
    pub fn body(mut self, body: El) -> Self {
        self.body = Some(body);
        self
    }

    /// Lets the call open, and what pressing its trigger (or Enter or Space on it) does: `f`
    /// gets the state the call should take (`open`), which the app holds and passes back with
    /// [`open`](Self::open). Without it the call has nothing to open.
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.on_toggle = Some(Box::new(move |trigger, open| trigger.on_press(move |s: &mut S, tx: &mut Tx| f(s, !open, tx))));
        self
    }

    /// Under Reduce Motion the arrow shows and hides at once instead of fading: a view passes
    /// `cx.is_reduced_motion()`.
    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced = reduced;
        self
    }

    pub fn build(self, t: Theme) -> El {
        self.build_in(t, rtl())
    }

    /// [`build`](Self::build) for a locale that runs right to left (`rtl`) or not.
    fn build_in(self, t: Theme, rtl: bool) -> El {
        let Self { key, title, subject, code, args, count, tag, repeat, phase, open, body, on_toggle, reduced } = self;
        let part = |name: &str| format!("{key}-{name}");
        let reveal = if reduced { motion::INSTANT } else { motion::HOVER_REVEAL };
        let font = t.font(TextRole::Row);
        let numbers = t.tabular(font);
        let subject = subject.map(|s| one_line_max(&s, LINE_MAX)).filter(|s| !s.is_empty());
        let name = match &subject {
            Some(subject) => format!("{title} {subject}"),
            None => title.clone(),
        };

        // The title shimmers while the call is under way; either way the button names it.
        let title_el =
            if phase.busy() { ShimmerText::new(part("title"), title).build(t) } else { text(title).key(part("title")).font(font).color(t.muted()) };
        let mut words = row().key(part("words")).gap(WORDS_GAP).center_y().shrink().min_w(0.0).child(title_el.a11y_hidden());
        if let Some(subject) = subject {
            let face = if code { t.font(TextRole::Code) } else { numbers };
            // A command reads left to right in any window; a path or a pattern reads its own way.
            let dir = if code { Direction::Ltr } else { Direction::Auto };
            let words_of = text(subject).key(part("subject")).dir(dir).font(face).color(t.text()).truncate_fade().shrink().min_w(0.0);
            words = words.child((if code { align_baseline(words_of, font, face) } else { words_of }).a11y_hidden());
        }
        for (i, arg) in args.into_iter().enumerate() {
            let arg = one_line_max(&arg, LINE_MAX);
            if !arg.is_empty() {
                words = words.child(
                    text(arg).key(part(&format!("arg-{i}"))).dir(Direction::Auto).font(numbers).color(t.text()).truncate_fade().shrink().min_w(0.0),
                );
            }
        }
        if let Some(n) = count {
            words = words.child(text(format!("· {}", matches_label(n))).key(part("count")).font(numbers).color(t.muted()));
        }
        let tag = tag.or_else(|| (phase == Phase::Errored).then(|| (t!("chat.tool.failed").to_owned(), Tone::Danger)));
        if let Some((label, tone)) = tag {
            words = words.child(Tag::new(label).tone(tone).build(t).key(part("tag")));
        }
        if repeat > 1 {
            words = words.child(RepeatBadge::new(part("repeat"), repeat).build(t));
        }

        let trigger = row().key(part("trigger")).w_full().h(TRIGGER_H).center_y().radius(RADIUS.sm).label(name).busy(phase.busy());
        let trigger = match phase.word() {
            Some(word) => trigger.description(word),
            None => trigger,
        }
        .child(words);
        let (trigger, opens) = match on_toggle {
            Some(on_toggle) => {
                let arrow = el().key(part("arrow")).w(ARROW_BOX).h(ARROW_BOX).center().child(DisclosureArrow::new(open).build(t));
                // Shown on hover or focus; an open call keeps it.
                let arrow = if open { arrow } else { hover_reveal(arrow) };
                let trigger = trigger.role("button").expanded(open).focusable(true).press_on_return().focus_default(t.p).child(arrow);
                (on_toggle(trigger, open), open)
            }
            None => (trigger.role("group"), false),
        };

        let body = body.filter(|_| opens).map(|content| inset(col().key(part("body")).w_full().pt(BODY_TOP).child(content)));
        // The group is the whole call: its arrow shows while the pointer or focus is in it.
        col().key(key).w_full().dir(flow(rtl)).hover_group().hover_motion(reveal, reveal).child(trigger).children(body)
    }
}

#[cfg(test)]
mod tests;
