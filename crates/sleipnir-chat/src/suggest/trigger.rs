//! The `@word` or `/word` at the caret, and what picking from its list does to the text.
//!
//! Ported from opencode-rune's `features/composer-input/src/slash.rs` (`parse_slash`; MIT, see
//! `NOTICE`); the trigger rules follow its composer's (a mention after a space, a command at the
//! very start) and the pick writes plain `@label ` or `/name ` text, not a pill (D22).
//!
//! - [`trigger`]: the run of non-space characters that ends at the caret, when it opens with `@`
//!   (a [`Kind::Mention`], anywhere the run starts the text or follows whitespace) or with `/`
//!   as the text's first character (a [`Kind::Command`]). Its query is what follows the sign.
//!   There is none inside a word (`a@b`), none when the caret is not at the end of the run (a
//!   character that is not whitespace follows it), and none once the caret is past a space: a
//!   command's list closes as the name ends.
//! - [`parse_slash`]: a command line's name and its trimmed arguments.
//! - [`apply`] and [`apply_edit`]: a pick replaces the trigger's run with the sign and the
//!   item's label and one space, the caret after it (a space already there is reused, so
//!   picking inside a line never doubles it). `apply_edit` does it on the app's `TextEdit` as one
//!   undoable edit.
//!
//! Every range is in bytes of the text, on character boundaries.

use std::ops::Range;

use rune::TextEdit;

use super::filter::Item;

/// Which list a trigger opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// `@` before a file or other thing to mention.
    Mention,
    /// `/` at the start of the text, before a command.
    Command,
}

impl Kind {
    /// The character that opens it.
    pub const fn sign(self) -> char {
        match self {
            Kind::Mention => '@',
            Kind::Command => '/',
        }
    }
}

/// A trigger at the caret: the list to open, the run it came from and what was typed after the
/// sign.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trigger {
    pub kind: Kind,
    /// The bytes of the run, its sign included: what a pick replaces.
    pub range: Range<usize>,
    /// What follows the sign, up to the caret: the list's query.
    pub query: String,
}

impl Trigger {
    /// The trigger at the caret of the app's `edit`: none while an input method composes, or
    /// while text is selected (a caret that spans a range is not typing a word).
    pub fn of(edit: &TextEdit) -> Option<Trigger> {
        let (from, to) = edit.range();
        if edit.is_composing() || from != to {
            return None;
        }
        trigger(&edit.text, to)
    }
}

/// The trigger at byte `caret` of `text`, if any (see the module docs). A caret past the end or
/// inside a character has none.
pub fn trigger(text: &str, caret: usize) -> Option<Trigger> {
    if !text.is_char_boundary(caret) {
        return None;
    }
    let (head, tail) = text.split_at(caret);
    if tail.chars().next().is_some_and(|c| !c.is_whitespace()) {
        return None;
    }
    let start = head.char_indices().rev().find(|(_, c)| c.is_whitespace()).map_or(0, |(i, c)| i + c.len_utf8());
    let run = &head[start..];
    let kind = match run.chars().next()? {
        '@' => Kind::Mention,
        '/' if start == 0 => Kind::Command,
        _ => return None,
    };
    Some(Trigger { kind, range: start..caret, query: run[kind.sign().len_utf8()..].to_owned() })
}

/// A command line `/name args`: the name after the leading `/` and the trimmed rest. None when
/// the text does not start with `/` (not even a space before it).
pub fn parse_slash(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix('/')?;
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    Some((&rest[..end], rest[end..].trim()))
}

/// What a pick of `picked` writes: the sign and the label.
fn written(trigger: &Trigger, picked: &Item) -> String {
    format!("{}{}", trigger.kind.sign(), picked.label)
}

/// Whether `range` is a span of `text` on character boundaries.
fn fits(text: &str, range: &Range<usize>) -> bool {
    range.start <= range.end && text.get(range.clone()).is_some()
}

/// `text` with the trigger's run replaced by `@label ` or `/label ` (a space already after the
/// run is reused), and the caret's byte after it. A range that is not in `text` changes nothing
/// and puts the caret at the end.
pub fn apply(text: &str, trigger: &Trigger, picked: &Item) -> (String, usize) {
    if !fits(text, &trigger.range) {
        return (text.to_owned(), text.len());
    }
    let (head, rest) = (&text[..trigger.range.start], &text[trigger.range.end..]);
    let word = written(trigger, picked);
    let gap = if rest.starts_with(' ') { "" } else { " " };
    let caret = head.len() + word.len() + 1;
    (format!("{head}{word}{gap}{rest}"), caret)
}

/// [`apply`] on the app's `edit`, as an edit its history can undo: the run is selected, typed
/// over, and the caret left after the space.
pub fn apply_edit(edit: &mut TextEdit, trigger: &Trigger, picked: &Item) {
    if !fits(&edit.text, &trigger.range) {
        return;
    }
    edit.undo_group(|edit| {
        edit.set_selection(trigger.range.start, trigger.range.end);
        edit.insert(&written(trigger, picked));
        let at = edit.range().1;
        if edit.text[at..].starts_with(' ') {
            edit.set_caret(at + 1);
        } else {
            edit.insert(" ");
        }
    });
}

#[cfg(test)]
mod tests;
