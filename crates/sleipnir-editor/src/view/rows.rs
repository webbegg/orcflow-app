//! The view's rows: a band of lines, a line as a gutter number and its code.
//!
//! Ported from opencode-rune's `opencode-code-view` (`file/view.rs`: `band`, `row`, `line_row`,
//! `gutter_base`, `code_col_base`, MIT, see `NOTICE`) with its comments, trace hooks and the
//! pierre column names cut. A row is kept (`memo`) while what it draws is unchanged, so a press
//! on a number rebuilds the lines whose selection changed and no more.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

use rune::{Anim, El, memo, rich, row, text};
use sleipnir_i18n::t;

use super::spans::{Matches, line_spans};
use super::{NUMBER_INSET, row_key};
use crate::doc::CodeDoc;
use crate::doc::band::{band_lines, band_of};
use crate::doc::text::{MIN_DIGITS, drawn, expand_tabs, name_code};
use crate::look::{CodeLook, LINE_H};

/// What the app's state adds to a row's part: its handlers, which need the app's state type.
pub type Decorate = Rc<dyn Fn(El, u32) -> El>;

/// The width of the number gutter for `digits`-digit numbers: [`NUMBER_INSET`] columns in, the
/// digits (at least [`MIN_DIGITS`]), one column after.
pub fn gutter_w(look: &CodeLook, digits: u32) -> f32 {
    look.columns_w(NUMBER_INSET + digits.max(MIN_DIGITS) as usize + 1)
}

/// A number for what a look draws, for a row to be kept while it is the same.
pub fn look_version(look: &CodeLook) -> u64 {
    let mut h = DefaultHasher::new();
    for c in [look.ground, look.plain, look.number, look.selected_number, look.hover, look.selected, look.selection, look.found, look.found_active] {
        [c.r, c.g, c.b, c.a].map(f32::to_bits).hash(&mut h);
    }
    (look.mono.size.to_bits(), look.adv.to_bits(), look.syntax).hash(&mut h);
    h.finish()
}

/// Everything a row is made of.
pub struct Rows {
    pub key: String,
    pub look: CodeLook,
    pub look_version: u64,
    pub doc: CodeDoc,
    pub matches: Matches,
    pub gutter: Option<Decorate>,
    pub line: Option<Decorate>,
}

impl Rows {
    /// Band `b`: its lines stacked.
    pub fn band(&self, b: usize) -> El {
        rune::col().w_full().children(band_lines(b, self.doc.line_count()).map(|n| self.row(n as u32)))
    }

    /// Line `n`, kept while what it draws stays.
    pub fn row(&self, n: u32) -> El {
        let doc = &self.doc;
        let selected = doc.selection().is_some_and(|s| s.contains(n));
        let cursor = doc.cursor() == n;
        let found = self.matches.in_line(doc.line_range(n).unwrap_or((0, 0)));
        let mut hash = DefaultHasher::new();
        found.hash(&mut hash);
        let version = (self.look_version, doc.version(), doc.wrap(), doc.digits(), selected, cursor, hash.finish(), self.line.is_some());
        memo(row_key(&self.key, n), version, || self.line_el(n, selected, cursor, &found))
    }

    /// Line `n`'s code as drawn, tabs expanded, and its spans: syntax colours with the washes of
    /// the `found` matches (line-local byte ranges, the active one flagged) under them.
    pub fn code(&self, n: u32, found: &[(Range<usize>, bool)]) -> (String, Vec<rune::Span>) {
        // A huge line draws its first `DRAW_MAX` bytes and "…" (`drawn`); the spans past the cut
        // are clipped by `line_spans` to the length drawn.
        let (raw, cut) = drawn(self.doc.line(n).unwrap_or(""));
        let band = self.doc.band(band_of(n as usize));
        let colours = band.as_ref().map_or(&[][..], |b| b.line(n as usize));
        let (mut shown, spans) = expand_tabs(raw, line_spans(&self.look, raw.len(), colours, found));
        if cut {
            shown.push('…');
        }
        (shown, spans)
    }

    fn line_el(&self, n: u32, selected: bool, cursor: bool, found: &[(Range<usize>, bool)]) -> El {
        let (l, doc) = (&self.look, &self.doc);
        let wrap = doc.wrap();
        let raw = doc.line(n).unwrap_or("");
        let fill = if selected { l.selected } else { l.ground };
        let ink = if selected { l.selected_number } else { l.number };

        // The number cell: right-aligned; unwrapped it holds to the leading edge over the code
        // scrolling under it.
        let mut gutter = row()
            .key(format!("{}-gutter-{n}", self.key))
            .w(gutter_w(l, doc.digits()))
            .min_h(LINE_H)
            .self_stretch()
            .pr(l.adv)
            .justify_end()
            .items_start()
            .child(text(n.to_string()).key(format!("{}-number-{n}", self.key)).font(l.mono).color(ink));
        if !wrap {
            gutter = gutter.fill(fill).sticky_left(0.0);
        }
        if let Some(decorate) = &self.gutter {
            gutter = decorate(gutter, n);
        }

        let (shown, spans) = self.code(n, found);
        let code = rich(shown, spans).key(format!("{}-code-{n}", self.key)).font(l.mono).color(l.plain).selectable(true).selection_color(l.selection);
        let code = if wrap { code.w_full().wrap_anywhere() } else { code.single_line() };

        // One Tab stop for the list: the cursor's row. The others take the focus from a press or
        // the line keys. The keyboard's line shows by its fill, as the pointer's does.
        let mut line = row()
            .key(row_key(&self.key, n))
            .w_full()
            .min_h(LINE_H)
            .items_start()
            .fill(fill)
            .role("listitem")
            .label(t!("editor.view.line", line = n, code = name_code(raw)))
            .focusable(true)
            .tab_index(if cursor { 0 } else { -1 })
            .focus_fill(l.hover)
            .no_focus_ring()
            .child(gutter)
            .child(rune::col().grow(1.0).min_w(0.0).px(l.adv).child(code));
        if let Some(decorate) = &self.line {
            line = decorate(line, n);
        }
        if wrap {
            let heights = doc.heights();
            line = line.on_layout_any(move |r, tx| {
                heights.borrow_mut().insert(n, r[3]);
                tx.live_only();
            });
        }
        // A selected line keeps its fill under the pointer.
        if selected { line } else { line.hover(l.hover).hover_motion(Anim::INSTANT, Anim::INSTANT) }
    }
}
