//! SplitButton: a primary action and a ▾ trigger that opens a menu of its alternatives
//! (opencode's "Open in ▾" toolbar button, `split-button.css`).
//!
//! Two buttons side by side with a hairline of its own between them, each half rounding its
//! outer corners and keeping its keyboard ring inside its edge ([`focus::split_half`]), so the
//! ring follows the corners. The menu is the caller's: the trigger only reports whether it is
//! open (`.expanded(open)`, held in the pressed fill), and `on_menu` is where the caller opens
//! it. Like a [`ButtonGroup`](super::button_group::ButtonGroup) its pieces are separate buttons,
//! never one fill with a rule cut into it (hex's rule).

use rune::{El, Icon, Tx, el, icon, row, text};
use rune_kit::{Acts, over};

use crate::focus::split_half;
use crate::foundations::{RADIUS, SPACE, TextRole, Theme};
use crate::icons;

/// The trigger half's width: its glyph with a 4 pt step of room either side.
const TRIGGER_W: f32 = SPACE.xl;
/// A half's glyph beside its label, and the trigger's.
const GLYPH_GAP: f32 = SPACE.xs;
/// The primary half's sides.
const MAIN_PX: f32 = SPACE.md;
/// A disabled split button's layer opacity (the kit's neutral button).
const DISABLED_OPACITY: f32 = 0.5;

/// `SplitButton::new("Open", "More ways to open").expanded(open).on_press(..).on_menu(..).build(t)`:
/// the primary action, then the ▾ trigger.
pub struct SplitButton {
    label: String,
    menu_label: String,
    icon: Option<&'static Icon>,
    expanded: bool,
    disabled: bool,
    press: Acts,
    menu: Acts,
}

impl SplitButton {
    /// `label` names the primary action; `menu_label` names the trigger ("More options") for
    /// assistive technology and its tooltip.
    pub fn new(label: impl Into<String>, menu_label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            menu_label: menu_label.into(),
            icon: None,
            expanded: false,
            disabled: false,
            press: Acts::new(),
            menu: Acts::new(),
        }
    }

    /// A 16 pt icon before the primary label.
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }

    /// Whether the menu is open: the trigger holds the pressed fill and reads as expanded.
    pub fn expanded(mut self, open: bool) -> Self {
        self.expanded = open;
        self
    }

    pub fn disabled(mut self, off: bool) -> Self {
        self.disabled = off;
        self
    }

    /// What the primary action does, over the app's state `S`.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.press.press_tx(f);
        self
    }

    /// What the trigger does (open the menu), over the app's state `S`.
    pub fn on_menu<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.menu.press_tx(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let h = t.metrics().control_h;
        let enabled = !self.disabled;
        let base = c.bg_button_neutral;

        let main_label = self.label.clone();
        let mut main = row().key("main").role("button").label(self.label.clone()).h(h).px(MAIN_PX).gap(GLYPH_GAP).center().fill(base);
        if let Some(i) = self.icon {
            main = main.child(icon(i, t.metrics().icon).key("icon").color(c.text_base).a11y_hidden());
        }
        main = main.child(text(self.label).key("label").font(t.font(TextRole::Strong)).color(c.text_base).a11y_hidden());

        let open = self.expanded;
        let trigger = row()
            .key("trigger")
            .role("button")
            .label(self.menu_label.clone())
            .help(self.menu_label)
            .expanded(open)
            .w(TRIGGER_W)
            .h(h)
            .center()
            .fill(if open { over(c.pressed, base) } else { base })
            .child(icon(&icons::CHEVRON_DOWN, t.metrics().icon).key("chevron").color(c.icon_base).a11y_hidden());

        let (mut main, mut trigger) =
            (split_half(main.disabled(!enabled), t.p, RADIUS.md, false), split_half(trigger.disabled(!enabled), t.p, RADIUS.md, true));
        if enabled {
            main = self.press.apply(t.k.interactive_with(main.focusable(true), c.hover, c.pressed), true);
            trigger = self.menu.apply(t.k.interactive_with(trigger.focusable(true), c.hover, c.pressed), true);
        }
        // Two buttons with a rule of their own between them, never one fill with a rule in it.
        let rule = el().key("rule").w(t.hair).h_full().fill(t.border()).a11y_hidden();
        let split = row().role("group").label(main_label).h(h).center_y().radius(RADIUS.md).child(main).child(rule).child(trigger);
        let split = t.k.elevate(split, &t.k.elevation.button_neutral);
        if enabled { split } else { split.disabled(true).layer_opacity(DISABLED_OPACITY) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{both, info, inside, mount};

    fn closed(t: Theme<'static>) -> El {
        SplitButton::new("Open", "More ways to open").icon(&icons::FOLDER).build(t).key("split")
    }

    fn open(t: Theme<'static>) -> El {
        SplitButton::new("Open", "More ways to open").expanded(true).build(t).key("split")
    }

    fn off(t: Theme<'static>) -> El {
        SplitButton::new("Open", "More ways to open").disabled(true).build(t).key("split")
    }

    #[test]
    fn elements_split_button_trigger_reports_whether_the_menu_is_open() {
        for t in both() {
            let rt = mount(t, closed);
            let (main, trigger) = (inside(&rt, "split", "main"), inside(&rt, "split", "trigger"));
            assert_eq!((trigger.role, trigger.label.as_deref(), trigger.expanded), ("button", Some("More ways to open"), Some(false)));
            assert_eq!((main.role, main.label.as_deref(), main.expanded), ("button", Some("Open"), None));
            assert_eq!(trigger.fill, t.k.c.bg_button_neutral);

            let rt = mount(t, open);
            let trigger = inside(&rt, "split", "trigger");
            assert_eq!(trigger.expanded, Some(true));
            assert_ne!(trigger.fill, t.k.c.bg_button_neutral, "an open menu's trigger holds the pressed fill");
            assert_eq!(inside(&rt, "split", "main").fill, t.k.c.bg_button_neutral);
        }
    }

    #[test]
    fn elements_split_button_halves_sit_edge_to_edge_around_a_hairline() {
        for t in both() {
            let rt = mount(t, closed);
            let (main, rule, trigger) = (inside(&rt, "split", "main"), inside(&rt, "split", "rule"), inside(&rt, "split", "trigger"));
            assert!((main.rect[0] + main.rect[2] - rule.rect[0]).abs() < 1e-3);
            assert!((rule.rect[0] + rule.rect[2] - trigger.rect[0]).abs() < 1e-3);
            assert_eq!((main.rect[3], trigger.rect[3], trigger.rect[2]), (t.metrics().control_h, t.metrics().control_h, TRIGGER_W));
            assert!((rule.rect[2] - t.hair).abs() < 1e-3);
            assert_eq!(rule.fill, t.border());
            assert!(main.focusable && trigger.focusable);
        }
    }

    #[test]
    fn elements_split_button_disabled_takes_no_focus() {
        for t in both() {
            let rt = mount(t, off);
            assert!(!inside(&rt, "split", "main").focusable && !inside(&rt, "split", "trigger").focusable);
            assert!(info(&rt, "split").layer_opacity < 1.0);
        }
    }
}
