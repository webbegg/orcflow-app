//! ButtonGroup: two or more buttons joined edge to edge into one control, for a toolbar's
//! Bold / Italic / Underline or a pager's Prev / Next.
//!
//! **Hex's rule** ("two buttons side by side, never one fill with a rule inside it",
//! `capture_capsule/surface.rs`) is kept in the form that suits a joined control: every segment
//! is its own button, with its own fill, hover, press and focus ring, and the hairline between
//! two of them is a sibling element in its own right, never a line cut into a shared fill. The
//! group's ends round by [`RADIUS`]`.md` and the joins stay square (each segment rounds its own
//! corners, so the group needs no clip, which would cut the kit's edge shadow), so the pieces
//! read as one control while each stays a real button. A segment's keyboard ring sits inside
//! its edge ([`FocusExt::focus_inset`]) and follows its corners, so it never covers a
//! neighbour.
//!
//! Segments are built from the kit's neutral button skin (fill, hover, press, ink) rather than
//! stacked `Button`s: a kit button carries its own shadow and corners, which would double up at
//! every join.

use rune::{El, Icon, Tx, el, icon, row, text};
use rune_kit::{Acts, over};

use crate::focus::FocusExt;
use crate::foundations::{RADIUS, SPACE, TextRole, Theme};

/// A segment's sides when it shows a label.
const SEGMENT_PX: f32 = SPACE.md;
/// A segment's icon beside its label, and on its own.
const SEGMENT_GAP: f32 = SPACE.xs;
/// A segment's layer opacity while disabled (the kit's neutral button).
const DISABLED_OPACITY: f32 = 0.5;

/// One segment of a [`ButtonGroup`]: `GroupItem::new("Bold").selected(true)`.
pub struct GroupItem {
    key: String,
    label: String,
    icon: Option<&'static Icon>,
    icon_only: bool,
    /// `Some` for a toggle (read as pressed or not), `None` for a plain action.
    selected: Option<bool>,
    disabled: bool,
    acts: Acts,
}

impl GroupItem {
    /// A segment named `label`, which it shows (and keys by) unless [`icon_only`](Self::icon_only).
    pub fn new(label: impl Into<String>) -> Self {
        let label = label.into();
        Self { key: label.clone(), label, icon: None, icon_only: false, selected: None, disabled: false, acts: Acts::new() }
    }

    /// The segment's key, when its label is not unique or not stable.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    /// A 16 pt icon before the label.
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }

    /// Shows the icon alone, square: the label stays as the accessible name and the tooltip.
    pub fn icon_only(mut self) -> Self {
        self.icon_only = true;
        self
    }

    /// Makes the segment a toggle (`aria-pressed`), on or not; on, it holds the pressed fill.
    /// A segment never given this is a plain action, and assistive technology reads it as one.
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = Some(on);
        self
    }

    pub fn disabled(mut self, off: bool) -> Self {
        self.disabled = off;
        self
    }

    /// What pressing the segment does, over the app's state `S`.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }
}

/// `ButtonGroup::new("Text style").item(GroupItem::new("Bold")).item(..).build(t)`: segments
/// side by side in a row, read as a `group` named `name`, each a button in the neutral skin.
pub struct ButtonGroup {
    name: String,
    items: Vec<GroupItem>,
}

impl ButtonGroup {
    /// A group of buttons that does `name` together ("Text style", "Page").
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), items: Vec::new() }
    }

    pub fn item(mut self, item: GroupItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = GroupItem>) -> Self {
        self.items.extend(items);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let n = self.items.len();
        let h = t.metrics().control_h;
        let rtl = sleipnir_i18n::direction() == sleipnir_i18n::Direction::Rtl;
        let mut group = row().role("group").label(self.name).h(h).center_y().radius(RADIUS.md);
        for (i, item) in self.items.into_iter().enumerate() {
            if i > 0 {
                // A rule of its own between two buttons, not a line inside one fill.
                group = group.child(el().key(format!("rule-{i}")).w(t.hair).h_full().fill(t.border()).a11y_hidden());
            }
            group = group.child(segment(t, item, corners(i, n, RADIUS.md, rtl), h));
        }
        t.k.elevate(group, &t.k.elevation.button_neutral)
    }
}

/// The corners of segment `i` of `n`, `[top-left, top-right, bottom-right, bottom-left]`: the
/// group's two ends round by `radius` and every join stays square. In a right-to-left window
/// the first segment is the right-hand one.
pub fn corners(i: usize, n: usize, radius: f32, rtl: bool) -> [f32; 4] {
    // The radius on the segment's leading side (the group's start, for the first) and trailing.
    let lead = if i == 0 { radius } else { 0.0 };
    let trail = if i + 1 == n { radius } else { 0.0 };
    if rtl { [trail, lead, lead, trail] } else { [lead, trail, trail, lead] }
}

fn segment(t: Theme, item: GroupItem, corners: [f32; 4], h: f32) -> El {
    let c = &t.k.c;
    let enabled = !item.disabled;
    let base = c.bg_button_neutral;
    let fill = if item.selected == Some(true) { over(c.pressed, base) } else { base };
    let font = t.font(TextRole::Strong);
    let mut e = row()
        .key(item.key)
        .role("button")
        .label(item.label.clone())
        .h(h)
        .gap(SEGMENT_GAP)
        .center()
        .fill(fill)
        .corners(corners)
        .focus_inset(t.p)
        .disabled(!enabled);
    if let Some(on) = item.selected {
        e = e.checked(on);
    }
    e = if item.icon_only { e.w(h).help(item.label.clone()) } else { e.px(SEGMENT_PX) };
    if let Some(i) = item.icon {
        e = e.child(icon(i, t.metrics().icon).key("icon").color(c.text_base).a11y_hidden());
    }
    if !item.icon_only {
        e = e.child(text(item.label).key("label").font(font).color(c.text_base).a11y_hidden());
    }
    if enabled {
        e = item.acts.apply(t.k.interactive_with(e.focusable(true), c.hover, c.pressed), true);
    } else {
        e = e.layer_opacity(DISABLED_OPACITY);
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, both, click, info, inside, mount, states};
    use crate::icons;

    fn view(t: Theme<'static>) -> El {
        ButtonGroup::new("Text style")
            .item(GroupItem::new("Bold"))
            .item(GroupItem::new("Italic").selected(true))
            .item(GroupItem::new("Underline").icon(&icons::EDIT))
            .item(GroupItem::new("Copy").icon(&icons::COPY).icon_only().disabled(true))
            .build(t)
            .key("group")
    }

    #[test]
    fn elements_button_group_toggles_read_as_pressed_and_actions_do_not() {
        fn view(t: Theme<'static>) -> El {
            rune::col()
                .child(
                    ButtonGroup::new("Text style")
                        .item(GroupItem::new("Bold").selected(true).on_press(|s: &mut Mounted, _: &mut Tx| s.log.push("bold")))
                        .item(GroupItem::new("Italic").selected(false).on_press(|s: &mut Mounted, _: &mut Tx| s.log.push("italic")))
                        .build(t),
                )
                .child(ButtonGroup::new("Page").item(GroupItem::new("Back")).item(GroupItem::new("Forward")).build(t))
                .child(ButtonGroup::new("Alone").item(GroupItem::new("Only")).build(t))
        }
        let mut rt = mount(both()[0], view);
        assert!(states(&rt, "Bold").contains("\"checked\""), "{}", states(&rt, "Bold"));
        assert!(states(&rt, "Italic").contains("unchecked"));
        assert!(!states(&rt, "Back").contains("checked"), "an action is not a toggle: {}", states(&rt, "Back"));
        // A group of one builds (its corners are `corners(0, 1, ..)`, tested below).
        assert_eq!(info(&rt, "Only").role, "button");
        click(&mut rt, "Italic");
        assert_eq!(rt.state.log, ["italic"], "only the pressed segment's handler runs");
    }

    #[test]
    fn elements_button_group_rounds_only_its_outer_corners() {
        let r = RADIUS.md;
        assert_eq!(corners(0, 3, r, false), [r, 0.0, 0.0, r]);
        assert_eq!(corners(1, 3, r, false), [0.0; 4]);
        assert_eq!(corners(2, 3, r, false), [0.0, r, r, 0.0]);
        // Right to left: the first segment is the right-hand one.
        assert_eq!(corners(0, 3, r, true), [0.0, r, r, 0.0]);
        assert_eq!(corners(2, 3, r, true), [r, 0.0, 0.0, r]);
        // A group of one is a plain rounded button.
        assert_eq!(corners(0, 1, r, false), [r; 4]);
        assert_eq!(corners(0, 1, r, true), [r; 4]);
    }

    #[test]
    fn elements_button_group_joins_segments_with_a_hairline_of_their_own() {
        for t in both() {
            let rt = mount(t, view);
            let group = info(&rt, "group");
            assert_eq!((group.role, group.label.as_deref()), ("group", Some("Text style")));
            let (bold, italic) = (info(&rt, "Bold"), info(&rt, "Italic"));
            let rule = info(&rt, "rule-1");
            // Edge to edge: segment, rule, segment, with no gap and the rule a hairline wide.
            assert!((rule.rect[2] - t.hair).abs() < 1e-3);
            assert!((bold.rect[0] + bold.rect[2] - rule.rect[0]).abs() < 1e-3);
            assert!((rule.rect[0] + rule.rect[2] - italic.rect[0]).abs() < 1e-3);
            assert_eq!(rule.fill, t.border());
            assert_eq!(bold.rect[1], italic.rect[1]);
            assert_eq!(bold.rect[3], t.metrics().control_h);
        }
    }

    #[test]
    fn elements_button_group_segments_are_named_buttons_and_the_selected_one_is_pressed() {
        for t in both() {
            let rt = mount(t, view);
            for name in ["Bold", "Italic", "Underline", "Copy"] {
                let b = info(&rt, name);
                assert_eq!((b.role, b.label.as_deref()), ("button", Some(name)));
            }
            let (bold, italic) = (info(&rt, "Bold"), info(&rt, "Italic"));
            assert_ne!(bold.fill, italic.fill, "the selected segment holds the pressed fill");
            assert_eq!(bold.fill, t.k.c.bg_button_neutral);
            assert!(info(&rt, "Bold").focusable && !info(&rt, "Copy").focusable);
            // An icon-only segment is square and draws no label.
            assert_eq!(info(&rt, "Copy").rect[2], t.metrics().control_h);
            assert_eq!(inside(&rt, "Underline", "label").text_color, Some(t.k.c.text_base));
            assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("label") && e.path.starts_with(&info(&rt, "Copy").path)));
        }
    }
}
