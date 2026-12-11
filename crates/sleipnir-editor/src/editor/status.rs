//! StatusLine: where the caret is and how the file is set, in one quiet row.
//!
//! ```ignore
//! StatusLine::of("status", &s.file)               // "Ln 12, Col 4 · Plain text · LF"
//!     .language(Some("Rust"))                     // "Ln 12, Col 4 · Rust · LF"
//!     .indent(Indent::Spaces, 4)                  // "… · Spaces: 4 · LF"
//!     .build(t)
//! ```
//!
//! - **Parts**, in order, joined by a faint dot: the position (`Ln 12, Col 4`), the language the
//!   app names (`Plain text` when it names none), the indentation (`Spaces: 4` or `Tab size: 4`,
//!   left out until [`indent`](StatusLine::indent) is called) and the line ending (`LF` or
//!   `CRLF`, left out until [`ending`](StatusLine::ending) is called, which
//!   [`StatusLine::of`] does from the text).
//! - **Look**: the meta size in the faint ink with tabular digits, so the numbers hold their
//!   places as the caret moves. Under a right-to-left locale the row mirrors: the position
//!   stands at the right.
//! - **Accessibility**: a `status` named "Editor status" whose value is the line's words.
//!
//! Keyed `<key>` (the row) and `<key>-position`, `<key>-language`, `<key>-indent`,
//! `<key>-ending`, with the dots between them `<key>-sep-<n>`.
//!
//! [`caret_position`] and [`line_ending`] are the pure functions behind it.

use rune::{El, TextEdit, row, text};
use sleipnir_i18n::t;
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};

use super::{flow, rtl};

/// The row's height.
const STATUS_H: f32 = SPACE.xl;
/// The room either side of a dot.
const GAP: f32 = SPACE.xs;
/// The dot between two parts, and how a screen reader hears it.
const DOT: &str = "·";
const SPOKEN_SEP: &str = " · ";

/// How a file's lines end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineEnding {
    /// `\n`.
    #[default]
    Lf,
    /// `\r\n`.
    Crlf,
}

/// How a file is indented: with spaces or with tabs, and by how many columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Indent {
    Spaces,
    Tabs,
}

/// Where byte `byte` of `text` stands, as a 1-based line and column.
///
/// - The **column** counts characters (Unicode scalar values), as VS Code's "Col" does, not bytes
///   and not display widths: a tab is one column, as is a wide or an accented letter.
/// - A line **breaks** at `\n`; `\r\n` is one break, and a lone `\r` is a character of its line.
///   A caret between the `\r` and the `\n` of a break stands at the end of its line, so the
///   `\r` takes no column.
/// - A `byte` **inside a character** counts as the start of that character; one **past the end**
///   is the end of the text.
/// - An empty text is `(1, 1)`.
pub fn caret_position(text: &str, byte: usize) -> (usize, usize) {
    let mut at = byte.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let before = &text[..at];
    let line = before.matches('\n').count() + 1;
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    let mut col = text[start..at].chars().count();
    if before.ends_with('\r') && text[at..].starts_with('\n') {
        col -= 1;
    }
    (line, col + 1)
}

/// How `text`'s lines end: the first break decides (`\r\n` is CRLF, a bare `\n` is LF); a text
/// with no break is LF.
pub fn line_ending(text: &str) -> LineEnding {
    match text.find('\n') {
        Some(i) if text[..i].ends_with('\r') => LineEnding::Crlf,
        _ => LineEnding::Lf,
    }
}

/// `StatusLine::new("status").position(12, 4).language(Some("Rust")).indent(Indent::Spaces, 4).ending(LineEnding::Lf).build(t)`.
pub struct StatusLine {
    key: String,
    line: usize,
    col: usize,
    language: Option<String>,
    indent: Option<(Indent, usize)>,
    ending: Option<LineEnding>,
}

impl StatusLine {
    /// A line at `Ln 1, Col 1` in plain text, with no indentation or line ending shown.
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), line: 1, col: 1, language: None, indent: None, ending: None }
    }

    /// A line for `edit`: its caret (where the selection ends) and its text's line ending.
    pub fn of(key: impl Into<String>, edit: &TextEdit) -> Self {
        let (line, col) = caret_position(&edit.text, edit.focus);
        Self::new(key).position(line, col).ending(line_ending(&edit.text))
    }

    /// The caret's 1-based line and column.
    pub fn position(mut self, line: usize, col: usize) -> Self {
        self.line = line;
        self.col = col;
        self
    }

    /// The language's name as the app calls it ("Rust"); none reads "Plain text".
    pub fn language(mut self, name: Option<&str>) -> Self {
        self.language = name.map(str::to_owned);
        self
    }

    /// How the file is indented: with spaces (`Spaces: 4`) or tabs of that size (`Tab size: 4`).
    pub fn indent(mut self, kind: Indent, n: usize) -> Self {
        self.indent = Some((kind, n));
        self
    }

    /// How the file's lines end.
    pub fn ending(mut self, ending: LineEnding) -> Self {
        self.ending = Some(ending);
        self
    }

    /// The parts that show, in order: each its key suffix and its words.
    fn parts(&self) -> Vec<(&'static str, String)> {
        let mut parts = vec![("position", t!("editor.status.position", line = self.line, col = self.col))];
        let language = self.language.as_deref().map_or_else(|| t!("editor.status.plain").to_owned(), str::to_owned);
        parts.push(("language", language));
        match self.indent {
            Some((Indent::Spaces, n)) => parts.push(("indent", t!("editor.status.spaces", n = n))),
            Some((Indent::Tabs, n)) => parts.push(("indent", t!("editor.status.tabs", n = n))),
            None => {}
        }
        match self.ending {
            Some(LineEnding::Lf) => parts.push(("ending", t!("editor.status.lf").to_owned())),
            Some(LineEnding::Crlf) => parts.push(("ending", t!("editor.status.crlf").to_owned())),
            None => {}
        }
        parts
    }

    pub fn build(self, t: Theme) -> El {
        self.build_in(t, rtl())
    }

    /// [`build`](Self::build) for a locale that runs right to left (`rtl`) or not.
    fn build_in(self, t: Theme, rtl: bool) -> El {
        let parts = self.parts();
        let spoken = parts.iter().map(|(_, words)| words.as_str()).collect::<Vec<_>>().join(SPOKEN_SEP);
        let font = t.tabular(t.font(TextRole::Meta));
        let ink = t.faint();
        let key = self.key;
        let mut line = row()
            .key(key.clone())
            .role("status")
            .label(t!("editor.status.label"))
            .a11y_value(spoken)
            .w_full()
            .h(STATUS_H)
            .center_y()
            .gap(GAP)
            .dir(flow(rtl));
        for (n, (part, words)) in parts.into_iter().enumerate() {
            if n > 0 {
                line = line.child(text(DOT).key(format!("{key}-sep-{}", n - 1)).font(font).color(ink).nowrap().a11y_hidden());
            }
            line = line.child(text(words).key(format!("{key}-{part}")).font(font).color(ink).nowrap().a11y_hidden());
        }
        line
    }
}

#[cfg(test)]
mod tests;
