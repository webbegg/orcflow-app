//! List & detail: [`ListDetailPage`](page), a searchable list grouped by day beside the detail
//! of what it selects, headed by a [`DetailHeader`](header).

pub mod header;
pub mod page;

pub use header::DetailHeader;
pub use page::{Detail, Item, ListDetailPage, matches};
