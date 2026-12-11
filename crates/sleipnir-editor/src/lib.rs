//! Sleipnir's code surfaces, an optional crate on `sleipnir-ui` (see `docs/ui-library.md`, P8): an
//! app that shows no code never builds it. [`look`] holds a code surface's tokens; [`doc`] what
//! an app keeps for one viewed file and [`view`] the virtualised, read-only view of it; [`find`]
//! finding text in it, with its bar; [`editor`] an editable file on rune-kit's `CodeEditor`, with
//! a status line; [`diff`] what changed, on rune-kit's `DiffView`, with its toolbar and line
//! comments.
//!
//! Each piece is a builder keyed in `new` that ends in `.build(t: Theme) -> El`, like every
//! component: stateless (the file, its selection and the query belong to the app), named for
//! assistive technology, its parts keyed `<key>-<part>`. The view and the find bar are ported
//! from opencode-rune's `opencode-code-view` (MIT, see `NOTICE`) with its session model cut: the
//! pieces take plain text and callbacks. Code always reads left to right, whatever the locale;
//! only what sits around it (the find bar) follows the locale's direction.

#![forbid(unsafe_code)]

pub mod diff;
pub mod doc;
pub mod editor;
pub mod find;
pub mod look;
pub mod view;
