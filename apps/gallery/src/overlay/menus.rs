//! Menus & popovers.
//!
//! Each piece shows as an app sees it open, with nothing modal at launch: a menu, a hover card
//! and a tooltip are the kit's own, built open without an `on_close` (so no scrim, no trap) into
//! a stage that leaves them room; a popover's surface and a sheet's panel are drawn in place.
//! Kept to one window's height, so every section shows in the page's golden.

use rune::{Cx, El, Tx, col, el, row};
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant};
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::icons;
use sleipnir_ui::overlay::menu::{menu, more_button};
use sleipnir_ui::overlay::popover::{PopoverPanel, hover_card, tooltip_style};
use sleipnir_ui::overlay::sheet::{Sheet, SheetEdge, SheetSize};
use sleipnir_ui::overlay::{MenuItem, Placement, Tooltip};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section, tiles};

/// A close the gallery ignores: the sheets show how they look, crosses and all.
fn nop(_: &mut App, _: &mut Tx) {}

/// The room a menu opens into: its trigger at the stage's end, a menu's height below.
const MENU_STAGE_W: f32 = 220.0;
const MENU_STAGE_H: f32 = 176.0;
/// The room a hover card opens into, and its width.
const CARD_STAGE_W: f32 = 240.0;
const CARD_STAGE_H: f32 = 120.0;
const CARD_W: f32 = 220.0;
/// The room a tooltip opens into.
const TIP_STAGE_W: f32 = 200.0;
const TIP_STAGE_H: f32 = 64.0;
/// The width of a popover specimen.
const POPOVER_W: f32 = 260.0;
/// A sheet's mock window, and how far its preview sheets reach in (a third of a real one's room).
const WINDOW_W: f32 = 252.0;
const WINDOW_H: f32 = 200.0;
const PREVIEW_SIDE: f32 = 160.0;
const PREVIEW_BOTTOM: f32 = 120.0;

/// `child` under its `caption`, a tile of a row.
fn tile(t: Theme, key: &str, caption: &str, child: El) -> El {
    col().key(key.to_owned()).gap(SPACE.sm).child(t.typeset(TextRole::Description, caption).key(format!("{key}-caption"))).child(child)
}

/// A stage `w` by `h` holding `child` at its start, or its end, with the room an overlay opens into.
fn stage(key: &str, w: f32, h: f32, end: bool, child: El) -> El {
    let stage = row().key(key.to_owned()).w(w).h(h).items_start();
    if end { stage.justify_end().child(child) } else { stage.child(child) }
}

fn dropdown(t: Theme, layer: &mut Vec<El>) -> El {
    let trigger = menu(t, "menu-demo")
        .trigger(more_button(t, "menu-demo-more"))
        .item(MenuItem::new("Rename").icon(&icons::EDIT).shortcut("⌘R"))
        .item(MenuItem::new("Duplicate").icon(&icons::COPY).shortcut("⌘D"))
        .item(MenuItem::new("Pinned").checked(true))
        .separator()
        .item(MenuItem::new("Delete…").icon(&icons::TRASH).danger(true))
        .open(true)
        .build(t.k, layer);
    stage("menu-stage", MENU_STAGE_W, MENU_STAGE_H, true, trigger)
}

fn popover_surface(t: Theme) -> El {
    PopoverPanel::new("popover-demo", "popover-anchor")
        .label("Share capture")
        .width(POPOVER_W)
        .child(
            col()
                .key("popover-copy")
                .gap(SPACE.xxs)
                .child(t.typeset(TextRole::Strong, "Share capture").key("popover-title"))
                .child(t.typeset(TextRole::Description, "Anyone with the link can watch it.").key("popover-detail").wrap()),
        )
        .child(
            row()
                .key("popover-actions")
                .mt(SPACE.md)
                .gap(SPACE.sm)
                .justify_end()
                .child(Button::new("Not now").variant(ButtonVariant::Neutral).control_size(ControlSize::Small).build(t.k).key("popover-cancel"))
                .child(Button::new("Copy link").variant(ButtonVariant::Submit).control_size(ControlSize::Small).build(t.k).key("popover-copy-link")),
        )
        .draw(t)
}

fn hover(t: Theme, layer: &mut Vec<El>) -> El {
    let trigger = hover_card(t, "hover-demo")
        .trigger(Button::new("Ada Lovelace").variant(ButtonVariant::Ghost).build(t.k).key("hover-demo-button"))
        .placement(Placement::BottomStart)
        .width(CARD_W)
        .role("group")
        .label("Ada Lovelace")
        .child(
            col()
                .key("hover-demo-copy")
                .gap(SPACE.xxs)
                .child(t.typeset(TextRole::Strong, "Ada Lovelace").key("hover-demo-name"))
                .child(t.typeset(TextRole::Description, "Wrote the first program. 12 captures shared.").key("hover-demo-about").wrap()),
        )
        .open(true)
        .build(t.k, layer);
    stage("hover-stage", CARD_STAGE_W, CARD_STAGE_H, false, trigger)
}

fn tooltip(t: Theme, layer: &mut Vec<El>) -> El {
    let trigger = Tooltip::new("tip-demo")
        .trigger(Button::new("Export").variant(ButtonVariant::Neutral).build(t.k).key("tip-demo-button"))
        .label("Export 12 captures")
        .placement(Placement::BottomStart)
        .open(true)
        .render(&tooltip_style(t), layer);
    stage("tip-stage", TIP_STAGE_W, TIP_STAGE_H, false, trigger)
}

/// Controls that explain themselves on hover, through `El::help` (nothing to open or close).
fn helps(t: Theme) -> El {
    row()
        .key("help-controls")
        .gap(SPACE.sm)
        .items_start()
        .h(TIP_STAGE_H)
        .child(
            IconButton::new(&icons::COPY).variant(IconButtonVariant::Ghost).label("Copy").help("Copy to the clipboard").build(t.k).key("help-copy"),
        )
        .child(Button::new("Export").variant(ButtonVariant::Neutral).help("Export every capture").build(t.k).key("help-export"))
}

/// A sheet over a mock window: the scrim, then the panel on its edge.
fn window(t: Theme, edge: SheetEdge) -> El {
    let name = edge.name().to_lowercase();
    let key = format!("sheet-{name}");
    let reach = if edge == SheetEdge::Bottom { PREVIEW_BOTTOM } else { PREVIEW_SIDE };
    let sheet = Sheet::new(key.clone(), "Inspector")
        .edge(edge)
        .size(SheetSize::Custom(reach))
        .on_close(nop)
        .child(t.typeset(TextRole::Description, "Details of the selected capture.").key(format!("{key}-copy")).wrap().w_full())
        .footer(Button::new("Done").variant(ButtonVariant::Submit).control_size(ControlSize::Small).build(t.k).key(format!("{key}-done")));
    let frame = el()
        .key(format!("{key}-window"))
        .w(WINDOW_W)
        .h(WINDOW_H)
        .radius(RADIUS.lg)
        .fill(t.k.c.layer_02)
        .border(t.hair, t.border_muted())
        .clip_rounded(RADIUS.lg)
        .children(sheet.draw(t));
    tile(t, &format!("{key}-tile"), edge.name(), frame)
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let floating = tiles(
        "floating-tiles",
        vec![
            tile(t, "menu-tile", "Menu", dropdown(t, layer)),
            tile(t, "popover-tile", "PopoverPanel", popover_surface(t)),
            tile(t, "hover-tile", "HoverCard", hover(t, layer)),
        ],
    );
    let tips =
        tiles("tip-tiles", vec![tile(t, "tip-tile", "Open, styled", tooltip(t, layer)), tile(t, "help-tile", "On hover, with El::help", helps(t))]);
    let sheets = tiles("sheet-tiles", SheetEdge::ALL.iter().map(|&e| window(t, e)).collect());
    page(
        t,
        "menus",
        "Menus & popovers",
        "Menus, popovers, hover cards, tooltips, and sheets from an edge.",
        vec![
            section(t, "floating-section", "Menu, PopoverPanel and HoverCard", floating),
            section(t, "tooltip-section", "Tooltip", tips),
            section(t, "sheet-section", "Sheet", sheets),
        ],
    )
}
