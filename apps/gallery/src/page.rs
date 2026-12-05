//! A gallery page: a scrolling column on the text rail with a headline, a lead, and sections
//! under labels. (The library's own Page and Section components replace this in P3.)

use orcflow_shell::App;
use orcflow_ui::foundations::{SPACE, TextRole, Theme};
use orcflow_ui::scroller::{Bar, scroller};
use rune::{El, col, row};

/// Page `key`: `title` over `lead`, then `sections`, scrolling when they are taller than the
/// panel.
pub fn page(t: Theme, key: &str, title: &str, lead: &str, sections: Vec<El>) -> El {
    let m = t.metrics();
    let header = col()
        .key("page-header")
        .gap(SPACE.xxs)
        .child(t.typeset(TextRole::Headline, title).key("page-title").role("heading").level(1))
        .child(t.typeset(TextRole::Description, lead).key("page-lead").wrap());
    let content = col().key(key).w_full().px(m.gutter).pt(SPACE.xl).pb(SPACE.xxxl).gap(m.section_gap).child(header).children(sections);
    scroller(format!("{key}-scroll")).bar(Bar::ScrollView).build::<App>(t.p, col().w_full().grow(1.0).min_h(0.0), content)
}

/// Section `key`: `label` over `body`.
pub fn section(t: Theme, key: &str, label: &str, body: El) -> El {
    let m = t.metrics();
    col().key(key).w_full().gap(m.label_gap).child(t.typeset(TextRole::Label, label).key("section-label").role("heading").level(2)).child(body)
}

/// Items laid out left to right, wrapping, `SPACE.lg` apart.
pub fn tiles(key: &str, items: Vec<El>) -> El {
    row().key(key).w_full().flex_wrap().gap(SPACE.lg).children(items)
}
