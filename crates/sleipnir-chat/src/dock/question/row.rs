//! QuestionRow: the questions the user answered, in the timeline.
//!
//! Ported from opencode-rune's session-view `question_row.rs` (MIT, Copyright (c) 2026 Anomaly;
//! see `NOTICE`), with its tool call model cut: the row takes the questions and each one's
//! answer as a line ([`Answers::texts`](super::Answers::texts)) and draws them as an
//! [`ActivityGroup`], a disclosure of the same look as a turn's
//! steps. Not ported: the source's failed-call card (the app draws its own error) and its
//! fold ghosts (D21).
//!
//! ```ignore
//! QuestionRow::new("q-3", &questions, &answers.texts(&questions))
//!     .open(app.open.contains("q-3"))
//!     .on_toggle(|s: &mut App, _| s.toggle("q-3"))
//!     .build(t)
//! QuestionRow::new("q-4", &questions, &[]).dismissed(true).build(t)
//! ```
//!
//! - **Answered**: one line, "N questions answered" (or "1 question answered"), a button that
//!   reads expanded or collapsed. Open, it shows under a rail each *prompt* (muted) over its
//!   *answer* (the app's line: the picks and the custom text joined by commas), at most the
//!   width of the row, wrapping. A question with no answer, or no line for it, reads "No
//!   answer" in the faint ink. The app holds `open` and flips it from
//!   [`on_toggle`](QuestionRow::on_toggle); a row with none is a still line (no arrow, no
//!   body, no Tab stop), as an [`ActivityGroup`] without one.
//! - **Caps**: the prompts and the answers are the assistant's and the user's, unbounded, so
//!   each keeps its start within the log's byte cap, a `…` where it was cut, before it is text.
//! - **Dismissed**: one muted line, "Dismissed": nothing to open.
//! - **Accessibility**: as the group: one `button` (a `group` when still) named by the line; the
//!   body's lines read as they are. Dismissed is a `group` named by its words.
//! - **Reduce Motion**: the arrow shows and hides at once under
//!   [`reduced_motion`](QuestionRow::reduced_motion).
//!
//! Keyed `<key>`, `<key>-trigger`, `<key>-label`, `<key>-arrow`, `<key>-body`, `<key>-rail`,
//! `<key>-steps` (the group's), `<key>-qa-<i>` with `-q` and `-a`, and, dismissed,
//! `<key>-dismissed`. Stateless. Strings: `chat.dock.question.{answered,dismissed,no_answer}`.

use rune::{El, Tx, col, row};
use sleipnir_i18n::t;
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};

use super::{Question, cap};
use crate::activity::ActivityGroup;
use crate::activity::group::TRIGGER_H;
use crate::{flow, rtl};
use sleipnir_i18n::one_or_other;

/// Between a prompt and its answer.
const QA_GAP: f32 = SPACE.xxs;
/// Between one question and the next.
const QA_SPACE: f32 = SPACE.sm;

/// `QuestionRow::new("q-3", &questions, &answers.texts(&questions)).open(open).on_toggle(..).build(t)`.
pub struct QuestionRow {
    key: String,
    questions: Vec<String>,
    answers: Vec<String>,
    open: bool,
    dismissed: bool,
    reduced: bool,
    group: Box<dyn FnOnce(ActivityGroup) -> ActivityGroup>,
}

impl QuestionRow {
    /// A row keyed `key` for `questions` and the line each was answered with (`answers[i]`; a
    /// missing or empty one is "No answer").
    pub fn new(key: impl Into<String>, questions: &[Question], answers: &[String]) -> Self {
        Self {
            key: key.into(),
            questions: questions.iter().map(|q| cap::prose(&q.prompt).into_owned()).collect(),
            answers: answers.iter().map(|a| cap::prose(a.trim()).into_owned()).collect(),
            open: false,
            dismissed: false,
            reduced: false,
            group: Box::new(|g| g),
        }
    }

    /// Whether the app holds the row open: its questions and answers show.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// The questions were turned down: the row says "Dismissed" and has nothing to open.
    pub fn dismissed(mut self, dismissed: bool) -> Self {
        self.dismissed = dismissed;
        self
    }

    /// Under Reduce Motion the arrow shows and hides at once: a view passes
    /// `cx.is_reduced_motion()`.
    pub fn reduced_motion(mut self, on: bool) -> Self {
        self.reduced = on;
        self
    }

    /// What pressing the line does: the app flips the `open` it holds.
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.group = Box::new(move |g| g.on_toggle(f));
        self
    }

    pub fn build(self, t: Theme) -> El {
        self.build_in(t, rtl())
    }

    /// [`build`](Self::build) for a locale that runs right to left (`rtl`) or not.
    fn build_in(self, t: Theme, rtl: bool) -> El {
        let Self { key, questions, answers, open, dismissed, reduced, group } = self;
        if dismissed {
            let words = t!("chat.dock.question.dismissed");
            let line = t.typeset(TextRole::Row, words).key(format!("{key}-dismissed")).color(t.faint()).a11y_hidden();
            return row().key(key).role("group").label(words).w_full().h(TRIGGER_H).center_y().dir(flow(rtl)).child(line);
        }
        let n = questions.len();
        let label = one_or_other(n, || t!("chat.dock.question.answered.one", n = n), || t!("chat.dock.question.answered.other", n = n));
        let lines: Vec<El> = questions
            .into_iter()
            .enumerate()
            .map(|(i, prompt)| {
                let answer = answers.get(i).map(|a| a.trim()).filter(|a| !a.is_empty());
                let part = |name: &str| format!("{key}-qa-{i}-{name}");
                let q = t.typeset(TextRole::Row, prompt).key(part("q")).color(t.muted()).wrap();
                let a = match answer {
                    Some(words) => t.typeset(TextRole::Row, words.to_owned()).key(part("a")).wrap().selectable(true),
                    None => t.typeset(TextRole::Row, t!("chat.dock.question.no_answer")).key(part("a")).color(t.faint()).wrap(),
                };
                col().key(format!("{key}-qa-{i}")).w_full().gap(QA_GAP).pb(if i + 1 < n { QA_SPACE } else { 0.0 }).child(q).child(a)
            })
            .collect();
        group(ActivityGroup::new(key, label).rows(lines).open(open).reduced_motion(reduced)).build(t)
    }
}

#[cfg(test)]
mod tests;
