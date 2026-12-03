//! Orcflow preferences: the [`Settings`] model, its tolerant JSON form, and a debounced
//! file [`Store`]. No UI here; the desktop app owns the pages and applies side effects.

#![forbid(unsafe_code)]

mod model;
mod store;

pub use model::{DEFAULT_MONO, DEFAULT_SANS, KeyHints, ReduceMotion, Scheme, Settings, ZOOM_MAX, ZOOM_MIN, families};
pub use store::{DEBOUNCE_SECS, Store, default_path};
