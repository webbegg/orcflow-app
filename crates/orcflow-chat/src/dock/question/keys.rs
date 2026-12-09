//! The question dock's keys, as pure functions.
//!
//! [`route`] reads a key against the dock's state and says what it asks ([`Action`]), or `None`
//! when the key is not the dock's; [`Answers::apply`] does it. The table is in the
//! [module doc](super). The modifier that goes on is Rune's primary one (`Mods::primary`: Cmd on
//! macOS, Ctrl elsewhere); any other chord, and Alt, belong to the app.
//!
//! These keys are the options' (the dock's focus is on them). The custom answer's own field
//! has its own few, in [`field_key`], and keys that type are the field's.
//!
//! **No row is the default.** The dock takes the composer's place, so a key typed for the
//! composer as it appears reaches the dock instead: it must not answer. A question shows with
//! no row highlighted unless it already holds an answer ([`initial_focus`]); with none
//! highlighted, Up and Down enter the list (Down at its first row, Up at its last), a digit
//! picks the row it names, and Enter, Space and the primary modifier with Enter choose nothing:
//! Enter and the primary modifier with Enter go on only when the question already has an
//! answer ([`can_submit`]).

use rune::{Key, KeyEvent};

use super::{Answers, Question};

/// What a key (or a press) asks of the dock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Highlight row `i`.
    Move(usize),
    /// Pick row `i`, or toggle it with "Pick any"; the custom row's pick opens its field.
    Pick(usize),
    /// Enter on row `i`: pick it and go on.
    Choose(usize),
    /// Go to question `q`.
    Go(usize),
    /// Go on to the next question, or submit on the last.
    Next,
    /// A printable key on the custom row: start typing it, with this text first.
    Type(String),
    /// Escape in the custom field: back to the options.
    Leave,
    /// Escape: turn the questions down.
    Dismiss,
}

/// Whether `q` has the custom answer's row: it asked for one, or it has no options to pick.
pub fn has_custom(q: &Question) -> bool {
    q.custom || q.options.is_empty()
}

/// How many rows question `q` has: its options and its custom answer's row. Never none.
pub fn rows(q: &Question) -> usize {
    q.options.len() + usize::from(has_custom(q))
}

/// The row question `q` opens on: its custom answer's when that counts, else its first pick,
/// else none. A question that holds no answer has no default one: nothing is highlighted until
/// the user moves to a row or picks one.
pub fn initial_focus(state: &Answers, questions: &[Question], q: usize) -> Option<usize> {
    let question = questions.get(q)?;
    let options = question.options.len();
    if has_custom(question) && state.custom_on(q) {
        return Some(options);
    }
    state.picked(q).iter().copied().filter(|&i| i < options).min()
}

/// Whether the question on show can go on (and, the last, submit): something is picked or
/// typed, or the question is [`optional`](Question::optional). The Next and Submit buttons and
/// the primary modifier with Enter ask it; a plain Enter with no row highlighted goes on only
/// when the question is answered.
pub fn can_submit(state: &Answers, questions: &[Question]) -> bool {
    let q = state.at();
    questions.get(q).is_some_and(|question| question.optional) || state.is_answered(questions, q)
}

/// What `ev` asks of the dock in a locale that reads `rtl` or not.
pub fn route_in(state: &Answers, questions: &[Question], ev: &KeyEvent, rtl: bool) -> Option<Action> {
    let q = state.at();
    let question = questions.get(q)?;
    // The input method owns its keys until it commits or cancels.
    if state.composing(q) {
        return None;
    }
    let m = ev.mods;
    let n = rows(question);
    let focus = state.focus().map(|f| f.min(n - 1));
    match &ev.key {
        Key::Escape => Some(Action::Dismiss),
        Key::Enter if m.primary() && !m.alt => can_submit(state, questions).then_some(Action::Next),
        _ if m.primary() || m.ctrl || m.alt || m.logo => None,
        // With no row highlighted Enter chooses nothing: it goes on only with what is answered,
        // so a stray Enter never skips a question, not even an optional one (the Next or Submit
        // button, or the primary modifier with Enter, does).
        Key::Enter if !m.shift => match focus {
            Some(row) => Some(Action::Choose(row)),
            None => state.is_answered(questions, q).then_some(Action::Next),
        },
        Key::Enter => None,
        Key::Up => Some(Action::Move(focus.map_or(n - 1, |f| f.saturating_sub(1)))),
        Key::Down => Some(Action::Move(focus.map_or(0, |f| (f + 1).min(n - 1)))),
        Key::Home => Some(Action::Move(0)),
        Key::End => Some(Action::Move(n - 1)),
        Key::Left | Key::Right => {
            // Left goes back in a left-to-right locale and on in a right-to-left one.
            let back = (ev.key == Key::Left) != rtl;
            let to = if back { q.checked_sub(1) } else { Some(q + 1).filter(|&on| on < questions.len()) };
            to.map(Action::Go)
        }
        Key::Text(t) => text_key(question, focus, t),
        _ => None,
    }
}

/// [`route_in`] for the locale in use.
pub fn route(state: &Answers, questions: &[Question], ev: &KeyEvent) -> Option<Action> {
    route_in(state, questions, ev, crate::rtl())
}

/// A key that types: Space toggles the highlighted row (none highlighted: nothing), a digit
/// picks the row it names, and any other printable key on the custom row starts typing it.
fn text_key(question: &Question, focus: Option<usize>, t: &str) -> Option<Action> {
    let mut chars = t.chars();
    let first = chars.next()?;
    if chars.next().is_none() {
        if first == ' ' {
            return focus.map(Action::Pick);
        }
        if let Some(i) = first.to_digit(10).filter(|d| (1..=9).contains(d)).map(|d| d as usize - 1).filter(|&i| i < rows(question)) {
            return Some(Action::Pick(i));
        }
    }
    let on_custom = has_custom(question) && focus == Some(question.options.len());
    (on_custom && !t.chars().any(char::is_control)).then(|| Action::Type(t.to_owned()))
}

/// A key typed in the custom answer's field, which is not the field's own: Escape leaves it for
/// the options, the primary modifier with Enter goes on, and Up with the caret at the start of
/// the text goes back to the option above (`caret_at_start`). `None` for the rest, which the
/// field types. Enter itself goes on through the field's submit, not here.
pub fn field_key(state: &Answers, questions: &[Question], ev: &KeyEvent, caret_at_start: bool) -> Option<Action> {
    let q = state.at();
    let question = questions.get(q)?;
    if state.composing(q) {
        return None;
    }
    let m = ev.mods;
    let bare = !m.primary() && !m.ctrl && !m.alt && !m.logo && !m.shift;
    match &ev.key {
        Key::Escape => Some(Action::Leave),
        Key::Enter if m.primary() && !m.alt => can_submit(state, questions).then_some(Action::Next),
        Key::Up if bare && caret_at_start && !question.options.is_empty() => Some(Action::Move(question.options.len() - 1)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
