//! Layout: how a window is laid out, a page and its sections, panes beside and under each
//! other, a list beside its detail.
//!
//! rune-kit's own layout pieces are re-exported here as they are: they already follow the
//! [`Theme`](crate::foundations::Theme)'s kit, so pass `t.k` to their `.build`. The rest are
//! ours, each a builder keyed in `new` that ends in `.build(t: Theme) -> El`:
//!
//! ```ignore
//! Page::new("library").header(PageHeader::new("library", "Library").lead("Every capture")).section(..).build::<App>(t)
//! ```
//!
//! What a pane's width is and whether it shows belongs to the app (a `PaneState`, or its own
//! fields): the pieces draw it and report changes through their callbacks. Tests mount pieces
//! with `crate::elements::testing`.

pub mod app_shell;
pub mod dock;
pub mod fold_card;
pub mod master_detail;
pub mod page;
pub mod resize;
pub mod scroll_area;
pub mod split;

pub use app_shell::AppShell;
pub use dock::BottomDock;
pub use fold_card::FoldCard;
pub use master_detail::MasterDetail;
pub use page::{Page, PageHeader, Section};
pub use resize::{HandleAxis, Resize, ResizeEvent, ResizeHandle, Side};
pub use scroll_area::ScrollArea;
pub use split::split_pane;

pub use rune_kit::shell::{PaneMotion, PaneState, SidebarPeek, SidebarToggle, SplitAxis, SplitPane, SplitView, Toolbar, WindowTitlebar};
pub use rune_kit::{Accordion, AccordionItem, Card, Collapsible};
