//! Data: lists, records and charts. A list's rows under their group headings, a source list
//! whose selection is the focus, a record's facts, stats, a timeline of what happened,
//! rune-kit's tables, trees, sortable lists and line and bar charts on our tokens, bars a day
//! and a year's heatmap.
//!
//! rune-kit's Table, Tree, FileTree and SortableList are re-exported as they are (they follow
//! the [`Theme`](crate::foundations::Theme)'s kit, so pass `t.k` to their `.build`), with
//! presets on our tokens in [`table`](mod@table), [`tree`](mod@tree) and [`sortable`]. The rest are ours, each a
//! builder keyed in `new` that ends in `.build(t: Theme) -> El`.
//!
//! The data, the selection and what is checked belong to the app: the pieces draw them and
//! report a choice through their callbacks. Dates come in as days the app has counted
//! ([`relative_day`]), so nothing here reads a clock. Tests mount pieces with
//! `crate::elements::testing`.

pub mod activity_feed;
pub mod charts;
pub mod daily_bars;
pub mod description_list;
pub mod group_heading;
pub mod heatmap;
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

pub use activity_feed::{ActivityEvent, ActivityFeed};
pub use charts::{bar_chart, line_chart, series_color};
pub use daily_bars::DailyBars;
pub use description_list::DescriptionList;
pub use group_heading::{DayLabel, GroupHeading, relative_day};
pub use heatmap::{Heatmap, HourStrip};
pub use list_item::ListItem;
pub use list_row::ListRow;
pub use selection_bar::SelectionBar;
pub use sortable::{sortable_header, sortable_items, sortable_list, sortable_row};
pub use source_list::{ListEntry, SourceList};
pub use stat_strip::StatStrip;
pub use stat_tiles::{Stat, StatTiles};
pub use table::{table, table_style};
pub use timeline::{Timeline, TimelineEvent};
pub use tree::{file_tree, tree, tree_style};

pub use rune_kit::{
    BarChart, FileTree, LineChart, SortableEffect, SortableEvent, SortableGroup, SortableItem, SortableList, SortableState, Table, TableColumn,
    TableState, TableStyle, Tree, TreeItem, TreeKey, TreeModel, TreeRow,
};
