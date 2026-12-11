//! Menus: the kit's dropdown and context menus, with the library's defaults.
//!
//! rune-kit's [`Menu`] already is what opencode draws (28 pt rows with 4 pt corners in a 2 pt
//! inset, a hairline-ringed floating surface, checks, submenus, typeahead, keyboard, Rune's modal
//! for Escape and outside presses and for returning focus), so nothing here rebuilds it:
//!
//! - [`menu`]: a `Menu` preset. It opens `BottomEnd` ([`PLACEMENT`]), [`GUTTER`] from its
//!   trigger, at least [`MIN_W`] wide, with the kit's inset made explicit ([`INSET`]: the rows'
//!   corners are the menu's minus the inset, checked below) and named "Menu" for assistive
//!   technology. Everything else is the kit's: `.item`, `.separator`, `.group_label`, `.open`,
//!   `.on_close`, `.padding`, `.placement`…, and the item's `.icon`, `.shortcut`, `.checked`,
//!   `.danger`, `.description`, `.badge`, `.submenu`.
//! - [`more_button`]: the ghost "⋯" trigger named "More actions", for a row's or a header's
//!   overflow menu.
//!
//! Destructive items go last, after a separator, and say "…" when they ask again (`danger(true)`).
//! A context menu is the kit's [`context_menu`](super::context_menu).
//!
//! ```ignore
//! menu(t, "capture-menu")
//!     .trigger(more_button(t, "capture-more"))
//!     .item(MenuItem::new("Rename").shortcut("⌘R").on_select(|s: &mut App| s.rename = true))
//!     .separator()
//!     .item(MenuItem::new("Delete…").danger(true).on_select(|s: &mut App| s.confirm = true))
//!     .open(s.menu_open)
//!     .on_close(|s: &mut App| s.menu_open = false)
//!     .build(t.k, layer)
//! ```
//!
//! The menu is keyed `{key}` for the kit's parts (`{key}-trigger`, `{key}-menu`, `{key}-item{i}`).

use rune::El;
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Menu, Placement};

use crate::focus::FocusExt;
use crate::foundations::radius;
use crate::foundations::{RADIUS, SPACE, Theme};
use crate::icons;

/// Where a menu opens against its trigger: aligned to the trigger's end, below it.
pub const PLACEMENT: Placement = Placement::BottomEnd;
/// The gap between a menu and its trigger.
pub const GUTTER: f32 = SPACE.xs;
/// The narrowest a menu goes.
pub const MIN_W: f32 = 180.0;
/// The inset of a menu's rows from its edge (opencode's `menu-v2`).
pub const INSET: f32 = SPACE.xxs;

// A row inside the menu's 6 pt corners and 2 pt inset rounds by what is left: a sidebar item's 4.
const _: () = assert!(radius::inner(RADIUS.md, INSET) == RADIUS.sm);

/// The library's menu keyed `key`: add a trigger, items, `.open(..)` and `.on_close(..)`, then
/// `.build(t.k, layer)`.
pub fn menu(_t: Theme, key: impl Into<String>) -> Menu {
    Menu::new(key).label(sleipnir_i18n::t!("overlay.menu")).placement(PLACEMENT).gutter(GUTTER).min_width(MIN_W).padding(INSET)
}

/// The ghost icon button that opens an overflow menu, keyed `key` and named "More actions".
/// Give it its press handler (`.on_press(..)`) and hand it to [`Menu::trigger`].
pub fn more_button(t: Theme, key: impl Into<String>) -> El {
    IconButton::new(&icons::OUTLINE_DOTS)
        .variant(IconButtonVariant::Ghost)
        .control_size(ControlSize::Regular)
        .label(sleipnir_i18n::t!("overlay.more"))
        .build(t.k)
        .key(key.into())
        .focus_default(t.p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Layered, a11y, both, info, inside, mount_layered};
    use rune::{Key, KeyEvent, Mods, Runtime, Tx};
    use rune_kit::MenuItem;

    fn view(s: &Layered, layer: &mut Vec<El>) -> El {
        menu(s.t, "m")
            .trigger(more_button(s.t, "m-more").on_press(|s: &mut Layered| s.log.push("trigger")))
            .item(MenuItem::new("Rename").shortcut("⌘R").on_select(|s: &mut Layered| s.log.push("rename")))
            .item(MenuItem::new("Share").icon(&icons::OUTLINE_DOTS))
            .separator()
            .item(MenuItem::new("Delete…").danger(true).on_select(|s: &mut Layered| s.log.push("delete")))
            .open(s.open)
            .on_close_tx(|s: &mut Layered, _: &mut Tx| s.log.push("close"))
            .build(s.t.k, layer)
            .ml(300.0)
            .mt(SPACE.xl)
    }

    fn open_menu(t: Theme<'static>) -> Runtime<Layered> {
        mount_layered(t, view)
    }

    #[test]
    fn overlay_menu_preset_opens_below_its_trigger_aligned_to_its_end() {
        for t in both() {
            let rt = open_menu(t);
            let (trigger, surface) = (info(&rt, "m-more"), info(&rt, "m-menu"));
            let right = |r: [f32; 4]| r[0] + r[2];
            assert!((right(surface.rect) - right(trigger.rect)).abs() < 0.5, "end-aligned: {:?} {:?}", surface.rect, trigger.rect);
            assert!((surface.rect[1] - (trigger.rect[1] + trigger.rect[3] + GUTTER)).abs() < 0.5, "{GUTTER} below it");
            assert!(surface.rect[2] >= MIN_W, "{}", surface.rect[2]);
        }
    }

    #[test]
    fn overlay_menu_preset_is_a_named_menu_with_rows_inset_and_concentric() {
        for t in both() {
            let rt = open_menu(t);
            let surface = info(&rt, "m-menu");
            assert_eq!((surface.role, surface.label.as_deref()), ("menu", Some("Menu")));
            assert_eq!(surface.fill, t.k.c.layer_01);
            let (rows, first) = (info(&rt, "rows"), info(&rt, "m-item0"));
            assert_eq!(rows.inset, [INSET; 4], "the rows sit {INSET} in");
            assert_eq!((first.role, first.label.as_deref()), ("menuitem", Some("Rename")));
            assert_eq!(first.radius, RADIUS.sm, "concentric: the menu's corner minus the inset");
            assert_eq!(first.rect[3], t.density(crate::foundations::Density::Compact).metrics().row_h, "28 pt rows");
            assert_eq!(inside(&rt, "m-item0", "shortcut").text.as_deref(), Some("⌘R"));
        }
    }

    #[test]
    fn overlay_menu_preset_names_every_row_once() {
        let rt = open_menu(both()[0]);
        for (key, name) in [("m-item0", "Rename"), ("m-item1", "Share"), ("m-item3", "Delete…")] {
            assert!(a11y(&rt, key).is_some_and(|n| n["name"] == name), "{key}");
        }
    }

    #[test]
    fn overlay_menu_preset_closes_on_escape_and_selects_a_row() {
        let mut rt = open_menu(both()[1]);
        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["close"]);
        crate::elements::testing::click(&mut rt, "m-item0");
        assert_eq!(rt.state.log, ["close", "rename"]);
    }

    #[test]
    fn overlay_menu_more_button_is_a_named_ghost_icon_button() {
        fn closed(s: &Layered, layer: &mut Vec<El>) -> El {
            menu(s.t, "m").trigger(more_button(s.t, "m-more")).build(s.t.k, layer)
        }
        for t in both() {
            let mut rt = mount_layered(t, closed);
            rt.update(|s, _| s.open = false);
            rt.frame(0.0);
            let b = info(&rt, "m-more");
            assert_eq!((b.role, b.label.as_deref(), b.focusable), ("button", Some("More actions"), true));
            assert!(a11y(&rt, "m-more").is_some_and(|n| n["name"] == "More actions"));
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("m-menu")), "closed: no surface");
        }
    }
}
