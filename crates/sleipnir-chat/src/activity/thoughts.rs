//! Thoughts: the model's reasoning, one line that says so and opens to the words.
//!
//! Ported from opencode-rune's session-view `turns/view.rs` (`thoughts`) and `style.rs`
//! (`reasoning`; MIT, Copyright (c) 2026 Anomaly; see `NOTICE`), cut to one thought in the
//! library's disclosure: opencode's runs of thoughts added up, its streaming word fade, sticky
//! header, fold ghosts and the heading drum beside "Thinking" are not here (D21).
//!
//! ```ignore
//! Thoughts::new("turn-3-thoughts", &reasoning)
//!     .running(turn_is_thinking)
//!     .took(duration(4))                       // "Thought for 4s" once done
//!     .open(app.open.contains("turn-3-thoughts"))
//!     .on_toggle(|s: &mut App, _| s.toggle("turn-3-thoughts"))
//!     .build(t)
//! ```
//!
//! - **Words** ([`words`]): done, "Thought for 4s" (or "Thought" when the app gives no time);
//!   running, the live [`heading`] of the reasoning (its last bold line or heading) or
//!   "Thinking" before it has one, shimmering as an [`ActivityGroup`](super::ActivityGroup)'s
//!   label does.
//! - **Open**: the reasoning as [`Prose`], hung from the same rail and [`INSET`](super::group::INSET)
//!   as a group's steps.
//! - **Nothing to open**: a reasoning with no words (the model hid it), or a `Thoughts` built
//!   without [`on_toggle`](Thoughts::on_toggle), is a plain `group` line with no arrow and no
//!   press.
//! - **Accessibility**: as the group's: one `button` named by [`words`], expanded or
//!   collapsed, busy while it runs.
//!
//! Parts, keyed `<key>`, `<key>-trigger`, `<key>-words`, `<key>-label`, `<key>-arrow`,
//! `<key>-body`, `<key>-rail`, `<key>-rail-line` and `<key>-text`. Stateless: `open` and the
//! time are the app's.

use rune::{El, Tx};
use sleipnir_i18n::t;
use sleipnir_ui::content::Prose;
use sleipnir_ui::foundations::Theme;

use super::group::{Face, Toggle, disclosure};
use super::heading::heading;

const SECS_PER_MIN: u64 = 60;
const MINS_PER_HOUR: u64 = 60;
const SECS_PER_HOUR: u64 = SECS_PER_MIN * MINS_PER_HOUR;

/// How long a thought took, as a short span for [`Thoughts::took`]: "4s", "1m 5s", "1h 2m".
pub fn duration(secs: u64) -> String {
    if secs < SECS_PER_MIN {
        return t!("chat.activity.duration.seconds", n = secs);
    }
    if secs < SECS_PER_HOUR {
        return t!("chat.activity.duration.minutes_seconds", m = secs / SECS_PER_MIN, s = secs % SECS_PER_MIN);
    }
    t!("chat.activity.duration.hours_minutes", h = secs / SECS_PER_HOUR, m = secs / SECS_PER_MIN % MINS_PER_HOUR)
}

/// What a thought's line says: while `running`, the `heading` of its reasoning, else
/// "Thinking"; done, "Thought for {took}", else "Thought".
pub fn words(running: bool, heading: Option<&str>, took: Option<&str>) -> String {
    match (running, heading, took) {
        (true, Some(heading), _) => heading.to_owned(),
        (true, None, _) => t!("chat.activity.thinking").into(),
        (false, _, Some(time)) => t!("chat.activity.thought_for", time = time),
        (false, _, None) => t!("chat.activity.thought").into(),
    }
}

/// `Thoughts::new("thoughts", reasoning).took(duration(4)).build(t)`.
pub struct Thoughts {
    key: String,
    reasoning: String,
    running: bool,
    took: Option<String>,
    open: bool,
    reduced: bool,
    width: Option<f32>,
    toggle: Toggle,
}

impl Thoughts {
    /// A line keyed `key` for the Markdown `reasoning`, done and shut.
    pub fn new(key: impl Into<String>, reasoning: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            reasoning: reasoning.into(),
            running: false,
            took: None,
            open: false,
            reduced: false,
            width: None,
            toggle: Toggle::default(),
        }
    }

    /// The model is still thinking: the line shows the reasoning's heading, shimmering.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// How long it took, once done (`duration(4)` is "4s"): "Thought for 4s".
    pub fn took(mut self, time: impl Into<String>) -> Self {
        self.took = Some(time.into());
        self
    }

    /// Whether the app holds it open: the reasoning shows under the line.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Under Reduce Motion the arrow shows and hides at once instead of fading.
    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced = reduced;
        self
    }

    /// The reasoning's text column in points (as [`Prose::width`]).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// What pressing the line does: the app flips the `open` it holds.
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.toggle.on(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        self.build_in(t, crate::rtl())
    }

    /// [`build`](Self::build) for a locale that runs right to left (`rtl`) or not.
    fn build_in(self, t: Theme, rtl: bool) -> El {
        let Self { key, reasoning, running, took, open, reduced, width, toggle } = self;
        let label = words(running, heading(&reasoning), took.as_deref());
        let expandable = !reasoning.trim().is_empty();
        // The reasoning can be long: it is rendered only while it shows.
        let content = if open && expandable {
            let prose = Prose::new(format!("{key}-text"), reasoning);
            match width {
                Some(width) => prose.width(width),
                None => prose,
            }
            .build(t)
        } else {
            rune::el()
        };
        disclosure(t, rtl, Face { key, label, open, running, expandable, reduced }, toggle, content)
    }
}

#[cfg(test)]
mod tests;
