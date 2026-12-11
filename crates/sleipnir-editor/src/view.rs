//! `CodeView`: a virtualised, read-only file.
//!
//! ```ignore
//! CodeView::new("code", &state.doc)
//!     .matches(find.shared(), find.active())
//!     .on_doc(|s: &mut App| &mut s.doc)
//!     .build(t)
//! ```
//!
//! - **Rows**: the text's lines in bands of [`BAND_LINES`] through
//!   Rune's `virtual_rows`, so a 100,000-line file builds only the bands on screen. A row is a
//!   number gutter (numbers right-aligned, faint, a selected line's in the accent) and the code
//!   in the code face with syntax colours ([`CodeDoc::band`](crate::doc::CodeDoc::band)) and the
//!   find matches' washes ([`CodeView::matches`]). Selected lines are filled, a line under the
//!   pointer shows its hover fill.
//! - **Scrolling**: unwrapped, both ways, the number gutter held to the leading edge over code
//!   scrolling under it, the edges fading; wrapped ([`CodeDoc::set_wrap`](crate::doc::CodeDoc::set_wrap)),
//!   lines wrap anywhere and it scrolls down only.
//! - **Selection**: a press on a number selects its line, Shift extends, a drag over the numbers
//!   selects what it crosses, Escape while dragging puts back what was. A click on the code
//!   selects no line: text in the code stays the text's own to select (`selectable`), and copies
//!   with the text's own copy. See [`CodeDoc::press`](crate::doc::CodeDoc::press).
//! - **Keys** (the doc's [`key`](crate::doc::CodeDoc::key)): Up and Down move the cursor line,
//!   Shift extends the selected lines, Page Up and Page Down, Home and End, Escape clears, the
//!   primary modifier with C copies the selected lines. **One focus stop**: the cursor line's
//!   row is the list's only Tab stop; the others take the focus from a press or the keys. Scrolled
//!   away from it, the cursor moves to the first line in sight ([`wire::keep_cursor_in`]), so Tab
//!   always reaches the view; when it lands on a row out of sight (the reader scrolled within a
//!   band), the first line in sight takes it, and the view stays put ([`wire::line_focus`]). The
//!   keyboard's line shows by the hover fill, with no ring.
//! - **Accessibility**: the list is named "Contents of main.rs"; each row is a list item named
//!   "Line 12: let x = 1;" (the line trimmed, and capped in length).
//! - **Not text**: loading, binary, missing and failed docs are one centred quiet line
//!   ([`states`]).
//! - **Code reads left to right** whatever the locale.
//!
//! The view is stateless: it draws a snapshot of the app's [`CodeDoc`] (cheap to take), and
//! [`on_doc`](CodeView::on_doc) says where the app keeps it, so presses and keys change it.
//! Without `on_doc` the rows have no handlers and, since Rune builds a virtual list's rows from
//! the app's state, are all built: for a short snippet, not a file.
//!
//! Keyed `<key>` (the view), `<key>-scroll`, `<key>-rows` (the list), `<key>-band-<b>`,
//! `<key>-line-<n>` (a row), `<key>-gutter-<n>` (its number cell), `<key>-number-<n>` (the
//! number), `<key>-code-<n>`, and for a doc that holds no text `<key>-message`.
//!
//! Ported from opencode-rune's `opencode-code-view` (`file/view.rs`, MIT, see `NOTICE`) with its
//! session model cut: no `Pal`, no line comments, no trace hooks, no find state.

pub mod rows;
pub mod spans;
pub mod states;
pub mod wire;

use std::ops::Range;
use std::rc::Rc;

use rune::{Direction, Drag, El, GrowthSpec, KeyEvent, ScrollPos, ScrollSpec, Tx, col};
use rune_kit::{ScrollBar, ScrollBarStyle};
use sleipnir_i18n::t;
use sleipnir_ui::foundations::{SPACE, Theme};

pub use rows::Rows;
pub use spans::Matches;

use crate::doc::band::band_count;
use crate::doc::{BAND_LINES, CodeDoc};
use crate::look::{CodeLook, LINE_H};
use rows::{Decorate, gutter_w, look_version};

/// How far a scrolling edge fades into the lines running on past it.
pub const EDGE_FADE: f32 = SPACE.xl;
/// How many columns in from the gutter's start a line number begins (room a diff's bar takes).
pub const NUMBER_INSET: usize = 2;
/// Columns of room kept after the widest line (a column before it, a column after).
const CODE_PAD_COLUMNS: usize = 2;

/// The key of the view `key`'s scroll.
pub fn scroll_key(key: &str) -> String {
    format!("{key}-scroll")
}

/// The key of band `band` of the view `key`.
pub fn band_key(key: &str, band: usize) -> String {
    format!("{key}-band-{band}")
}

/// The key of line `n`'s row of the view `key`.
pub fn row_key(key: &str, n: u32) -> String {
    format!("{key}-line-{n}")
}

/// What the virtual list is given, whatever the app's state type is.
struct Bands {
    count: usize,
    version: (u64, usize, bool),
    keys: Rc<[String]>,
    band: Rc<dyn Fn(usize) -> El>,
}

/// Wires the rows to the app's state: the handlers a row takes and the virtual list.
struct Wired {
    gutter: Decorate,
    line: Decorate,
    mount: Box<dyn FnOnce(El, Bands) -> El>,
}

/// `CodeView::new("code", &doc).on_doc(|s: &mut App| &mut s.doc).build(t)`.
pub struct CodeView {
    key: String,
    doc: CodeDoc,
    matches: Matches,
    wired: Option<Wired>,
}

impl CodeView {
    /// A view of `doc` (a snapshot of it, taken here).
    pub fn new(key: impl Into<String>, doc: &CodeDoc) -> Self {
        Self { key: key.into(), doc: doc.clone(), matches: Matches::default(), wired: None }
    }

    /// The find matches to light: byte ranges of the doc's text, in order, and the index of the
    /// active one among them. They wash their text, the active one stronger. A find's
    /// [`shared`](crate::find::Find::shared) list is kept as it is, not copied.
    pub fn matches(mut self, ranges: impl Into<Rc<[Range<usize>]>>, active: Option<usize>) -> Self {
        self.matches = Matches::new(ranges, active);
        self
    }

    /// Where the app keeps the doc: a press on a number, a drag, and the line keys change it
    /// there. The doc must be the one this view was given.
    pub fn on_doc<S: 'static>(mut self, doc: impl for<'a> Fn(&'a mut S) -> &'a mut CodeDoc + 'static) -> Self {
        let doc: Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut CodeDoc> = Rc::new(doc);
        let (on_gutter, on_line, on_seen) = (doc.clone(), doc.clone(), doc);
        let view = self.key.clone();
        self.wired = Some(Wired {
            gutter: Rc::new(move |el: El, n: u32| {
                let doc = on_gutter.clone();
                el.on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| wire::gutter_drag(doc(s), n, d, tx))
            }),
            line: Rc::new(move |el: El, n: u32| {
                let (doc, view) = (on_line.clone(), view.clone());
                let (focus_doc, focus_view) = (doc.clone(), view.clone());
                el.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| wire::line_key(doc(s), &view, n, ev, tx))
                    .on_focus_change(move |s: &mut S, gained, tx: &mut Tx| wire::line_focus(focus_doc(s), &focus_view, n, gained, tx))
            }),
            mount: Box::new(move |list, bands| {
                let Bands { count, version, keys, band } = bands;
                list.growth(GrowthSpec::default())
                    .virtual_rows(count, LINE_H * BAND_LINES as f32, move |_: &S, b| keys[b].clone().into(), move |_: &S, b| band(b))
                    .virtual_rows_version(version)
                    .on_visible_rows(move |s: &mut S, bands| wire::keep_cursor_in(on_seen(s), bands))
            }),
        });
        self
    }

    pub fn build(self, t: Theme) -> El {
        let look = CodeLook::new(t);
        if let Some(message) = states::build(t, &look, &self.key, &self.doc) {
            return message;
        }
        let ground = look.ground;
        let key = self.key;
        let doc = self.doc;
        let (count, wrap) = (doc.line_count(), doc.wrap());
        let bands = band_count(count);
        let width = gutter_w(&look, doc.digits()) + look.columns_w(doc.columns() + CODE_PAD_COLUMNS);
        let list = col()
            .key(format!("{key}-rows"))
            .w_full()
            .pb(EDGE_FADE)
            .selection_group(true)
            .role("list")
            .label(t!("editor.view.contents", name = doc.name()));
        let list = if wrap { list } else { list.min_w(width) };

        let (gutter, line) = self.wired.as_ref().map_or((None, None), |w| (Some(w.gutter.clone()), Some(w.line.clone())));
        let rows = Rc::new(Rows { key: key.clone(), look_version: look_version(&look), look, matches: self.matches, doc: doc.clone(), gutter, line });
        let list = match self.wired {
            Some(wired) => {
                let keys: Rc<[String]> = (0..bands).map(|b| band_key(&key, b)).collect();
                let band = Rc::new(move |b| rows.band(b));
                (wired.mount)(list, Bands { count: bands, version: (doc.version(), count, wrap), keys, band })
            }
            None => list.children((0..bands).map(|b| rows.band(b))),
        };

        let seen = doc.seen();
        let scroll = col()
            .key(scroll_key(&key))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .on_scroll_offset(move |at: ScrollPos| seen.set([at.offset[1], at.viewport[1]]));
        let scroll = if wrap { scroll } else { scroll.scroll_xy().scroll_edge_fade(EDGE_FADE) };
        let scroll = scroll.child(list).scroll_bar_styled(ScrollBarStyle::scroll_view(t.k));
        col().key(key).dir(Direction::Ltr).w_full().grow(1.0).min_h(0.0).fill(ground).child(scroll)
    }
}

#[cfg(test)]
mod tests;
