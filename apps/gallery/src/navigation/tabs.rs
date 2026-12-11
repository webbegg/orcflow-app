//! Tabs & crumbs.
//!
//! Tabs show in both looks over a short panel each (the selected tab's), a TabStrip with an
//! open tab, an unread one and a busy one, and Breadcrumbs short and folded. Handlers do
//! nothing: the specimens show how a piece looks, and the keys and presses are pinned by the
//! library's tests. Kept to one window's height, so every section shows in the page's golden.

use rune::{Cx, El, Tx, col, row};
use sleipnir_shell::App;
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::icons;
use sleipnir_ui::navigation::breadcrumb::Breadcrumb;
use sleipnir_ui::navigation::tab_strip::{EDGE_INSET, tab_strip};
use sleipnir_ui::navigation::tabs::{TabSpec, Tabs, TabsLook};
use sleipnir_ui::navigation::{TabItem, TabItemStatus};
use sleipnir_ui::palette::Pal;

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// A Tabs specimen's width: its tabs over a panel of this width.
const TABS_W: f32 = 300.0;
/// The mock pane the strip sits in.
const FRAME_W: f32 = 480.0;
/// The room above and below the strip in its pane.
const FRAME_PAD: f32 = SPACE.sm;

/// A press the gallery ignores.
fn nop(_: &mut App, _: &mut Tx) {}

/// A choice the gallery ignores.
fn nop_pick(_: &mut App, _: &str, _: &mut Tx) {}

/// Tabs in `look` with `selected` chosen, over the words of its panel.
fn tabs(t: Theme, key: &str, look: TabsLook, selected: &str, words: &str) -> El {
    Tabs::new(key)
        .item(TabSpec::new("overview", "Overview"))
        .item(TabSpec::new("activity", "Activity").count(3))
        .item(TabSpec::new("settings", "Settings"))
        .selected(selected)
        .look(look)
        .panel(t.typeset(TextRole::Description, words).key(format!("{key}-words")).wrap())
        .on_select(nop_pick)
        .build(t)
        .w(TABS_W)
}

/// A pane's strip: the open tab, one with something new, one at work, and a plain one.
fn strip(t: Theme) -> El {
    let tabs = [
        TabItem::new("main", "main.rs").icon(&icons::CODE),
        TabItem::new("lib", "lib.rs").icon(&icons::CODE).status(Some(TabItemStatus::Unread)),
        TabItem::new("build", "build").icon(&icons::TERMINAL).status(Some(TabItemStatus::Busy)),
        TabItem::new("notes", "notes.md").icon(&icons::FILE_DOCUMENT),
    ];
    let width = FRAME_W - 2.0 * EDGE_INSET;
    let strip = tab_strip(t, "tabstrip", tabs).active(Some("main")).viewport_width(Some(width)).on_select(nop_pick).on_close(nop_pick).build(t.k);
    col()
        .key("tabstrip-frame")
        .w(FRAME_W)
        .radius(RADIUS.lg)
        .fill(t.k.c.bg_base)
        .border(t.hair, t.border_muted())
        .px(EDGE_INSET)
        .py(FRAME_PAD)
        .child(row().key("tabstrip-row").w_full().child(strip))
}

fn short(t: Theme) -> El {
    Breadcrumb::new("crumbs-short").crumb("Home", nop).crumb("Projects", nop).current("Sleipnir").build(t)
}

fn folded(t: Theme) -> El {
    Breadcrumb::new("crumbs-folded")
        .crumb("Home", nop)
        .crumb("Projects", nop)
        .crumb("Apps", nop)
        .crumb("Desktop", nop)
        .crumb("Settings", nop)
        .current("Plugins")
        .max(3)
        .on_more(nop)
        .build(t)
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let looks = specimens(
        "tabs-rows",
        vec![specimen(
            t,
            "tabs-looks",
            "Both looks",
            vec![
                tabs(t, "tabs-underline", TabsLook::Underline, "overview", "Everything the lab has captured, newest first."),
                tabs(t, "tabs-segmented", TabsLook::Segmented, "activity", "Three captures since you last looked."),
            ],
        )],
    );
    let strips = specimens("strip-rows", vec![specimen(t, "strip-pane", "Open · Unread · Busy", vec![strip(t)])]);
    let crumbs =
        specimens("crumb-rows", vec![specimen(t, "crumb-short", "Short", vec![short(t)]), specimen(t, "crumb-folded", "Folded", vec![folded(t)])]);
    page(
        t,
        "tabs",
        "Tabs & crumbs",
        "Tabs over their panels, a strip of open tabs, and the trail of crumbs above a page.",
        vec![
            section(t, "tabs-section", "Tabs", looks),
            section(t, "strip-section", "TabStrip", strips),
            section(t, "crumb-section", "Breadcrumb", crumbs),
        ],
    )
}
