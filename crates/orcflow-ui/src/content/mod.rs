//! Content: what an app shows people to read and look at. Prose (Markdown on our type), a code
//! block with Copy and Wrap, a diff's file header and line counts over rune-kit's DiffView,
//! images in justified rows, and a lightbox that zooms and steps through them.
//!
//! rune-kit draws Markdown, syntax, diffs and image zoom; these pieces style it on our tokens
//! and add what it lacks. Each is a builder keyed in `new` that ends in `.build(t: Theme)`;
//! kit state (a `DiffState`, an `ImageZoom`) belongs to the app. Tests mount pieces with
//! `crate::elements::testing`.

pub mod code_block;
pub mod diff;
pub mod image_gallery;
pub mod lightbox;
pub mod prose;

pub use code_block::CodeBlock;
pub use diff::{DiffFileHeader, DiffMode, DiffOptions, DiffStat, DiffState, DiffView, FileDiff, FileStatus, diff_view, parse_patch};
pub use image_gallery::{ImageGallery, justify};
pub use lightbox::{BoundLightbox, ImageZoom, Lightbox};
pub use prose::{Prose, prose_style};
