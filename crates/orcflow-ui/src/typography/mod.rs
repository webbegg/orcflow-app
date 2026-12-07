//! Typography in motion: text that changes in place without a jump. A number whose digits roll
//! to a new value, a timer that ticks without a rebuild, a status word that rises into place
//! and a word that glides to a new one (see `docs/ui-library.md`, P6).
//!
//! Each is a builder keyed in `new` that ends in `.build(t: Theme)`, stateless (the value is
//! the app's), named for assistive technology, still under Reduce Motion. RollingNumber is
//! rune-kit's `RollingText` on our tokens; Drum and InlineSwap come from opencode-ui.

pub mod drum;
pub mod inline_swap;
pub mod live_timer;
pub mod rolling_number;

pub use drum::Drum;
pub use inline_swap::InlineSwap;
pub use live_timer::{LiveTimer, clock_text};
pub use rolling_number::RollingNumber;
