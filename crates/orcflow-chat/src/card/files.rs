//! FileChanges: a card of the files a turn changed, each opening to its diff.
//!
//! Ported from opencode-rune's session-view `tools/files.rs` (MIT, Copyright (c) 2026 Anomaly;
//! see `NOTICE`) with its tool-call model, its grouping of calls by path, the diagnostics under a
//! file and the Pierre diff column (`tools/diff.rs`) cut: a row is a file the app already knows
//! about, and its diff is [`content::diff_view`](orcflow_ui::content::diff_view) (D21).
//!
//! ```ignore
//! let files = changes.iter().enumerate().map(|(i, c)| {
//!     let row = FileRow::new(&c.path, c.status).lines(c.added, c.removed);
//!     // The diff of an open file: the library's view, one file, its own header left out.
//!     if s.open.contains(&i) {
//!         let view = diff_view(t, format!("diff-{i}"), move |s: &App| &s.diffs[i], move |s: &mut App| &mut s.diffs[i])
//!             .file_header(|_, _, _| el());
//!         row.diff(view.build(s, t.k))
//!     } else { row }
//! });
//! FileChanges::new("changes", files.collect())
//!     .on_toggle(|s: &mut App, i, _| s.toggle(i))
//!     .build(t)
//! ```
//!
//! - **Card**: a [`RADIUS`]`.lg` card with a hairline in the muted border, one row per file, a
//!   hairline between rows. A row is the library's [`DiffFileHeader`]: the status letter in its
//!   tone, the name, its muted folder and the `+N −M` counts ([`DiffStat`](
//!   orcflow_ui::content::DiffStat)): a new file shows `+N`, a deleted one `−M`.
//! - **Open**: a row given a [`diff`](FileRow::diff) is open: its header reads expanded and the
//!   diff stands flush beneath it, on layer 1 under a hairline. The app holds which files are
//!   open and builds the diff for those only; the diff keeps its own state (a
//!   [`DiffState`](orcflow_ui::content::diff::DiffState) in the app). `diff_view` draws a header
//!   per file of its own: leave its header out (`.file_header(|_, _, _| el())`, the row is the
//!   header) and give it no height. The card sizes the box: the diff's own height, up to
//!   [`DIFF_H`], past which the diff scrolls inside it (see **Fit**).
//! - **Fit** (a workaround for rune-kit, upstream report pending): rune-kit's `DiffView` lays a
//!   44 pt header row above each file's first line even when `file_header` returns nothing, an
//!   empty band (it was the blank gap above the diff the card used to show), and it has no
//!   public way to leave that row out or to ask the view how tall its lines are: its header
//!   height is a private const, and what it draws is a layout it keeps under its own key. So
//!   the card mirrors both: the view fills what it is given and its rows (`<view>/scroll/rows`,
//!   the view's internal key) say how tall they stand, so the box reads that from the last
//!   layout (the first frame already has it: a layout read settles in its commit) and takes
//!   `min(rows − `[`KIT_HEADER_H`]`, DIFF_H)`. The box draws the view that much higher and clips
//!   it, so the first line stands flush under the row's hairline. The same clip hides the
//!   view's sticky header while it scrolls. Between hunks the view's own separator rows stay (a
//!   gap line of its own, not blank space). Until the rows are laid out, the box is [`DIFF_H`].
//!   If rune-kit renames the key or changes the header, the layout read finds nothing and the
//!   box falls back to [`DIFF_H`]; a test (`a_short_diffs_box_is_its_own_height`) notices.
//! - **One file per row**: only the first file's header row is hidden. A [`FileRow`]'s diff holds
//!   one file (a card of several files has a row, and a `DiffState`, each); a `DiffState` with
//!   several still fits whole (the box takes the rows up to [`DIFF_H`] and no line is cut off),
//!   but the later files keep their empty header band between them. The element handed to
//!   [`FileRow::diff`] carries no file count to check, so this is documented and tested (with a
//!   two-file `DiffState`), not asserted.
//! - **Toggle**: with [`on_toggle`](FileChanges::on_toggle) every header is a button with an
//!   arrow that reads expanded or collapsed, and a press calls back with the file's index; the
//!   app flips it in its open set. Without it the rows are plain headers: no arrow, no focus
//!   stop.
//! - **Accessibility**: the card is a `group` named "Changed files"; a header is named
//!   like "Added src/lib.rs, 12 lines added, 3 removed" by [`DiffFileHeader`], a `button` with its expanded state
//!   when it toggles.
//!
//! Keyed `<key>` (the card); per file `i`: the header `<key>-file-<i>` (its parts are
//! `DiffFileHeader`'s: `-arrow`, `-status`, `-name`, `-dir`, `-stat`), the hairline above it
//! `<key>-rule-<i>`, and, open, the hairline `<key>-diff-rule-<i>` and the body `<key>-diff-<i>`
//! holding the app's diff. Stateless: which files are open, and the diffs, are the app's.
//!
//! An added or deleted file shows its counts like any other: the status letter (A or D, in its
//! tone) and the header's accessible name ("Added src/new.rs, ...", "Deleted docs/old.md, ...")
//! say what happened to the file, so the counts stand alone.

use std::rc::Rc;

use orcflow_i18n::t;
use orcflow_ui::content::diff::{DiffFileHeader, FileStatus};
use orcflow_ui::foundations::{RADIUS, Theme};
use rune::memo::layout_size;
use rune::{El, Tx, col, el};

/// The tallest an open file's diff box stands: a longer diff scrolls inside it, a shorter one
/// makes the box its own height (`fit`).
pub const DIFF_H: f32 = 240.0;
/// The header row rune-kit's `DiffView` lays above each file's first line, empty or not
/// (its `HEADER_H`, not public): 44 pt.
pub const KIT_HEADER_H: f32 = 44.0;

/// The box height for a diff whose rows stand `rows` tall (the view's `rows` element, header row
/// included), if laid out: the rows without the header row, at most [`DIFF_H`]; [`DIFF_H`] while
/// they are not laid out yet.
pub fn fit(rows: Option<f32>) -> f32 {
    rows.map_or(DIFF_H, |rows| (rows - KIT_HEADER_H).clamp(0.0, DIFF_H))
}

/// The box height for the built `diff`, read from the view's last layout through its key.
fn box_height(diff: &El) -> f32 {
    fit(diff.key_ref().and_then(|key| layout_size(&format!("{key}/scroll/rows"))).map(|[_, h]| h))
}

/// Gives a header its press for file `index`: what [`FileChanges::on_toggle`] keeps, and
/// [`TurnDiff`](super::TurnDiff) passes down.
pub(super) type Press = Rc<dyn Fn(DiffFileHeader, usize) -> DiffFileHeader>;

/// One changed file: its path, what happened to it, its counts and, when open, its diff.
pub struct FileRow {
    path: String,
    status: FileStatus,
    added: usize,
    removed: usize,
    diff: Option<El>,
}

impl FileRow {
    pub fn new(path: impl Into<String>, status: FileStatus) -> Self {
        Self { path: path.into(), status, added: 0, removed: 0, diff: None }
    }

    /// The lines added and removed in the file.
    pub fn lines(mut self, added: usize, removed: usize) -> Self {
        self.added = added;
        self.removed = removed;
        self
    }

    /// The row is open, showing this diff flush beneath its header. The diff is of this one
    /// file (see **One file per row** in the module docs).
    pub fn diff(mut self, diff: El) -> Self {
        self.diff = Some(diff);
        self
    }

    /// The lines added and removed.
    pub fn counts(&self) -> (usize, usize) {
        (self.added, self.removed)
    }

    /// Whether the row is open.
    pub fn is_open(&self) -> bool {
        self.diff.is_some()
    }
}

/// `FileChanges::new("changes", rows).on_toggle(..).build(t)`.
pub struct FileChanges {
    key: String,
    files: Vec<FileRow>,
    press: Option<Press>,
}

impl FileChanges {
    pub fn new(key: impl Into<String>, files: Vec<FileRow>) -> Self {
        Self { key: key.into(), files, press: None }
    }

    /// A header was pressed, by pointer or keyboard: the file's index in `files`. The app opens
    /// or shuts it. It makes every header a button with an arrow.
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        self.press = Some(toggle_press(f));
        self
    }

    /// A press kept earlier ([`toggle_press`]), for a card that wraps this one.
    pub(super) fn press(mut self, press: Option<Press>) -> Self {
        self.press = press;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let mut card = col()
            .key(key.clone())
            .role("group")
            .label(t!("chat.card.files"))
            .w_full()
            .radius(RADIUS.lg)
            .fill(t.k.c.bg_base)
            .border(t.hair, t.border_muted())
            .border_layout()
            .clip_rounded(RADIUS.lg);
        for (i, file) in self.files.into_iter().enumerate() {
            if i > 0 {
                card = card.child(rule(t, format!("{key}-rule-{i}")));
            }
            let open = file.diff.is_some();
            let mut head = DiffFileHeader::new(format!("{key}-file-{i}"), file.path, file.status).lines(file.added, file.removed);
            if let Some(press) = &self.press {
                head = press(head.expanded(open), i);
            }
            card = card.child(head.build(t));
            if let Some(diff) = file.diff {
                // The box fits the diff; the view stands its empty header row above the box's top.
                let height = box_height(&diff);
                let view = col().pin(Some(0.0), Some(-KIT_HEADER_H), Some(0.0), Some(0.0)).child(diff);
                card = card
                    .child(rule(t, format!("{key}-diff-rule-{i}")))
                    .child(col().key(format!("{key}-diff-{i}")).w_full().h(height).fill(t.k.c.layer_01).clip_soft(0.0).child(view));
            }
        }
        card
    }
}

/// What [`FileChanges::on_toggle`] keeps: a header's press that calls `f` with the file's index.
pub(super) fn toggle_press<S: 'static>(f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Press {
    let f = Rc::new(f);
    Rc::new(move |head, index| {
        let f = f.clone();
        head.on_press(move |s: &mut S, tx: &mut Tx| f(s, index, tx))
    })
}

/// A hairline across the card.
fn rule(t: Theme, key: String) -> El {
    el().key(key).w_full().h(t.hair).fill(t.border_muted()).a11y_hidden()
}

#[cfg(test)]
mod tests;
