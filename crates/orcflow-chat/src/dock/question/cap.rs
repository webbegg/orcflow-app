//! What reaches the text shaper: the assistant's strings, cut first.
//!
//! A question's prompt, an option's label and description and a [`QuestionRow`](super::QuestionRow)'s
//! prompts and answers come from the assistant, and nothing bounds them: a megabyte of text laid
//! out as a label stalls the frame. Each string is cut here, as `PermissionDock` cuts its own,
//! before it becomes text or a name:
//!
//! - a **name** (an option's label, what the dialog and the options group are called by) is one
//!   line of at most [`LINE_MAX`] characters ([`line`], through `one_line_max`);
//! - **prose** (a prompt, a description, an answer) keeps its start within the log's byte cap,
//!   its long lines broken and a `…` where it was cut ([`prose`], through `log::head`);
//! - **how many options** a question builds is held to [`OPTIONS_MAX`]: the ones past it are
//!   dropped (the "Type your own answer" row is still there for what they would have said).

use std::borrow::Cow;

use super::{Choice, Question};
use crate::card::log;
use crate::card::plain::{LINE_MAX, one_line_max};

/// The most options a question builds. Far past what a person weighs, and a bound on the rows a
/// question with a runaway list lays out: the ones after it are dropped, and a pick of one of
/// them is not possible (the custom answer's row follows the last that is kept).
pub const OPTIONS_MAX: usize = 64;

/// A name: `s` on one line of at most [`LINE_MAX`] characters.
pub fn line(s: &str) -> String {
    one_line_max(s, LINE_MAX)
}

/// Prose: the start of `s` within the log's byte cap.
pub fn prose(s: &str) -> Cow<'_, str> {
    log::head(s)
}

/// `choice` with its label cut to a line and its description to prose.
fn choice(choice: &Choice) -> Choice {
    Choice { label: line(&choice.label), description: choice.description.as_deref().map(|d| prose(d).into_owned()) }
}

/// `question` with every string cut and at most [`OPTIONS_MAX`] options.
pub fn question(question: &Question) -> Question {
    Question {
        prompt: prose(&question.prompt).into_owned(),
        options: question.options.iter().take(OPTIONS_MAX).map(choice).collect(),
        many: question.many,
        custom: question.custom,
        hint: question.hint.as_deref().map(|h| prose(h).into_owned()),
        optional: question.optional,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_dock_question_cap_a_name_is_one_line_within_the_line_cap() {
        assert_eq!(line("Use  Postgres\n now"), "Use Postgres now");
        let long = line(&"w ".repeat(LINE_MAX));
        assert_eq!(long.chars().count(), LINE_MAX);
        assert!(long.ends_with('…') && !long.contains('\n'));
    }

    #[test]
    fn chat_dock_question_cap_prose_keeps_its_lines_and_cuts_past_the_byte_cap() {
        assert!(matches!(prose("one\ntwo"), Cow::Borrowed("one\ntwo")), "short prose is borrowed whole");
        let long = "x".repeat(4 * log::CAPS.bytes);
        let cut = prose(&long);
        assert!(cut.len() <= 2 * log::CAPS.bytes && cut.ends_with('…'), "{} bytes", cut.len());
    }

    #[test]
    fn chat_dock_question_cap_a_question_keeps_its_shape_and_the_first_options_only() {
        let big = "y".repeat(4 * log::CAPS.bytes);
        let options: Vec<Choice> = (0..OPTIONS_MAX + 5).map(|i| Choice::described(format!("{i}{big}"), big.clone())).collect();
        let capped = question(&Question::new(big.clone(), options).many().custom());
        assert_eq!(capped.options.len(), OPTIONS_MAX);
        assert!(capped.many && capped.custom);
        let hinted = question(&Question::new("Q", Vec::new()).hint(big.clone()).optional());
        assert!(hinted.optional && hinted.hint.as_deref().is_some_and(|h| h.len() <= 2 * log::CAPS.bytes && h.ends_with('…')));
        assert!(capped.prompt.len() <= 2 * log::CAPS.bytes);
        let last = &capped.options[OPTIONS_MAX - 1];
        assert!(last.label.starts_with(&(OPTIONS_MAX - 1).to_string()) && last.label.chars().count() <= LINE_MAX);
        assert!(last.description.as_deref().is_some_and(|d| d.len() <= 2 * log::CAPS.bytes));
        let plain = Question::new("Which?", vec![Choice::described("A", "first"), Choice::new("B")]);
        assert_eq!(question(&plain), plain, "short strings are as they were");
    }
}
