//! Elements: the small pieces a view is made of. Buttons, tags and status, keys, avatars and
//! chips, links and dividers.
//!
//! rune-kit's own elements are re-exported here as they are: they already follow the
//! [`Theme`](crate::foundations::Theme)'s kit, so pass `t.k` to their `.build`. The rest are
//! ours, each a builder that ends in `.build(t: Theme) -> El`:
//!
//! ```ignore
//! Tag::new("Beta").tone(Tone::Accent).build(t).key("beta")
//! ```
//!
//! An element draws no state of its own: what it shows (checked, open, live) is passed in, and
//! what it does is a callback over the app's state. Callers key what they build.

pub mod avatar;
pub mod button_group;
pub mod chip;
pub mod disclosure;
pub mod divider;
pub mod icon_tile;
pub mod kbd;
pub mod link;
pub mod split_button;
pub mod status;
pub mod tag;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use avatar::{Avatar, AvatarGroup, AvatarSize};
pub use button_group::{ButtonGroup, GroupItem};
pub use chip::Chip;
pub use disclosure::{DisclosureArrow, DisclosureLink};
pub use divider::{LabelAt, LabeledDivider};
pub use icon_tile::IconTile;
pub use kbd::{Kbd, KeySize, KeyTray, Keycap};
pub use link::Link;
pub use rune_kit::{Badge, BadgeVariant, Button, ButtonVariant, ControlSize, Divider, IconButton, IconButtonVariant, Keybind, KeybindVariant};
pub use split_button::SplitButton;
pub use status::{StatusDot, StatusPill};
pub use tag::Tag;
