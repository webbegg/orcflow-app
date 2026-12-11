//! Navigation: how people move between an app's places. Tabs over panels, a sidebar's rows,
//! the trail of crumbs above a page, a search that jumps, the keys of a shortcut pressed in
//! turn, and steps and pages through a sequence.
//!
//! rune-kit's TabStrip is re-exported as it is (it already follows the
//! [`Theme`](crate::foundations::Theme)'s kit, so pass `t.k` to its `.build`), with a preset on
//! our tokens in [`tab_strip`](mod@tab_strip). The rest are ours, each a builder keyed in `new` that ends in
//! `.build(t: Theme) -> El`.
//!
//! Where people are (the selected tab, the open view, the current page or step) belongs to the
//! app: the pieces draw it and report a choice through their callbacks. Tests mount pieces with
//! `crate::elements::testing`.

pub mod breadcrumb;
pub mod key_hint;
pub mod nav_item;
pub mod pagination;
pub mod search_popover;
pub mod sidebar_nav;
pub mod stepper;
pub mod tab_strip;
pub mod tabs;

pub use breadcrumb::Breadcrumb;
pub use key_hint::KeySequenceHint;
pub use nav_item::NavItem;
pub use pagination::Pagination;
pub use search_popover::{SearchPopover, SearchResult};
pub use sidebar_nav::{NavEntry, NavSection, SidebarNav};
pub use stepper::{StepState, Stepper};
pub use tab_strip::tab_strip;
pub use tabs::{TabSpec, Tabs, TabsLook};

pub use rune_kit::shell::{TabDensity, TabItem, TabItemStatus, TabOrientation, TabOverflow, TabSlot, TabStrip};
