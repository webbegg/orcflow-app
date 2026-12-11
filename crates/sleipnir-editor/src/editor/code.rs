//! Editor: rune-kit's `CodeEditor` on our tokens.
//!
//! ```ignore
//! Editor::new("file", &s.file)
//!     .on_edit(|s: &mut App| &mut s.file)
//!     .language("rust")
//!     .on_change(|s: &mut App, _| s.dirty = true)
//!     .build(t)
//! ```
//!
//! The behaviour is rune-kit's (D5): typing, the caret, selection, undo, `Tab` and auto-indent,
//! bracket matching, the keys. What this adds is the look and nothing else: the code face of
//! [`CodeLook`] on rows of [`LINE_H`](crate::look::LINE_H), our syntax colours, the selection
//! colour, our scroll bar, and the defaults (line numbers, the active line and matching brackets
//! on; lines unwrapped; four-space indentation).
//!
//! - **State**: the app holds the `TextEdit` and says where with [`on_edit`](Editor::on_edit); a
//!   view without it draws the text but cannot edit it. [`on_change`](Editor::on_change) runs
//!   after the text changes and [`on_key`](Editor::on_key) first on the focused editor's keys
//!   (return `true` to take one).
//! - **Read only**: [`read_only`](Editor::read_only) keeps focus, selection and Copy and refuses
//!   every edit.
//! - **Find matches**: [`matches`](Editor::matches) paints byte ranges of the text with the
//!   look's `found` ground (the active one's `found_active`) through the editor's `spans`, which
//!   take a background (`Span::bg`), so they layer over the syntax colours. Ranges that are
//!   empty, out of the text or inside a character are left out.
//! - **Size**: [`rows`](Editor::rows) lines tall (twelve by default), or a fixed
//!   [`height`](Editor::height) in points; either way it scrolls inside, both ways while
//!   unwrapped.
//! - **Accessibility**: the field is named "Code editor" (or `.label`).
//!
//! Keyed `<key>` (the field's shell); rune-kit names what is inside it (`scroll`, `code-pane`,
//! `input`).

use std::ops::Range;
use std::rc::Rc;

use rune::{El, KeyEvent, Span, TextEdit, Tx};
use rune_kit::{CodeEditor, IndentStyle};
use sleipnir_i18n::t;
use sleipnir_ui::foundations::Theme;
use sleipnir_ui::palette::scroll_bar;

use crate::look::CodeLook;

/// The lines the editor is tall when the app gives no height.
const DEFAULT_ROWS: usize = 12;
/// How far a match's ground reaches past its characters, in points.
const MATCH_PAD: f32 = 0.0;

type Hook = Box<dyn FnOnce(CodeEditor) -> CodeEditor>;

/// `Editor::new("file", &s.file).on_edit(..).language("rust").build(t)`.
pub struct Editor {
    key: String,
    edit: TextEdit,
    language: Option<String>,
    label: Option<String>,
    read_only: bool,
    wrap: bool,
    line_numbers: bool,
    active_line: bool,
    brackets: bool,
    indent: Option<IndentStyle>,
    tab_width: Option<usize>,
    rows: usize,
    height: Option<f32>,
    matches: Rc<[Range<usize>]>,
    active: Option<usize>,
    hooks: Vec<Hook>,
}

impl Editor {
    pub fn new(key: impl Into<String>, edit: &TextEdit) -> Self {
        Self {
            key: key.into(),
            edit: edit.clone(),
            language: None,
            label: None,
            read_only: false,
            wrap: false,
            line_numbers: true,
            active_line: true,
            brackets: true,
            indent: None,
            tab_width: None,
            rows: DEFAULT_ROWS,
            height: None,
            matches: Rc::default(),
            active: None,
            hooks: Vec::new(),
        }
    }

    /// The language's name or alias for the syntax colours ("rust", "ts", "sql"); none leaves the
    /// text plain.
    pub fn language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(language.into());
        self
    }

    /// The field's accessible name ("Code editor" unless set).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Whether the text refuses edits (focus, selection and Copy still work).
    pub fn read_only(mut self, on: bool) -> Self {
        self.read_only = on;
        self
    }

    /// Whether long lines wrap to the editor's width instead of scrolling sideways (off).
    pub fn wrap(mut self, on: bool) -> Self {
        self.wrap = on;
        self
    }

    /// Whether the line numbers show (on).
    pub fn line_numbers(mut self, on: bool) -> Self {
        self.line_numbers = on;
        self
    }

    /// Whether the caret's line is tinted (on).
    pub fn active_line(mut self, on: bool) -> Self {
        self.active_line = on;
        self
    }

    /// Whether the bracket matching the one at the caret is marked (on).
    pub fn brackets(mut self, on: bool) -> Self {
        self.brackets = on;
        self
    }

    /// What `Tab`, `Shift+Tab` and auto-indent insert and remove (four spaces).
    pub fn indent(mut self, style: IndentStyle) -> Self {
        self.indent = Some(style);
        self
    }

    /// Indents with this many spaces (at least one).
    pub fn tab_width(mut self, spaces: usize) -> Self {
        self.tab_width = Some(spaces);
        self
    }

    /// The lines the editor is tall (twelve), when no [`height`](Self::height) is set.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows;
        self
    }

    /// A fixed height in points, scrolling inside.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// The matches of a search: byte ranges of the text, painted behind it, with `active` (an
    /// index into `ranges`) in the stronger ground. A find's [`shared`](crate::find::Find::shared)
    /// list is kept as it is, not copied.
    pub fn matches(mut self, ranges: impl Into<Rc<[Range<usize>]>>, active: Option<usize>) -> Self {
        self.matches = ranges.into();
        self.active = active;
        self
    }

    /// Where the text lives in the app's state: typing, the caret and the selection edit it.
    pub fn on_edit<S: 'static>(mut self, f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self {
        self.hooks.push(Box::new(move |ed| ed.on_edit(f)));
        self
    }

    /// After the text changes, from typing and from the editing shortcuts alike.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.hooks.push(Box::new(move |ed| ed.on_change(f)));
        self
    }

    /// The app's handler for the focused editor's keys, before its own shortcuts: return `true`
    /// to take a key.
    pub fn on_key<S: 'static>(mut self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self {
        self.hooks.push(Box::new(move |ed| ed.on_key(f)));
        self
    }

    /// The editor's element. `#[track_caller]`: rune-kit keeps a wrapped editor's width under the
    /// place that built it, so two editors on one page are told apart by where each is built.
    #[track_caller]
    pub fn build(self, t: Theme) -> El {
        let look = CodeLook::new(t);
        let spans = match_spans(&self.edit.text, &self.matches, self.active, &look);
        let label = self.label.unwrap_or_else(|| t!("editor.editor.label").to_owned());
        let mut editor = CodeEditor::new(&self.edit)
            .style(look.mono)
            .syntax_theme(look.syntax)
            .selection_color(look.selection)
            .scroll_bar_styled(scroll_bar(t.p))
            .line_numbers(self.line_numbers)
            .highlight_active_line(self.active_line)
            .highlight_matching_brackets(self.brackets)
            .wrap(self.wrap)
            .read_only(self.read_only)
            .rows(self.rows)
            .spans(spans)
            .label(label);
        if let Some(language) = self.language {
            editor = editor.language(language);
        }
        if let Some(style) = self.indent {
            editor = editor.indent(style);
        }
        if let Some(spaces) = self.tab_width {
            editor = editor.tab_width(spaces);
        }
        if let Some(height) = self.height {
            editor = editor.height(height);
        }
        for hook in self.hooks {
            editor = hook(editor);
        }
        editor.build(t.k).key(self.key)
    }
}

/// The spans that paint `ranges` of `text`: each on `look.found`, the `active` one on
/// `look.found_active`. A range that is empty, reaches past the text or starts or ends inside a
/// character paints nothing.
fn match_spans(text: &str, ranges: &[Range<usize>], active: Option<usize>, look: &CodeLook) -> Vec<Span> {
    ranges
        .iter()
        .enumerate()
        .filter(|(_, r)| r.start < r.end && r.end <= text.len() && text.is_char_boundary(r.start) && text.is_char_boundary(r.end))
        .map(|(i, r)| Span::new(r.start, r.end).bg(if active == Some(i) { look.found_active } else { look.found }, MATCH_PAD))
        .collect()
}

#[cfg(test)]
mod tests;
