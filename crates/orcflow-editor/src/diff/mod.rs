//! Diffs (S19, D24): rune-kit's public `DiffView` and `DiffState` on our tokens, with what an
//! app reviewing changes puts around them.
//!
//! - [`viewer`]: `DiffViewer`, the diff itself: `orcflow-ui`'s `diff_view` (our file headers)
//!   with the `LineInfo` fold rows, every label in the app's language, our scroll bar and one
//!   focus stop whose keys go to `DiffState::key`.
//! - [`find`]: `DiffFind`, find in a diff: a `Find` over the hunks' lines that says which file
//!   and line each match is on, for the viewer to wash and the app to scroll to.
//! - [`toolbar`]: `DiffToolbar`, the row above it: unified or split, wrap, which file is in
//!   sight with Previous and Next, and collapse or expand every file.
//! - [`comments`]: what an app keeps of line comments (`Comments`), and the card and composer
//!   the viewer shows under a line.
//!
//! The app holds the `DiffState` (and the comments); the pieces only draw it and say what was
//! pressed. Code reads left to right whatever the locale; the toolbar follows the locale.
//!
//! Not here yet (D24): arrow keys (rune-kit has j and k, and no public row cursor,
//! anomalyco/rune#4322), and the rows' own look (rune-kit now takes one, #4320).

pub mod comments;
pub mod find;
pub mod toolbar;
pub mod viewer;

/// rune-kit's diff types an app wiring these pieces names, so it needs no rune-kit of its own.
pub use rune_kit::diff::{Annotation, DiffMode, DiffState, FileDiff, LineRange, LineRef, Side};
