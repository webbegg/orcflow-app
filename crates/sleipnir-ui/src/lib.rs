//! Sleipnir's UI library for Rune. [`foundations`] holds the [`Theme`](foundations::Theme)
//! handle and the tokens every component paints with, [`elements`] the small pieces views are
//! made of, [`forms`] the controls they take input with, [`feedback`] what says how things
//! are going, [`overlay`] what a view raises above itself, [`layout`] how a window and its
//! pages are laid out, [`navigation`] how people move between an app's places, [`data`]
//! the lists, records and charts they show, [`content`] the prose, code, diffs and images
//! they read and look at, [`typography`] text that changes in place, and [`motion`] what flies
//! between places and how things arrive and leave (see `docs/ui-library.md`).
//!
//! Also here: palettes and themes (`palette`, `themes`),
//! typography and layout tokens (`style`), dialog sizing (`dialog`), the keyboard focus ring
//! (`focus`), scroll containers (`scroller`) and reusable controls (`widgets`).
//!
//! Vendored from opencode-rune's `opencode-ui` (MIT, Copyright (c) 2026 Anomaly; see `NOTICE`).

#![forbid(unsafe_code)]
// Kept as vendored.
#![allow(clippy::large_enum_variant, clippy::type_complexity)]

pub mod content;
pub mod data;
pub mod dialog;
pub mod elements;
pub mod feedback;
pub mod focus;
pub mod forms;
pub mod foundations;
pub mod layout;
pub mod motion;
pub mod navigation;
pub mod overlay;
pub mod palette;
pub mod scroller;
pub mod style;
pub mod themes;
pub mod typography;
pub mod widgets;

/// The icon set: OpenCode's, as the kit draws them (16 pt on a 20 pt grid).
pub use rune_theme_opencode::icons;
