//! Orcflow preferences: the [`Settings`] model, its tolerant JSON form, and a debounced
//! file [`Store`]. No UI here; the desktop app owns the pages and applies side effects.

#![forbid(unsafe_code)]

pub mod durable;
mod model;
mod store;

pub use model::{Corner, DEFAULT_MONO, DEFAULT_SANS, KeyHints, TOAST_SECS, TOAST_SECS_MAX, ReduceMotion, Scheme, Settings, ZOOM_MAX, ZOOM_MIN, families};
pub use store::{DEBOUNCE_SECS, Store, config_dir, default_path, path_in};
