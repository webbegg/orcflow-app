//! Answers: where the user is in a list of questions and what they have answered so far.
//!
//! Plain data the app holds (D19), one per [`QuestionDock`](super::QuestionDock): the question
//! on show, the highlighted row (none until the user picks or moves to one: see
//! [`keys`]), the options picked and the "Type your own answer" text of each
//! question. Every change is a pure method here ([`apply`](Answers::apply) takes the
//! [`Action`] a key or a press asks for), so the dock draws and calls, and a test needs no
//! window.
//!
//! The rows of a question are its options in order, then, when it has one
//! ([`keys::has_custom`]), the custom answer's row. A single choice holds one pick, or the
//! custom answer, never both; with "Pick any" the options and the custom answer add up.

use rune::TextEdit;

use super::Question;
use super::keys::{self, Action};

/// What an [`Action`] asks of the app once the answers have changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing more: the answers changed (or not) and the dock redraws.
    Stay,
    /// Put the caret in the custom answer's field.
    Typing,
    /// Leave the custom answer's field for the options.
    Leave,
    /// The last question is answered: send the reply.
    Submit,
    /// The user turned the questions down.
    Dismiss,
}

/// The state of a dock's questions. Made once for a list of questions with
/// [`new`](Self::new); [`apply`](Self::apply) and the setters change it.
#[derive(Clone, Debug, Default)]
pub struct Answers {
    at: usize,
    /// The highlighted row of the question on show, none until one is chosen.
    focus: Option<usize>,
    /// Per question, the picked options by index, in order.
    picked: Vec<Vec<usize>>,
    /// Per question, whether the custom answer counts.
    custom: Vec<bool>,
    drafts: Vec<TextEdit>,
}

impl Answers {
    /// Fresh answers for `questions`: on the first, no row highlighted, nothing picked.
    pub fn new(questions: &[Question]) -> Self {
        let n = questions.len();
        Self { at: 0, focus: None, picked: vec![Vec::new(); n], custom: vec![false; n], drafts: vec![TextEdit::new(""); n] }
    }

    /// The question on show.
    pub fn at(&self) -> usize {
        self.at
    }

    /// The highlighted row of the question on show: none until the user picks a row or moves
    /// to one (and for a question that holds no answer when it opens).
    pub fn focus(&self) -> Option<usize> {
        self.focus
    }

    /// The options picked in question `q`, by index in order.
    pub fn picked(&self, q: usize) -> &[usize] {
        self.picked.get(q).map_or(&[], Vec::as_slice)
    }

    /// Whether option `i` of question `q` is picked.
    pub fn is_picked(&self, q: usize, i: usize) -> bool {
        self.picked(q).contains(&i)
    }

    /// Whether the custom answer of question `q` counts (it was chosen or typed in).
    pub fn custom_on(&self, q: usize) -> bool {
        self.custom.get(q).copied().unwrap_or(false)
    }

    /// The custom answer's text of question `q` (empty when there is none).
    pub fn draft(&self, q: usize) -> TextEdit {
        self.drafts.get(q).cloned().unwrap_or_default()
    }

    /// Whether an input method is composing in question `q`'s field: its keys are not the
    /// dock's.
    pub fn composing(&self, q: usize) -> bool {
        self.drafts.get(q).is_some_and(TextEdit::is_composing)
    }

    /// Whether the caret of question `q`'s field is at the start of its text with nothing
    /// selected.
    pub fn caret_at_start(&self, q: usize) -> bool {
        self.drafts.get(q).is_none_or(|e| e.anchor == 0 && e.focus == 0)
    }

    /// Room for question `q`'s state.
    fn fit(&mut self, q: usize) {
        let n = q + 1;
        if self.picked.len() < n {
            self.picked.resize(n, Vec::new());
        }
        if self.custom.len() < n {
            self.custom.resize(n, false);
        }
        if self.drafts.len() < n {
            self.drafts.resize(n, TextEdit::new(""));
        }
    }

    /// The custom answer's text of question `q`, for the field to edit.
    pub fn draft_mut(&mut self, q: usize) -> &mut TextEdit {
        self.fit(q);
        &mut self.drafts[q]
    }

    /// The field of question `q` changed: the custom answer counts now, and replaces the pick
    /// of a single choice.
    pub fn typed(&mut self, questions: &[Question], q: usize) {
        self.fit(q);
        self.custom[q] = true;
        if !questions.get(q).is_some_and(|question| question.many) {
            self.picked[q].clear();
        }
    }

    /// The custom answer of question `q` when it counts: chosen, on a question that has one,
    /// and not blank.
    fn custom_text(&self, question: &Question, q: usize) -> Option<String> {
        if !(self.custom_on(q) && keys::has_custom(question)) {
            return None;
        }
        let text = self.drafts.get(q)?.text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    }

    /// The custom answer's text of question `q` (trimmed) when it counts: chosen, on a question
    /// that has the row, and not blank.
    pub fn typed_text(&self, questions: &[Question], q: usize) -> Option<String> {
        self.custom_text(questions.get(q)?, q)
    }

    /// Whether question `q` has an answer: an option picked, or a custom answer with text.
    pub fn is_answered(&self, questions: &[Question], q: usize) -> bool {
        let Some(question) = questions.get(q) else { return false };
        self.picked(q).iter().any(|&i| i < question.options.len()) || self.custom_text(question, q).is_some()
    }

    /// Question `q`'s answers as words: the labels of the options picked in order, then the
    /// custom answer when it counts. Empty when it is not answered.
    pub fn answer(&self, questions: &[Question], q: usize) -> Vec<String> {
        let Some(question) = questions.get(q) else { return Vec::new() };
        let picked = self.picked(q).iter().filter_map(|&i| question.options.get(i)).map(|choice| choice.label.clone());
        picked.chain(self.custom_text(question, q)).collect()
    }

    /// Each question's answer as one line, `answer` joined by ", ": what a [`QuestionRow`](super::QuestionRow)
    /// shows and a reply holds. An empty line is a question left unanswered.
    pub fn texts(&self, questions: &[Question]) -> Vec<String> {
        (0..questions.len()).map(|q| self.answer(questions, q).join(", ")).collect()
    }

    /// Does what `action` asks and says what the app must do next.
    pub fn apply(&mut self, questions: &[Question], action: Action) -> Outcome {
        match action {
            Action::Dismiss => return Outcome::Dismiss,
            Action::Leave => return Outcome::Leave,
            _ => {}
        }
        let Some(question) = questions.get(self.at) else { return Outcome::Stay };
        match action {
            Action::Move(i) => {
                self.focus = Some(i.min(keys::rows(question) - 1));
                Outcome::Stay
            }
            Action::Pick(i) => self.pick(question, i),
            Action::Choose(i) => self.choose(questions, question, i),
            Action::Go(q) => {
                self.go(questions, q);
                Outcome::Stay
            }
            Action::Next => self.next(questions),
            Action::Type(text) => self.type_in(question, &text),
            Action::Leave | Action::Dismiss => Outcome::Stay,
        }
    }

    /// Whether row `i` of `question` is its custom answer's.
    fn is_custom_row(question: &Question, i: usize) -> bool {
        keys::has_custom(question) && i == question.options.len()
    }

    fn pick(&mut self, question: &Question, i: usize) -> Outcome {
        if i >= keys::rows(question) {
            return Outcome::Stay;
        }
        let q = self.at;
        self.fit(q);
        self.focus = Some(i);
        if Self::is_custom_row(question, i) {
            if question.many && self.custom[q] {
                self.custom[q] = false;
                return Outcome::Stay;
            }
            self.custom[q] = true;
            if !question.many {
                self.picked[q].clear();
            }
            return Outcome::Typing;
        }
        if question.many {
            match self.picked[q].binary_search(&i) {
                Ok(at) => {
                    self.picked[q].remove(at);
                }
                Err(at) => self.picked[q].insert(at, i),
            }
        } else {
            self.picked[q] = vec![i];
            self.custom[q] = false;
        }
        Outcome::Stay
    }

    fn choose(&mut self, questions: &[Question], question: &Question, i: usize) -> Outcome {
        if i >= keys::rows(question) {
            return Outcome::Stay;
        }
        let q = self.at;
        self.fit(q);
        self.focus = Some(i);
        if Self::is_custom_row(question, i) && !question.many {
            // Nothing typed yet: Enter opens the field; with text, it goes on with it.
            if self.drafts[q].text.trim().is_empty() {
                return self.pick(question, i);
            }
            self.custom[q] = true;
            self.picked[q].clear();
        } else if !Self::is_custom_row(question, i) && !question.many {
            self.pick(question, i);
        }
        self.next(questions)
    }

    /// Opens question `q`, on the row its answer is on (none highlighted when it has none).
    fn go(&mut self, questions: &[Question], q: usize) {
        if q >= questions.len() || q == self.at {
            return;
        }
        self.at = q;
        self.focus = keys::initial_focus(self, questions, q);
    }

    fn next(&mut self, questions: &[Question]) -> Outcome {
        if !keys::can_submit(self, questions) {
            return Outcome::Stay;
        }
        if self.at + 1 < questions.len() {
            self.go(questions, self.at + 1);
            return Outcome::Stay;
        }
        Outcome::Submit
    }

    fn type_in(&mut self, question: &Question, text: &str) -> Outcome {
        let q = self.at;
        self.fit(q);
        if !keys::has_custom(question) {
            return Outcome::Stay;
        }
        self.focus = Some(question.options.len());
        self.custom[q] = true;
        if !question.many {
            self.picked[q].clear();
        }
        self.drafts[q].insert(text);
        Outcome::Typing
    }
}

#[cfg(test)]
mod tests;
