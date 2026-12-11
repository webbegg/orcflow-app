//! [`Comments`]: what an app keeps of line comments on a diff, as plain data.
//!
//! No widget state lives here: the app holds a `Comments` (and the `TextEdit` its composer
//! types in), asks it for the annotations the viewer shows under lines, and builds the card or
//! composer for each annotation's id. Ids are `c1`, `c2`, … in the order comments were added,
//! never reused within one store, so a card's key and the app's own records stay valid when an
//! earlier comment goes. The one open draft is shown under [`DRAFT_ID`].

use rune_kit::diff::{Annotation, DiffState, LineRange, LineRef, Side};
use sleipnir_i18n::t;

/// The id the draft's annotation carries: the viewer's `annotation` callback shows the composer
/// for it, and a card for any other id. Comment ids are `c<n>`, so it never collides with one.
pub const DRAFT_ID: &str = "draft";

/// One saved comment: where it is, and what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineComment {
    /// `c1`, `c2`, …: unique in the store that made it, and stable.
    pub id: String,
    /// The lines it is on, as the selection gesture made them (either way round).
    pub range: LineRange,
    /// What it says, without leading or trailing whitespace.
    pub text: String,
}

/// The comment being written: the lines it will be on. Its text is the composer's `TextEdit`,
/// which the app holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draft {
    pub range: LineRange,
}

/// The comments on one diff, in the order they were added, and the draft being written.
#[derive(Clone, Debug, Default)]
pub struct Comments {
    items: Vec<LineComment>,
    /// The number the next id takes: it only grows, so a removed comment's id is not reused.
    next: u64,
    draft: Option<Draft>,
}

impl Comments {
    pub fn new() -> Self {
        Self::default()
    }

    /// Saves `text` as a comment on `range` and returns its id; blank text (empty or only
    /// whitespace) is refused with `None` and changes nothing.
    pub fn add(&mut self, range: LineRange, text: &str) -> Option<String> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        self.next += 1;
        let id = format!("c{}", self.next);
        self.items.push(LineComment { id: id.clone(), range, text: text.to_owned() });
        Some(id)
    }

    /// Takes the comment `id` out, if there is one.
    pub fn remove(&mut self, id: &str) -> Option<LineComment> {
        let at = self.items.iter().position(|c| c.id == id)?;
        Some(self.items.remove(at))
    }

    pub fn get(&self, id: &str) -> Option<&LineComment> {
        self.items.iter().find(|c| c.id == id)
    }

    /// The comments, in the order they were added.
    pub fn iter(&self) -> impl Iterator<Item = &LineComment> {
        self.items.iter()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Hands `diff` these comments' annotations (the draft's too): call it after every change
    /// here, or the viewer shows what was.
    pub fn annotate(&self, diff: &mut DiffState) {
        diff.set_annotations(self.annotations());
    }

    /// Opens a draft on `range`, replacing the one already open (there is one composer at a time).
    /// The composer's text is the app's: keep it to move what is being written to the new lines.
    pub fn open(&mut self, range: LineRange) {
        self.draft = Some(Draft { range });
    }

    /// The draft being written, if one is open.
    pub fn draft(&self) -> Option<Draft> {
        self.draft
    }

    /// Drops the draft (saved or cancelled).
    pub fn close(&mut self) {
        self.draft = None;
    }

    /// What the viewer shows under lines: each comment at the last line of its range, in the
    /// order they were added, then the draft under [`DRAFT_ID`].
    pub fn annotations(&self) -> Vec<Annotation> {
        let draft = self.draft.map(|d| Annotation::new(d.range.file, anchor(d.range), DRAFT_ID));
        self.items.iter().map(|c| Annotation::new(c.range.file, anchor(c.range), c.id.as_str())).chain(draft).collect()
    }
}

/// Whether the annotation `id` is the draft's rather than a saved comment's.
pub fn is_draft(id: &str) -> bool {
    id == DRAFT_ID
}

/// `range` with its ends in reading order: a range dragged upward on one side has its first
/// line last. A range that crosses from one side to the other keeps the order it was made in
/// (the two sides' line numbers do not compare).
pub fn ordered(range: LineRange) -> LineRange {
    let LineRange { file, start, end } = range;
    if start.side == end.side && start.line > end.line { LineRange { file, start: end, end: start } } else { range }
}

/// The line a range's comment shows under: its last, in reading order.
pub fn anchor(range: LineRange) -> LineRef {
    ordered(range).end
}

/// The lines a range covers in words: "line 12", "lines 12 to 15", and "old line 12", "old
/// lines 12 to 15" on the old side. A range across both sides is named for the line it shows
/// under (its [`anchor`]): the two sides' numbers make no range.
pub fn lines_label(range: LineRange) -> String {
    let (start, end) = named_lines(range);
    match (end.side, start == end) {
        (Side::New, true) => t!("editor.diff.comment.line", n = end.line),
        (Side::New, false) => t!("editor.diff.comment.lines", from = start.line, to = end.line),
        (Side::Old, true) => t!("editor.diff.comment.old_line", n = end.line),
        (Side::Old, false) => t!("editor.diff.comment.old_lines", from = start.line, to = end.line),
    }
}

/// The same lines as [`lines_label`], on their own as a caption: "Line 12", "Lines 12 to 15",
/// "Old line 12", "Old lines 12 to 15". Their own strings, not the label capitalised: how a
/// caption starts is the locale's to say.
pub fn lines_caption(range: LineRange) -> String {
    let (start, end) = named_lines(range);
    match (end.side, start == end) {
        (Side::New, true) => t!("editor.diff.comment.caption.line", n = end.line),
        (Side::New, false) => t!("editor.diff.comment.caption.lines", from = start.line, to = end.line),
        (Side::Old, true) => t!("editor.diff.comment.caption.old_line", n = end.line),
        (Side::Old, false) => t!("editor.diff.comment.caption.old_lines", from = start.line, to = end.line),
    }
}

/// The first and last line a range's words name, in reading order.
fn named_lines(range: LineRange) -> (LineRef, LineRef) {
    let LineRange { start, end, .. } = ordered(range);
    // Across the sides the two numbers count different files: name the line it sits under.
    (if start.side == end.side { start } else { end }, end)
}
