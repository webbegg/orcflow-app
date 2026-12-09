//! Questions the assistant asks: the dock that answers them and the answered row (P7c).
//!
//! Ported from opencode-rune's session-view `dock/question/{mod,classic}.rs` and
//! `question_row.rs` (MIT, Copyright (c) 2026 Anomaly; see `NOTICE`), with its session model
//! cut: a question is plain data ([`Question`], [`Choice`]), what the user has picked is the
//! app's own [`Answers`], and the dock draws both and reports through callbacks. Left out
//! (D22): the composer-integrated variant, the minimize chevron, the progress bar, the submit
//! key setting. A question is required unless it is [`optional`](Question::optional), and may
//! carry a [`hint`](Question::hint).
//!
//! ```ignore
//! let questions = vec![
//!     Question::new("Which database?", vec![Choice::described("Postgres", "Server"), Choice::new("SQLite")]),
//!     Question::new("Which extras?", vec![Choice::new("Auth"), Choice::new("Search")]).many().custom(),
//! ];
//! // The app holds `answers: Answers` (made once with `Answers::new(&questions)`).
//! QuestionDock::new("ask", &questions, &app.answers)
//!     .on_answers(|s: &mut App| &mut s.answers)
//!     .on_submit(|s: &mut App, _| s.reply(s.answers.texts(&s.questions)))
//!     .on_dismiss(|s: &mut App, _| s.dismiss())
//!     .build(t)
//! // Once answered, in the timeline:
//! QuestionRow::new("answered", &questions, &app.answers.texts(&questions)).open(open).on_toggle(..).build(t)
//! ```
//!
//! - [`keys`]: the pure key table, [`route`](keys::route) from a key to an [`Action`],
//!   [`rows`](keys::rows), [`initial_focus`](keys::initial_focus), [`can_submit`](keys::can_submit).
//! - [`Answers`]: the current question, the highlighted row, what is picked and the custom
//!   answer's text per question, with its pure transitions ([`Answers::apply`]).
//! - [`QuestionDock`] ([`dock`]): the face inside a [`DockFrame`](super::DockFrame).
//! - [`QuestionRow`] ([`row`]): the answered questions in the timeline.
//!
//! Keys, with focus on the dock's options: Up/Down (Home/End) move the highlight (with none,
//! Down goes to the first row and Up to the last); 1-9 pick that row (toggle with "Pick any");
//! Space picks or toggles the highlighted one; Enter picks it and goes on (submits on the last
//! question; with "Pick any" it goes on with what is marked);
//! Left/Right change question (mirrored in a right-to-left locale); the primary modifier
//! (Cmd, or Ctrl off macOS) with Enter goes on or submits; Escape dismisses. A printable key on
//! "Type your own answer" starts typing it.
//!
//! **No row is the default.** The dock takes the composer's place, so a key typed for the
//! composer as it appears reaches the dock, and it must not answer. A question opens with no row
//! highlighted, unless it already holds an answer (then that row: coming Back to it); the next
//! question after an answer opens with none too. With none highlighted, Space and Enter choose
//! nothing, and Enter and the primary modifier with Enter go on only when the question already
//! has an answer (a pick, or text). Moving to a row (Up, Down, Home, End), a digit or a press
//! highlights it; the next Enter chooses it.
//!
//! The assistant's strings are cut before they are text or a name, and a question builds at most
//! [`OPTIONS_MAX`] options: see [`dock`]'s caps. In the field, keys type, Enter goes on (Shift+Enter
//! breaks the line), Escape leaves it for the options and Up at its start goes back to them. An
//! input method's composition never acts on any of them.

pub mod answers;
mod cap;
pub mod dock;
pub mod keys;
pub mod row;

pub use answers::{Answers, Outcome};
pub use cap::OPTIONS_MAX;
pub use dock::{QuestionDock, footer_order, options_key};
pub use keys::Action;
pub use row::QuestionRow;

/// One option of a question: what the user reads and, optionally, a line that explains it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub description: Option<String>,
}

impl Choice {
    /// An option named `label`.
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), description: None }
    }

    /// An option named `label` with a muted line under it.
    pub fn described(label: impl Into<String>, description: impl Into<String>) -> Self {
        Self { label: label.into(), description: Some(description.into()) }
    }
}

/// A question the assistant asks. Plain data the app builds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Question {
    pub prompt: String,
    pub options: Vec<Choice>,
    /// Any number of options may be picked ("Pick any"), not exactly one.
    pub many: bool,
    /// A "Type your own answer" row follows the options. A question with no options has one
    /// whatever this says.
    pub custom: bool,
    /// A line under the prompt, beside "Pick any" for a question that takes several: a suggestion,
    /// or why the last answer was refused. The app sets and clears it.
    pub hint: Option<String>,
    /// The dock can go on with no answer: [`keys::can_submit`] allows it, and the question's
    /// answer is then empty. Without it a question needs a pick or text.
    pub optional: bool,
}

impl Question {
    /// A question that asks `prompt` of one choice among `options`.
    pub fn new(prompt: impl Into<String>, options: Vec<Choice>) -> Self {
        Self { prompt: prompt.into(), options, many: false, custom: false, hint: None, optional: false }
    }

    /// Any number of options may be picked.
    pub fn many(mut self) -> Self {
        self.many = true;
        self
    }

    /// Adds the "Type your own answer" row.
    pub fn custom(mut self) -> Self {
        self.custom = true;
        self
    }

    /// Puts `hint` under the prompt (beside "Pick any" for a question that takes several).
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// The dock can go on with no answer to this question.
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }
}
