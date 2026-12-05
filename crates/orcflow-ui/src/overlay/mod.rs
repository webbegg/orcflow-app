//! Overlay: what a view raises above itself, a dialog, a sheet, a popover, a menu or the
//! command palette.
//!
//! rune-kit's own overlays are re-exported here as they are: they already follow the
//! [`Theme`](crate::foundations::Theme)'s kit, so pass `t.k` to their `.build`. The rest are
//! ours, each a builder that ends in `.build(t: Theme, ..)`; one that floats over the page takes
//! the view's overlay `layer` and pushes onto it:
//!
//! ```ignore
//! ConfirmDialog::new("delete-capture", "Delete this capture?").danger("Delete").on_confirm(..).build(t, layer)
//! ```
//!
//! Whether an overlay is open belongs to the app: it builds the overlay only while it is open,
//! and closes it from the callback. Rune's modal stack (`El::modal`) traps focus, closes on
//! Escape or a press outside, and returns focus to the opener; which overlays are open at once
//! is the kernel's overlay stack. Callers key what they build. Tests mount pieces with
//! `crate::elements::testing`.

pub mod confirm;
pub mod dialog;
pub mod menu;
pub mod modal;
pub mod palette;
pub mod popover;
pub mod sheet;

pub use confirm::{CapsuleConfirm, ConfirmDialog, InlineConfirm};
pub use dialog::DialogPanel;
pub use menu::{menu, more_button};
pub use modal::Modal;
pub use palette::{CommandPalette, PaletteItem, PaletteRow};
pub use popover::{PopoverPanel, hover_card, tooltip_style};
pub use sheet::{Sheet, SheetEdge, SheetSize};

pub use rune_kit::{Dialog, HoverCard, Menu, MenuEntry, MenuItem, Placement, Popover, Tooltip, TooltipStyle, context_menu, scrim};
