//! The screen: the page rail on the leading side, the current page scrolling beside it.
//!
//! ```text
//! row "settings"
//!  ├ col "settings-rail"     240 pt: title, one tab per page
//!  └ scroller "settings-scroll"
//!     └ col (max 640 pt, centred)
//!        └ the page: "settings-general" | "settings-appearance" | "settings-shortcuts" |
//!                     "settings-plugins" | "settings-about"
//! ```

use orcflow_i18n::t;
use orcflow_ui::palette::Pal;
use orcflow_ui::scroller::scroller;
use orcflow_ui::style::{HOVER_FADE, UI, UI_MED};
use rune::{Color, Cx, El, Tx, col, row, text};

use super::{Page, pages, show_page, state};
use crate::App;

const RAIL_W: f32 = 240.0;
const CONTENT_MAX: f32 = 640.0;

fn page_label(page: Page) -> String {
    match page {
        Page::General => t!("settings.general"),
        Page::Appearance => t!("settings.appearance"),
        Page::Shortcuts => t!("settings.shortcuts"),
        Page::Plugins => t!("settings.plugins"),
        Page::About => t!("settings.about"),
    }
    .to_owned()
}

/// The settings screen, filling the main panel. Open selects' lists go into `layer`.
pub fn screen(s: &App, p: &Pal, _cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let current = state(s).page;
    let body = match current {
        Page::General => pages::general(s, p, layer),
        Page::Appearance => pages::appearance(s, p, layer),
        Page::Shortcuts => super::shortcuts::view(s, p),
        Page::Plugins => crate::plugins::page::view(s, p),
        Page::About => pages::about(p),
    };
    let content = row().w_full().justify_center().px(32.0).child(col().w_full().max_w(CONTENT_MAX).child(body));
    let scroll = scroller("settings-scroll").build::<App>(p, col().grow(1.0).h_full().min_w(0.0), content);
    row().key("settings").role("region").label(t!("settings.title")).w_full().h_full().child(rail(p, current)).child(scroll)
}

fn rail(p: &Pal, current: Page) -> El {
    let tabs = col().key("settings-tabs").role("tablist").focus_group().gap(2.0).children(Page::ALL.map(|page| nav_item(p, page, page == current)));
    col()
        .key("settings-rail")
        .w(RAIL_W)
        .h_full()
        .px(12.0)
        .pt(48.0)
        .gap(12.0)
        .child(text(t!("settings.title")).font(UI_MED).color(p.muted).px(6.0))
        .child(tabs)
}

fn nav_item(p: &Pal, page: Page, on: bool) -> El {
    row()
        .key(format!("settings-nav-{}", page.id()))
        .role("tab")
        .focusable(true)
        .focus_selected(on)
        .h(28.0)
        .px(8.0)
        .radius(6.0)
        .center_y()
        .fill(if on { p.layer3 } else { Color::TRANSPARENT })
        .hover(if on { p.layer3 } else { p.layer1 })
        .hover_motion(HOVER_FADE, HOVER_FADE)
        .on_press_tx(move |s: &mut App, tx: &mut Tx| {
            tx.instant();
            show_page(s, page);
        })
        .child(text(page_label(page)).font(UI).color(if on { p.text } else { p.muted }).truncate())
}
