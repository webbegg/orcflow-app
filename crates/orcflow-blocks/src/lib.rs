//! Orcflow's blocks: whole sections of a window, composed from `orcflow-ui`'s components
//! (see `docs/ui-library.md`, layer L3). [`onboarding`] holds a first-run flow's frame, step
//! heading, actions, permission step and finale; [`features`] a feature store's filter bar, cards
//! and groups and the opt-in screen of a feature that is off; [`feed`] a what's-new feed and the
//! page that says a place is empty, unavailable or failed.
//!
//! A block is a builder keyed in `new` that ends in `.build(t: Theme) -> El`, like every
//! component: stateless (what is open, chosen or on belongs to the app), named for assistive
//! technology, its parts keyed `<key>-<part>`. Tests mount blocks with
//! `orcflow_ui::elements::testing` (its `testing` feature).

#![forbid(unsafe_code)]

pub mod features;
pub mod feed;
pub mod onboarding;
