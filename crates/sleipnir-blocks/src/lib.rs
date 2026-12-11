//! Sleipnir's blocks: whole sections of a window, composed from `sleipnir-ui`'s components
//! (see `docs/ui-library.md`, layer L3). [`onboarding`] holds a first-run flow's frame, step
//! heading, actions, permission step and finale; [`features`] a feature store's filter bar, cards
//! and groups and the opt-in screen of a feature that is off; [`feed`] a what's-new feed and the
//! page that says a place is empty, unavailable or failed. The app screens: [`dashboard`] a
//! dashboard app's window and home page; [`settings`] a settings page with its search;
//! [`list_detail`] a searchable list beside the detail of what it selects; [`palette`] a picker
//! that previews its lit row.
//!
//! A block is a builder keyed in `new` that ends in `.build(t: Theme) -> El`, like every
//! component: stateless (what is open, chosen or on belongs to the app), named for assistive
//! technology, its parts keyed `<key>-<part>`. Tests mount blocks with
//! `sleipnir_ui::elements::testing` (its `testing` feature).

#![forbid(unsafe_code)]

pub mod dashboard;
pub mod features;
pub mod feed;
pub mod list_detail;
pub mod onboarding;
pub mod palette;
pub mod settings;

use sleipnir_ui::foundations::SPACE;

/// The widest a block's centred copy runs: a step's lead, a setup screen's column.
pub const MEASURE: f32 = 440.0;
/// The room a centred block leaves clear at its foot, so it sits a little above the middle
/// (hex's 40 pt bottom pad on our scale: the 32 pt the library's `EmptyState` keeps for itself).
pub const LIFT: f32 = SPACE.xxl;

/// Whether the current locale's text runs right to left: the window's direction, which blocks
/// mirror their arrows and arrow keys by.
fn rtl() -> bool {
    sleipnir_i18n::direction() == sleipnir_i18n::Direction::Rtl
}
