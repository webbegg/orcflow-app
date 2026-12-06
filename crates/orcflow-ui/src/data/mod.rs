//! Data: lists and records. A list's rows under their group headings, a source list whose
//! selection is the focus, a record's facts, stats, a timeline of what happened, and rune-kit's
//! tables, trees and sortable lists on our tokens.
//!
//! rune-kit's Table, Tree, FileTree and SortableList are re-exported as they are (they follow
//! the [`Theme`](crate::foundations::Theme)'s kit, so pass `t.k` to their `.build`), with
//! presets on our tokens in [`table`], [`tree`] and [`sortable`]. The rest are ours, each a
//! builder keyed in `new` that ends in `.build(t: Theme) -> El`.
//!
//! The data, the selection and what is checked belong to the app: the pieces draw them and
//! report a choice through their callbacks. Dates come in as days the app has counted
//! ([`relative_day`]), so nothing here reads a clock. Tests mount pieces with
//! `crate::elements::testing`.

pub mod activity_feed;
pub mod description_list;
pub mod group_heading;
pub mod list_item;
pub mod list_row;
pub mod selection_bar;
pub mod sortable;
pub mod source_list;
pub mod stat_strip;
pub mod stat_tiles;
pub mod table;
pub mod timeline;
pub mod tree;

pub use group_heading::{DayLabel, GroupHeading, relative_day};

pub use rune_kit::{
    FileTree, SortableEffect, SortableEvent, SortableGroup, SortableItem, SortableList, SortableState, Table, TableColumn, TableState, TableStyle,
    Tree, TreeItem, TreeKey, TreeModel, TreeRow,
};
