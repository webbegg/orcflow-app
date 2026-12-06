//! Settings: [`SettingsPage`](page), the rail of an app's settings pages beside the current
//! page, with a search that ranks the app's entries ([`rank`](rank)).

pub mod page;
pub mod rank;

pub use page::{PageItem, SettingsPage, step};
pub use rank::{Kind, SettingsEntry, rank};
