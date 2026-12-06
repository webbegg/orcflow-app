//! Features: a feature store's pieces. [`FilterBar`](filter_bar) narrows it,
//! [`FeatureCard`](feature_card) shows one feature with its switch, [`FeatureGroup`](feature_group)
//! folds a set of cards under a header, and [`FeatureSetup`](feature_setup) is the opt-in screen
//! of a feature that is off.

pub mod feature_card;
pub mod feature_group;
pub mod feature_setup;
pub mod filter_bar;
