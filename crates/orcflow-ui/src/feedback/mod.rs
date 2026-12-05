//! Feedback: what a view shows to say how things are going.
//!
//! rune-kit's own indicators are re-exported here as they are: they already follow the
//! [`Theme`](crate::foundations::Theme)'s kit, so pass `t.k` to their `.build`. The rest are
//! ours, each a builder that ends in `.build(t: Theme) -> El`:
//!
//! ```ignore
//! Alert::new("sync-failed", "Couldn't sync").tone(Tone::Danger).detail("Check your connection.").build(t)
//! ```
//!
//! A piece draws no state of its own: what it shows is passed in, and what it does is a callback
//! over the app's state. What loops (a skeleton, a shimmer) loops with `El::looping`, so it
//! rests under Reduce motion. Callers key what they build. Tests mount pieces with
//! `crate::elements::testing`.

pub mod alert;
pub mod copied;
pub mod empty;
pub mod loading;
pub mod meter;
pub mod permission;
pub mod progress;
pub mod tip;
pub mod toast;

pub use alert::{Alert, Banner, Callout};
pub use copied::CopiedTick;
pub use empty::{EmptyState, UnavailableReason, UnavailableState};
pub use loading::{ShimmerText, Skeleton};
pub use meter::{CountdownRing, LevelMeter, LevelSmoother, RingMeter, RingSize};
pub use permission::{Permission, PermissionControl, PermissionLabels};
pub use progress::ProgressLine;
pub use tip::Tip;
pub use toast::{ToastCard, toast_icon};

pub use rune_kit::{Loader, Progress, ProgressCircle, Spinner};
