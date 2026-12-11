//! The screen: the page rail on the leading side, the current page scrolling beside it.
//!
//! ```text
//! MasterDetail "settings" (sleipnir_ui::layout), without its rule
//!  ├ col "settings-rail"     240 pt (its list): title, search field, then a SidebarNav
//!  │                         "settings-nav" (sleipnir_ui::navigation) with one tab per page and
//!  │                         the plugins' pages under their heading, or the search's results
//!  │                         while it holds a query; on Linux, an app with a
//!  │                         tray ends it with "settings-quit" ([`crate::quit::rail_row`])
//!  └ scroller "settings-scroll" (its detail, a region named by the page)
//!     └ col (max 640 pt, centred)
//!        └ the page: "settings-general" | "settings-appearance" | "settings-notifications" |
//!                     "settings-shortcuts" | "settings-plugins" | "settings-about"
//! ```

use rune::{Cx, El, Tx, col, row, text};
use sleipnir_i18n::t;
use sleipnir_ui::foundations::Theme;
use sleipnir_ui::layout::master_detail::MasterDetail;
use sleipnir_ui::navigation::nav_item::NavItem;
use sleipnir_ui::navigation::sidebar_nav::{NavSection, SidebarNav};
use sleipnir_ui::palette::Pal;
use sleipnir_ui::scroller::scroller;
use sleipnir_ui::style::{HOVER_FADE, UI, UI_MED, UI_SMALL};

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
    let tab = |page: Page| nav_item(page, page_label(s, page), page == current);
    let mut nav = SidebarNav::new("settings-nav").section(NavSection::new("settings-tabs").items(super::pages(s).into_iter().map(tab)));
    let added = s.plugins.pages();
    if !added.is_empty() {
        let plugins = added.into_iter().map(|(id, _)| tab(Page::Plugin(id)));
        nav = nav.section(NavSection::new("settings-plugin-tabs").heading(t!("settings.from_plugins")).items(plugins));
    }
    let quit = crate::quit::rail_row(s.def, cfg!(target_os = "linux")).then(|| quit_row(s, p));
    rail.child(nav.build(Theme::new(p, 1.0))).child(col().grow(1.0)).children(quit).child(version_row(s, p)).pb(12.0)
}

/// "{name} {version}", the rail's last row: it opens About.
fn version_row(s: &App, p: &Pal) -> El {
    row()
        .key("settings-version")
        .role("button")
        // Named for what it opens; its words alone (name and version) don't say.
        .label(t!("settings.version.label", name = s.def.name(), version = s.def.version))
        .focusable(true)
        .h(24.0)
        .px(8.0)
        .radius(6.0)
        .center_y()
        .hover(p.layer1)
        .hover_motion(HOVER_FADE, HOVER_FADE)
        .on_press(|s: &mut App, tx: &mut Tx| {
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
        .on_press(|s: &mut App, tx: &mut Tx| {
            crate::commands::run(s, crate::quit::ID, tx);
        })
        .child(text(crate::quit::text(s)).font(UI).color(p.muted).truncate())
}

fn nav_item(page: Page, label: String, on: bool) -> NavItem {
    NavItem::new(format!("settings-nav-{}", page.id()), label).selected(on).on_select(move |s: &mut App, _: &mut Tx| show_page(s, page))
}
