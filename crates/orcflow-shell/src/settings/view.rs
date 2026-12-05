//! The screen: the page rail on the leading side, the current page scrolling beside it.
//!
//! ```text
//! MasterDetail "settings" (orcflow_ui::layout), without its rule
//!  ├ col "settings-rail"     240 pt (its list): title, search field, then one tab per page, or the
//!  │                         search's results while it holds a query; on Linux, an app with a
//!  │                         tray ends it with "settings-quit" ([`crate::quit::rail_row`])
//!  └ scroller "settings-scroll" (its detail, a region named by the page)
//!     └ col (max 640 pt, centred)
//!        └ the page: "settings-general" | "settings-appearance" | "settings-notifications" |
//!                     "settings-shortcuts" | "settings-plugins" | "settings-about"
//! ```

use orcflow_i18n::t;
use orcflow_ui::foundations::Theme;
use orcflow_ui::layout::master_detail::MasterDetail;
use orcflow_ui::palette::Pal;
use orcflow_ui::scroller::scroller;
use orcflow_ui::style::{HOVER_FADE, UI, UI_MED, UI_SMALL};
use rune::{Color, Cx, El, Tx, col, row, text};

use super::{Page, pages, show_page, state};
use crate::App;

const RAIL_W: f32 = 240.0;
const CONTENT_MAX: f32 = 640.0;

pub(super) fn page_label(s: &App, page: Page) -> String {
    match page {
        Page::General => t!("settings.general"),
        Page::Appearance => t!("settings.appearance"),
        Page::Notifications => t!("settings.notifications"),
        Page::Shortcuts => t!("settings.shortcuts"),
        Page::Plugins => t!("settings.plugins"),
        Page::About => t!("settings.about"),
        Page::Plugin(id) => {
            return s.plugins.pages().into_iter().find(|(p, _)| *p == id).map_or_else(|| id.to_owned(), |(_, title)| title);
        }
        Page::App(id) => app_page(s, id).map_or(id, |p| (p.title)()),
    }
    .to_owned()
}

/// The app's settings page `id`.
fn app_page(s: &App, id: &str) -> Option<&'static crate::SettingsPage> {
    s.def.settings_pages.iter().find(|p| p.id == id)
}

/// The settings screen, filling the main panel. Open selects' lists go into `layer`.
pub fn screen(s: &App, p: &Pal, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let current = state(s).page;
    super::search::drawing(s);
    let body = match current {
        Page::General => pages::general(s, p, layer),
        Page::Appearance => pages::appearance(s, p, layer),
        Page::Notifications => super::notifications::view(s, p, layer),
        Page::Shortcuts => super::shortcuts::view(s, p, layer),
        Page::Plugins => crate::plugins::page::view(s, p),
        // A page whose plugin just stopped shows Plugins until the next poll moves there.
        Page::Plugin(id) => crate::plugins::surface::view(s, p, id, layer).unwrap_or_else(|| crate::plugins::page::view(s, p)),
        Page::About => pages::about(s, p),
        Page::App(id) => match app_page(s, id) {
            Some(page) => (page.render)(s, p, layer),
            None => pages::general(s, p, layer),
        },
    };
    // The sections plugins add to the page, at its end (`AddSettingsPage({ page })`).
    let body = match current {
        Page::General | Page::Appearance | Page::Notifications => body.children(crate::plugins::surface::sections(s, p, current.id(), layer)),
        _ => body,
    };
    let content = row().w_full().justify_center().px(32.0).child(col().w_full().max_w(CONTENT_MAX).child(body));
    let scroll = scroller("settings-scroll").build::<App>(p, col().w_full().grow(1.0).min_h(0.0), content);
    // The rail and the page share one surface, so no rule divides them.
    MasterDetail::new("settings")
        .list(rail(s, p, current))
        .list_width(RAIL_W)
        .list_scrolls(false)
        .rule(false)
        .detail(scroll)
        .detail_label(page_label(s, current))
        .build::<App>(Theme::of(p, cx))
        .role("region")
        .label(t!("settings.title"))
}

/// The shell's pages with the app's own before About, then the ones plugins added under their
/// own heading.
fn rail(s: &App, p: &Pal, current: Page) -> El {
    let rail = col()
        .key("settings-rail")
        .w(RAIL_W)
        .h_full()
        .px(12.0)
        .pt(48.0)
        .gap(12.0)
        .child(text(t!("settings.title")).font(UI_MED).color(p.muted).px(6.0))
        .child(super::search::field(s, p));
    if super::search::active(s) {
        return rail.child(super::search::results(s, p));
    }
    let tab = |page: Page| nav_item(p, page, page_label(s, page), page == current);
    let tabs = col().key("settings-tabs").role("tablist").focus_group().gap(2.0).children(super::pages(s).into_iter().map(tab));
    let added = s.plugins.pages();
    let from_plugins = (!added.is_empty()).then(|| {
        col()
            .key("settings-plugin-tabs")
            .role("tablist")
            .focus_group()
            .gap(2.0)
            .child(text(t!("settings.from_plugins")).font(UI_MED).color(p.muted).px(6.0).pb(4.0))
            .children(added.into_iter().map(|(id, _)| tab(Page::Plugin(id))))
    });
    let quit = crate::quit::rail_row(s.def, cfg!(target_os = "linux")).then(|| quit_row(s, p));
    rail.child(tabs).children(from_plugins).child(col().grow(1.0)).children(quit).child(version_row(s, p)).pb(12.0)
}

/// "{name} {version}", the rail's last row: it opens About.
fn version_row(s: &App, p: &Pal) -> El {
    row()
        .key("settings-version")
        .role("button")
        .focusable(true)
        .h(24.0)
        .px(8.0)
        .radius(6.0)
        .center_y()
        .hover(p.layer1)
        .hover_motion(HOVER_FADE, HOVER_FADE)
        .on_press_tx(|s: &mut App, tx: &mut Tx| {
            tx.instant();
            show_page(s, Page::About);
        })
        .child(text(t!("settings.version", name = s.def.name(), version = s.def.version)).font(UI_SMALL).color(p.muted).truncate())
}

/// "Quit {name}", at the rail's foot.
fn quit_row(s: &App, p: &Pal) -> El {
    row()
        .key("settings-quit")
        .role("button")
        .focusable(true)
        .h(28.0)
        .px(8.0)
        .radius(6.0)
        .center_y()
        .hover(p.layer1)
        .hover_motion(HOVER_FADE, HOVER_FADE)
        .on_press_tx(|s: &mut App, tx: &mut Tx| {
            crate::commands::run(s, crate::quit::ID, tx);
        })
        .child(text(crate::quit::text(s)).font(UI).color(p.muted).truncate())
}

fn nav_item(p: &Pal, page: Page, label: String, on: bool) -> El {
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
        .child(text(label).font(UI).color(if on { p.text } else { p.muted }).truncate())
}
