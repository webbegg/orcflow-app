//! Sidebar nav.
//!
//! SidebarNav shows in a miniature sidebar (the deep ground, a fixed width): sections under
//! headings with icons, counts and one selected row, and plain rows as the shell's sidebar and
//! settings rail draw them. NavItem shows one row in each of its looks. Handlers do nothing:
//! the specimens show how a piece looks, and its presses, arrows and reveal are pinned by the
//! library's tests. Kept to one window's height, so every section shows in the page's golden.

use rune::{Cx, El, Tx, col};
use sleipnir_shell::App;
use sleipnir_ui::elements::StatusDot;
use sleipnir_ui::foundations::{RADIUS, SPACE, Theme, Tone};
use sleipnir_ui::icons;
use sleipnir_ui::navigation::nav_item::NavItem;
use sleipnir_ui::navigation::sidebar_nav::{NavSection, SidebarNav};
use sleipnir_ui::palette::Pal;

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// A miniature sidebar's width: the shell's default is 240.
const FRAME_W: f32 = 232.0;
/// The two sidebars side by side stand as tall as the taller one, so they hang from one edge.
const FRAME_H: f32 = 224.0;

/// A press the gallery ignores.
fn nop(_: &mut App, _: &mut Tx) {}

/// A mock sidebar: the deep ground the shell's sidebar sits on, its rows inset as in the
/// shell.
fn frame(t: Theme, key: &str, content: El) -> El {
    col().key(key.to_owned()).w(FRAME_W).padding(SPACE.sm).radius(RADIUS.lg).fill(t.k.c.bg_deep).border(t.hair, t.border_muted()).child(content)
}

/// Sections under headings, with icons, counts and an accessory.
fn sections(t: Theme) -> El {
    let library = NavSection::new("snav-library").label("Library").items([
        NavItem::new("snav-inbox", "Inbox").icon(&icons::BULLET_LIST).count(12).selected(true).on_select(nop),
        NavItem::new("snav-drafts", "Drafts").icon(&icons::EDIT).count(3).on_select(nop),
        NavItem::new("snav-search", "Search").icon(&icons::MAGNIFYING_GLASS).on_select(nop),
    ]);
    let projects = NavSection::new("snav-projects").heading("Projects").items([
        NavItem::new("snav-sleipnir", "Sleipnir").icon(&icons::FOLDER).on_select(nop),
        NavItem::new("snav-gallery", "Gallery").icon(&icons::CUBE).accessory(StatusDot::new(Tone::Success).build(t)).on_select(nop),
        NavItem::new("snav-trash", "Trash").icon(&icons::TRASH).on_select(nop),
    ]);
    frame(t, "snav-sections-frame", SidebarNav::new("snav-sections").section(library).section(projects).build(t)).h(FRAME_H)
}

/// Plain rows, as the shell's sidebar lists its views and the settings rail its pages.
fn plain(t: Theme) -> El {
    let views = NavSection::new("snav-views").label("Views").items([
        NavItem::new("snav-overview", "Overview").on_select(nop),
        NavItem::new("snav-activity", "Activity").selected(true).on_select(nop),
        NavItem::new("snav-plugins", "Plugins").on_select(nop),
        NavItem::new("snav-about", "About").on_select(nop),
    ]);
    let added = NavSection::new("snav-added").heading("From plugins").item(NavItem::new("snav-notes", "Notes").on_select(nop));
    frame(t, "snav-plain-frame", SidebarNav::new("snav-plain").section(views).section(added).build(t)).h(FRAME_H)
}

/// One row in each of its looks: at rest, selected, with an icon, a count, an accessory, and
/// a label too long for it.
fn rows(t: Theme) -> El {
    let nav = SidebarNav::new("snav-rows").items([
        NavItem::new("snav-rest", "At rest").on_select(nop),
        NavItem::new("snav-chosen", "Selected").selected(true).on_select(nop),
        NavItem::new("snav-icon", "With an icon").icon(&icons::FOLDER).on_select(nop),
        NavItem::new("snav-count", "With a count").count(128).on_select(nop),
        NavItem::new("snav-dot", "With an accessory").accessory(StatusDot::new(Tone::Accent).build(t)).on_select(nop),
        NavItem::new("snav-long", "A label far too long to fit the row").icon(&icons::FOLDER).count(7).on_select(nop),
    ]);
    frame(t, "snav-rows-frame", nav.build(t))
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let navs = specimens("snav-navs", vec![specimen(t, "snav-both", "Sections · Plain", vec![sections(t), plain(t)])]);
    let items = specimens("snav-items", vec![specimen(t, "snav-looks", "Looks", vec![rows(t)])]);
    page(
        t,
        "sidebar-nav",
        "Sidebar nav",
        "A sidebar's rows in sections: icons, counts, the selected row and the hovered one.",
        vec![section(t, "snav-nav-section", "SidebarNav", navs), section(t, "snav-item-section", "NavItem", items)],
    )
}
