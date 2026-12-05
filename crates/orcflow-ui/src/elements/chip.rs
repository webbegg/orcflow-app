//! Chip: a pill that filters a list (hex's labs filter chip) or, with `.on_remove`, a token an
//! input holds. A filter chip is a choice in a bar, so it reads as a `radio` (one at a time) or,
//! with `.multi()`, as a `checkbox`; the selected one wears the raised layer and a stronger edge.

use rune::{El, Tx, el, icon, row, text};
use rune_kit::Acts;

use crate::focus::FocusExt;
use crate::foundations::{SPACE, TextRole, Theme};
use crate::icons;

/// A chip's height; its corners are half of it.
pub const CHIP_H: f32 = 26.0;
/// A chip's sides.
const CHIP_PX: f32 = 10.0;
/// A removable chip's remove button, and how far it sits from the end: concentric with the
/// chip's corners (`CHIP_H / 2 - REMOVE_INSET == REMOVE / 2`).
const REMOVE: f32 = 18.0;
const REMOVE_INSET: f32 = 4.0;
/// The cross inside the remove button.
const REMOVE_ICON: f32 = 12.0;

const _: () = assert!(CHIP_H / 2.0 - REMOVE_INSET == REMOVE / 2.0);
const _: () = assert!((CHIP_H - REMOVE) / 2.0 == REMOVE_INSET);

/// `Chip::new("Beta").count(12).selected(true).on_press(|s: &mut App, _| ..).build(t)`: a 26 pt
/// capsule with the label and, faint after it, an optional count.
pub struct Chip {
    label: String,
    count: Option<usize>,
    selected: bool,
    multi: bool,
    press: Acts,
    remove: Acts,
    removable: bool,
}

impl Chip {
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), count: None, selected: false, multi: false, press: Acts::new(), remove: Acts::new(), removable: false }
    }

    /// How many things the chip filters to, faint after the label.
    pub fn count(mut self, n: usize) -> Self {
        self.count = Some(n);
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    /// Several chips of the bar can be on at once: it reads as a `checkbox`, not a `radio`.
    pub fn multi(mut self) -> Self {
        self.multi = true;
        self
    }

    /// Pressing the chip, by pointer or keyboard. Without it the chip only shows its label.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.press.press_tx(f);
        self
    }

    /// A token: a small round × button at the end, named "Remove <label>".
    pub fn on_remove<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.remove.press_tx(f);
        self.removable = true;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let pressable = !self.press.is_empty();
        let radius = CHIP_H / 2.0;
        let mut chip = row()
            .h(CHIP_H)
            .pl(CHIP_PX)
            .pr(if self.removable { REMOVE_INSET } else { CHIP_PX })
            .gap(SPACE.xs)
            .center_y()
            .radius(radius)
            .border(t.hair, if self.selected { c.border_base } else { t.border_muted() })
            .label(self.label.clone());
        if self.selected {
            chip = chip.fill(c.layer_02);
        }
        chip = if pressable {
            let role = if self.multi { "checkbox" } else { "radio" };
            let chip = chip.role(role).checked(self.selected).focusable(true).focus_default(t.p).hover(c.hover).press(c.pressed);
            self.press.apply(chip, true)
        } else {
            chip.role("group")
        };
        chip = chip.child(
            text(self.label.clone()).key("label").font(t.font(TextRole::Row)).color(if self.selected { t.text() } else { t.muted() }).a11y_hidden(),
        );
        if let Some(n) = self.count {
            chip = chip.child(text(n.to_string()).key("count").font(t.font(TextRole::Meta)).color(t.faint()).a11y_hidden());
        }
        if self.removable {
            let button = el()
                .key("remove")
                .role("button")
                .label(format!("Remove {}", self.label))
                .size(REMOVE, REMOVE)
                .center()
                .radius(REMOVE / 2.0)
                .focusable(true)
                .focus_default(t.p)
                .hover(c.hover)
                .press(c.pressed)
                .child(icon(&icons::CLOSE_SMALL, REMOVE_ICON).key("icon").color(c.icon_muted).a11y_hidden());
            chip = chip.child(self.remove.apply(button, true));
        }
        chip
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{both, info, inside, mount};

    struct Nothing;

    fn view(t: Theme<'static>) -> El {
        rune::row()
            .child(Chip::new("All").count(12).selected(true).on_press(|_: &mut Nothing, _| {}).build(t).key("on"))
            .child(Chip::new("Beta").count(3).on_press(|_: &mut Nothing, _| {}).build(t).key("off"))
            .child(Chip::new("Voice").multi().on_press(|_: &mut Nothing, _| {}).build(t).key("multi"))
    }

    #[test]
    fn elements_chip_selected_is_raised_with_a_stronger_edge() {
        for t in both() {
            let rt = mount(t, view);
            let (on, off, multi) = (info(&rt, "on"), info(&rt, "off"), info(&rt, "multi"));
            let c = &t.k.c;
            assert_eq!((on.rect[3], on.radius), (CHIP_H, CHIP_H / 2.0));
            assert_eq!((on.fill, on.border_color), (c.layer_02, Some(c.border_base)));
            assert_ne!(off.fill, c.layer_02);
            assert_eq!(off.border_color, Some(t.border_muted()));
            assert_eq!((on.role, off.role, multi.role), ("radio", "radio", "checkbox"));
            assert_eq!(on.label.as_deref(), Some("All"));
            assert!(on.focusable && off.focusable);
            assert_eq!(inside(&rt, "on", "label").text_color, Some(t.text()));
            assert_eq!(inside(&rt, "off", "label").text_color, Some(t.muted()));
            assert_eq!(inside(&rt, "on", "count").text.as_deref(), Some("12"));
            assert_eq!(inside(&rt, "off", "count").text_color, Some(t.faint()));
        }
    }

    #[test]
    fn elements_chip_says_whether_it_is_checked() {
        fn states(v: &serde_json::Value, key: &str) -> Option<String> {
            if v.get("key").and_then(|k| k.as_str()) == Some(key) {
                return Some(v.get("states")?.to_string());
            }
            v.get("children")?.as_array()?.iter().find_map(|c| states(c, key))
        }
        let rt = mount(both()[0], view);
        let tree = rt.accessibility_json();
        assert_eq!(states(&tree, "on").as_deref(), Some(r#"["checked"]"#));
        assert_eq!(states(&tree, "off").as_deref(), Some(r#"["unchecked"]"#));
    }

    #[test]
    fn elements_chip_remove_runs_its_own_handler_not_the_chips() {
        use crate::elements::testing::{Mounted, click};
        fn view(t: Theme<'static>) -> El {
            Chip::new("rust")
                .on_press(|s: &mut Mounted, _: &mut Tx| s.log.push("pick"))
                .on_remove(|s: &mut Mounted, _: &mut Tx| s.log.push("remove"))
                .build(t)
                .key("token")
        }
        let mut rt = mount(both()[0], view);
        click(&mut rt, "remove");
        assert_eq!(rt.state.log, ["remove"]);
        let r = info(&rt, "token").rect;
        rt.pointer_down(r[0] + 8.0, r[1] + r[3] / 2.0);
        rt.pointer_up(r[0] + 8.0, r[1] + r[3] / 2.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["remove", "pick"]);
    }

    #[test]
    fn elements_chip_removable_names_its_button_and_hugs_the_edge() {
        fn removable(t: Theme<'static>) -> El {
            Chip::new("rust").on_remove(|_: &mut Nothing, _| {}).build(t).key("token")
        }
        for t in both() {
            let rt = mount(t, removable);
            let (token, button) = (info(&rt, "token"), inside(&rt, "token", "remove"));
            assert_eq!((button.role, button.label.as_deref()), ("button", Some("Remove rust")));
            assert!(button.focusable);
            assert_eq!((button.rect[2], button.radius), (REMOVE, REMOVE / 2.0));
            assert_eq!(token.rect[0] + token.rect[2] - (button.rect[0] + button.rect[2]), REMOVE_INSET);
            assert_eq!(token.role, "group", "a token with no press handler is not a choice");
        }
    }
}
