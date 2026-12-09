//! `CodeDoc`: what an app holds for one viewed file.
//!
//! The file's content as [`Content`] (loading, text, binary, missing or failed), and for text its
//! lines ([`text::Lines`]: where each starts, the digits its numbers need, the widest line), its
//! syntax colours kept per band of [`BAND_LINES`] lines ([`band`]), the wrap setting, the
//! selected lines and the gesture on the line numbers that makes them ([`select`]), the cursor
//! line the keys move ([`keys`]) and the heights wrapped rows came to (for a drag down the
//! numbers).
//!
//! Ported from opencode-rune's `opencode-code-view` (`file/state.rs`'s `CodeDocState`, MIT, see
//! `NOTICE`) with its session model cut: no worker threads (a text is split and a band coloured
//! when first asked for, on the thread that draws), no find state (the app finds, and gives the
//! view its matches), no line comments. The doc clones in constant time (its text and its
//! cache are shared), so a view takes a snapshot of it each time it is built, and the app's
//! handlers change the one it holds through [`CodeView::on_doc`](crate::view::CodeView::on_doc).
//!
//! A *text version* names the text a doc holds: [`CodeDoc::version`] changes whenever its
//! content or its language does. The coloured bands are kept with the text (a new text starts
//! them again) by the language they were coloured as.

pub mod band;
pub mod keys;
pub mod select;
pub mod text;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use rune::Tx;
use rune_kit::line_selection::LineSelection;
use rune_kit::syntax::lang_for_path;

pub use band::{BAND_LINES, Band};
pub use keys::Outcome;
pub use select::LineRange;
pub use text::Lines;

use crate::look::LINE_H;

/// Lines kept above the one `scroll_to_line` brings to the top of the view, so it is not
/// flush against the edge.
pub const LINES_ABOVE: u32 = 3;
/// How far past the view's edge, in points, a row still counts as in sight: layout rounding.
const SIGHT_SLOP: f32 = 0.5;

/// What a doc holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Content {
    /// The file is being read.
    #[default]
    Loading,
    /// A text, shown as lines.
    Text,
    /// Not text: shown as a line saying so, with the size the app gives (`"2.4 MB"`).
    Binary { size: String },
    /// The file is not there.
    Missing,
    /// Its read failed (not a missing file): what was being done, and why it failed.
    Failed { what: String, why: String },
}

/// A text with its lines and the colour of the bands asked for so far.
struct Body {
    lines: Lines,
    /// The bands coloured so far, by the language they were coloured as and their index: clones
    /// share the text and this cache, and one may be told another language.
    bands: RefCell<HashMap<BandAt, Rc<Band>>>,
}

/// Where a coloured band is kept: the language it was coloured as, and its index.
type BandAt = (Option<&'static str>, usize);

/// The next text version: unique across docs, so a view never takes one doc's rows for another's.
fn next_version() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// One viewed file. See the [module docs](self).
#[derive(Clone)]
pub struct CodeDoc {
    name: String,
    lang: Option<&'static str>,
    content: Content,
    body: Option<Rc<Body>>,
    version: u64,
    wrap: bool,
    /// The selected lines and the press on the numbers making them.
    sel: LineSelection<u32>,
    /// The line the keys move, 1-based.
    cursor: u32,
    /// The heights wrapped rows were laid out at, by line.
    heights: Rc<RefCell<HashMap<u32, f32>>>,
    /// Where the view's scroll was last laid out: its offset down and its height, in points.
    /// Shared by clones, as `heights` is: the view sets it through the clone it holds. A doc
    /// shown in two views at once judges sight by the one laid out last.
    seen: Rc<Cell<[f32; 2]>>,
}

impl fmt::Debug for CodeDoc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CodeDoc").field("name", &self.name).field("content", &self.content).field("lines", &self.line_count()).finish()
    }
}

impl CodeDoc {
    /// A doc for the file called `name` (its language is taken from the name), still loading.
    pub fn new(name: impl Into<String>) -> CodeDoc {
        let name = name.into();
        CodeDoc {
            lang: lang_for_path(&name),
            name,
            content: Content::Loading,
            body: None,
            version: next_version(),
            wrap: false,
            sel: LineSelection::default(),
            cursor: 1,
            heights: Rc::default(),
            seen: Rc::default(),
        }
    }

    /// [`CodeDoc::new`] holding `text`.
    pub fn with_text(name: impl Into<String>, text: &str) -> CodeDoc {
        let mut doc = CodeDoc::new(name);
        doc.set_text(text);
        doc
    }

    /// The doc holds `text`. The selected lines and the cursor stay, kept inside the new text.
    pub fn set_text(&mut self, text: &str) {
        self.body = Some(Rc::new(Body { lines: Lines::new(text), bands: RefCell::default() }));
        self.content = Content::Text;
        self.changed();
        let last = self.line_count() as u32;
        self.cursor = self.cursor.clamp(1, last);
        if self.selection().is_some_and(|s| s.start > last || s.end > last) {
            self.set_selection(None);
        }
    }

    /// The file is being read again.
    pub fn set_loading(&mut self) {
        self.replace(Content::Loading);
    }

    /// The file is not text; `size` is what the line saying so shows (`"2.4 MB"`).
    pub fn set_binary(&mut self, size: impl Into<String>) {
        self.replace(Content::Binary { size: size.into() });
    }

    /// The file is not there.
    pub fn set_missing(&mut self) {
        self.replace(Content::Missing);
    }

    /// Its read failed: `what` was being done and `why` it did not work.
    pub fn set_failed(&mut self, what: impl Into<String>, why: impl Into<String>) {
        self.replace(Content::Failed { what: what.into(), why: why.into() });
    }

    /// Content that is not text: no lines, nothing selected.
    fn replace(&mut self, content: Content) {
        self.body = None;
        self.content = content;
        self.changed();
        self.sel = LineSelection::default();
        self.cursor = 1;
    }

    /// The text changed: a new version, and what was kept for the old one is dropped.
    fn changed(&mut self) {
        self.version = next_version();
        self.heights.borrow_mut().clear();
    }

    /// The file's name, as the list's name and the "not found" line say it.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn content(&self) -> &Content {
        &self.content
    }

    /// Whether the doc holds a text (and so has lines).
    pub fn is_text(&self) -> bool {
        self.body.is_some()
    }

    /// The language the text is coloured as: from the file's name, unless [`set_language`](Self::set_language) said.
    pub fn language(&self) -> Option<&'static str> {
        self.lang
    }

    /// Colours the text as `lang` (a name rune-kit's highlighter knows) rather than by the file's
    /// name; `None` draws it plain. Bands are coloured again in the new language (a clone keeps
    /// its own).
    pub fn set_language(&mut self, lang: Option<&'static str>) {
        if self.lang != lang {
            self.lang = lang;
            self.changed();
        }
    }

    /// The text version: changes whenever the content or the language does.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// The whole text (empty when the doc holds none).
    pub fn text(&self) -> &str {
        self.body.as_ref().map_or("", |b| b.lines.text())
    }

    /// The text's lines, when it holds one.
    pub fn lines(&self) -> Option<&Lines> {
        self.body.as_ref().map(|b| &b.lines)
    }

    /// How many lines the text has: none when the doc holds no text, else at least one.
    pub fn line_count(&self) -> usize {
        self.lines().map_or(0, Lines::len)
    }

    /// Line `n` (1-based) without its line ending.
    pub fn line(&self, n: u32) -> Option<&str> {
        self.lines()?.line(n as usize)
    }

    /// Line `n`'s byte range in [`text`](Self::text), without its line ending: what the app's
    /// matches are laid against.
    pub fn line_range(&self, n: u32) -> Option<(usize, usize)> {
        self.lines()?.range(n as usize)
    }

    /// How many digits the line numbers take.
    pub fn digits(&self) -> u32 {
        text::digits(self.line_count())
    }

    /// The widest line, in columns, with tabs expanded.
    pub fn columns(&self) -> usize {
        self.lines().map_or(0, Lines::columns)
    }

    /// Whether long lines wrap (anywhere) rather than scroll sideways.
    pub fn wrap(&self) -> bool {
        self.wrap
    }

    pub fn set_wrap(&mut self, wrap: bool) {
        if self.wrap != wrap {
            self.wrap = wrap;
            self.heights.borrow_mut().clear();
        }
    }

    /// The syntax colour of band `band` in the doc's language, made when first asked for and kept
    /// with the text ([`band::KEPT_BANDS`] at most): a new text starts the cache again, a new
    /// language looks up bands of its own.
    pub fn band(&self, band: usize) -> Option<Rc<Band>> {
        let body = self.body.as_ref()?;
        let at = (self.lang, band);
        if let Some(kept) = body.bands.borrow().get(&at) {
            return Some(kept.clone());
        }
        let made = Rc::new(Band::new(self.lang, &body.lines, band));
        let mut kept = body.bands.borrow_mut();
        if kept.len() >= band::KEPT_BANDS {
            kept.clear();
        }
        kept.insert(at, made.clone());
        Some(made)
    }

    /// Where the view's scroll was last laid out, shared with the view that sets it.
    pub(crate) fn seen(&self) -> Rc<Cell<[f32; 2]>> {
        self.seen.clone()
    }

    /// The first line wholly in sight (the one partly in sight when none is wholly), from where
    /// the view was last laid out; none when wrapped (rows of many heights) or before a layout.
    pub(crate) fn first_in_sight(&self) -> Option<u32> {
        let [top, height] = self.seen.get();
        if self.wrap || height <= 0.0 || self.line_count() == 0 {
            return None;
        }
        let whole = (top / LINE_H).ceil();
        let first = if (whole + 1.0) * LINE_H <= top + height { whole } else { (top / LINE_H).floor() };
        Some((first as u32 + 1).min(self.line_count() as u32))
    }

    /// Whether line `n` is wholly in sight, from where the view was last laid out; true when that
    /// is not known ([`first_in_sight`](Self::first_in_sight)).
    pub(crate) fn in_sight(&self, n: u32) -> bool {
        let [top, height] = self.seen.get();
        if self.wrap || height <= 0.0 {
            return true;
        }
        let y = (n.saturating_sub(1)) as f32 * LINE_H;
        y >= top - SIGHT_SLOP && y + LINE_H <= top + height + SIGHT_SLOP
    }

    /// The row heights laid out so far, shared with the rows that report them.
    pub(crate) fn heights(&self) -> Rc<RefCell<HashMap<u32, f32>>> {
        self.heights.clone()
    }

    /// Jumps the view keyed `key` to line `line`, which shows [`LINES_ABOVE`] rows below the top,
    /// and makes it the cursor line. With `select` it is the selected line too.
    pub fn scroll_to_line(&mut self, key: &str, line: u32, select: bool, tx: &mut Tx) {
        let count = self.line_count();
        if count == 0 {
            return;
        }
        let at = line.clamp(1, count as u32);
        self.cursor = at;
        if select {
            self.set_selection(Some(LineRange { start: at, end: at }));
        }
        tx.instant();
        tx.scroll_to_y(crate::view::scroll_key(key), scroll_top(at, count));
    }
}

/// How far down the content to scroll so line `line` (clamped to the file) shows
/// [`LINES_ABOVE`] rows below the view's top: the top line's row, in points.
pub fn scroll_top(line: u32, count: usize) -> f32 {
    let at = line.clamp(1, (count as u32).max(1));
    (at.saturating_sub(LINES_ABOVE).max(1) - 1) as f32 * LINE_H
}

#[cfg(test)]
mod tests;
