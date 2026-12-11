//! A gallery page: the library's [`Page`] with its header (a headline over a lead) and its
//! sections under labels. Every gallery page builds through these three helpers, so the
//! storybook draws with the pieces it shows.
//!
//! The header's parts are keyed `page-header`, `page-title` and `page-lead`; a section's label
//! is `<key>-label`.

use rune::{El, row};
use sleipnir_shell::App;
use sleipnir_ui::foundations::{SPACE, Theme};
use sleipnir_ui::layout::page::{Page, PageHeader, Section};

/// The key every gallery page's header is built under: `page-header`, `page-title`, `page-lead`.
const HEADER: &str = "page";

/// Page `key`: `title` over `lead`, then `sections`, scrolling when they are taller than the
/// panel.
pub fn page(t: Theme, key: &str, title: &str, lead: &str, sections: Vec<El>) -> El {
    Page::new(key).header(PageHeader::new(HEADER, title).lead(lead)).sections(sections).build::<App>(t)
}

/// Section `key`: `label` over `body`.
pub fn section(t: Theme, key: &str, label: &str, body: El) -> El {
    Section::new(key, label).child(body).build(t)
}

/// Items laid out left to right, wrapping, `SPACE.lg` apart.
pub fn tiles(key: &str, items: Vec<El>) -> El {
    row().key(key).w_full().flex_wrap().gap(SPACE.lg).children(items)
}
