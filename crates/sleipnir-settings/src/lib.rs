//! Sleipnir preferences: the [`Settings`] model, its tolerant JSON form, and a debounced
//! file [`Store`]. No UI here; the desktop app owns the pages and applies side effects.

#![forbid(unsafe_code)]

pub mod durable;
mod model;
mod store;

pub use model::{
    Corner, DEFAULT_MONO, DEFAULT_SANS, KeyHints, ReduceMotion, Scheme, Settings, TOAST_SECS, TOAST_SECS_MAX, ZOOM_MAX, ZOOM_MIN, families,
};
pub use store::{DATA_DIR_ENV, DEBOUNCE_SECS, Store, app_dir, app_dir_name, config_dir, config_dir_with, default_path, path_in};
