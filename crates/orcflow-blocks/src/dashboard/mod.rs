//! Dashboard: a dashboard app's window ([`DashboardShell`](shell) over the library's AppShell)
//! and its home page ([`DashboardPage`](page): a header, a stats row and panels).

pub mod page;
pub mod shell;

pub use page::{DashboardPage, Panel};
pub use shell::DashboardShell;
