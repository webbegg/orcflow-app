//! Motion helpers: an element flying between two places ([`Flight`], over Rune's `El::matched`)
//! and enter/exit presets ([`presence`], over `Transition`). The timings are the tokens in
//! [`crate::foundations::motion`]. Under Reduce Motion Rune matches nothing and jumps scale and
//! travel, so an element fades in place instead of travelling.

pub mod flight;
pub mod presence;

pub use flight::Flight;
