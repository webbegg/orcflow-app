//! Settings rows (hex's `copy_row`, `setting_row`, `toggle_row`, `managed_row`): a title on the
//! left and its control on the right, for the rows of a [`FormSection`](super::section::FormSection)'s
//! card.
//!
//! - [`SettingRow`]: a title, an optional description under it, a leading icon, a tag after the
//!   title and any control. When the row is too narrow for the copy (100 pt) and the control
//!   side by side, the control wraps below.
//! - [`ToggleRow`]: the whole row presses and is the `switch` assistive technology reads; the
//!   [`Switch`](rune_kit::Switch) in it only shows the state. The row draws no hover fill.
//! - [`ManagedRow`]: a switch an organisation holds off, with the note that says so.
//!
//! A row is named by its title and, with a description, describes itself with it; the texts
//! inside stay out of the accessibility tree. Parts are keyed `title`, `description`,
//! `control`, `icon` and `tag` (a tag puts the title and itself in a `title-line`); callers
//! key the row.

use rune::{Color, El, Icon, Tx, col, icon, row};
use rune_kit::{Acts, Switch};

use crate::focus::FocusExt;
use crate::foundations::{Density, RADIUS, SPACE, TextRole, Theme};

/// The narrowest a row's copy gets before the control wraps below it.
pub const COPY_MIN_W: f32 = 100.0;
/// A row's copy side to its control side, once they sit on one line.
const CONTROL_GAP: f32 = SPACE.xl;
/// A wrapped control to the copy above it.
const WRAP_GAP: f32 = SPACE.sm;
/// A title to the tag after it.
const TAG_GAP: f32 = SPACE.sm;
/// A title to its description.
const LINE_GAP: f32 = SPACE.xxs;
/// A row's room above and below its copy: comfortable, and in a compact list.
const PAD_Y: f32 = SPACE.sm;
const PAD_Y_COMPACT: f32 = SPACE.xs;

/// `SettingRow::new("Folder").description("Where shots go").control(button).build(t)`.
pub struct SettingRow {
    title: String,
    description: Option<String>,
    description_ink: Option<Color>,
    icon: Option<&'static Icon>,
    tag: Option<crate::elements::Tag>,
    control: Option<El>,
    nested: bool,
}

impl SettingRow {
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), description: None, description_ink: None, icon: None, tag: None, control: None, nested: false }
    }

    /// A second line, muted, wrapping. The row's accessible description.
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = Some(s.into());
        self
    }

    /// The description in an ink of its own (an error, a progress note) instead of the muted one.
    pub fn description_ink(mut self, c: Color) -> Self {
        self.description_ink = Some(c);
        self
    }

    /// A 16 pt icon in a 28 pt column before the title.
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }

    /// A small tag after the title.
    pub fn tag(mut self, tag: crate::elements::Tag) -> Self {
        self.tag = Some(tag);
        self
    }

    /// What the row sets, on its right.
    pub fn control(mut self, e: El) -> Self {
        self.control = Some(e);
        self
    }

    /// The row belongs to the icon row above it: its title starts where that row's title does.
    pub fn nested(mut self) -> Self {
        self.nested = true;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let m = t.metrics();
        let title = t.typeset(TextRole::Row, self.title.clone()).key("title").a11y_hidden();
        let title = match self.tag {
            None => title,
            Some(tag) => row().key("title-line").gap(TAG_GAP).center_y().child(title).child(tag.build(t).key("tag")),
        };
        let mut copy = col().key("copy").w(COPY_MIN_W).min_w(COPY_MIN_W).grow(1.0).gap(LINE_GAP).child(title);
        if let Some(d) = &self.description {
            let ink = self.description_ink.unwrap_or_else(|| t.ink(TextRole::Description));
            copy = copy.child(t.typeset(TextRole::Description, d.clone()).key("description").color(ink).wrap().a11y_hidden());
        }
        let lead = match self.icon {
            None => copy,
            Some(glyph) => row()
                .key("lead")
                .w(COPY_MIN_W + m.icon_lead)
                .min_w(COPY_MIN_W + m.icon_lead)
                .grow(1.0)
                .gap(m.icon_lead - m.icon)
                .center_y()
                .child(icon(glyph, m.icon).key("icon").color(t.k.c.icon_base).a11y_hidden())
                .child(copy),
        };
        let height = if self.description.is_some() { m.row_h_described } else { m.row_h };
        let mut r = row()
            .min_h(height)
            .px(m.row_px)
            .py(if t.density == Density::Compact { PAD_Y_COMPACT } else { PAD_Y })
            .gaps(WRAP_GAP, CONTROL_GAP)
            .center_y()
            .justify_between()
            .flex_wrap()
            .radius(RADIUS.md)
            .label(self.title)
            .child(lead);
        if self.nested {
            r = r.pl(m.row_px + m.icon_lead);
        }
        if let Some(d) = self.description {
            r = r.description(d);
        }
        match self.control {
            Some(c) => r.child(row().key("control").center_y().child(c)),
            None => r,
        }
    }
}

/// `ToggleRow::new("Launch at login", on).on_toggle(|s: &mut App, on, _| ..).build(t)`: a
/// setting row whose whole width presses. The row is the one `switch` (named by its title,
/// `checked` while on, a Tab stop); the [`Switch`] inside is `focusable(false)` and hidden from
/// assistive technology. The callback gets the value the press asks for.
pub struct ToggleRow {
    row: SettingRow,
    on: bool,
    acts: Acts,
}

impl ToggleRow {
    pub fn new(title: impl Into<String>, on: bool) -> Self {
        Self { row: SettingRow::new(title), on, acts: Acts::new() }
    }

    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.row = self.row.description(s);
        self
    }

    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.row = self.row.icon(i);
        self
    }

    pub fn tag(mut self, tag: crate::elements::Tag) -> Self {
        self.row = self.row.tag(tag);
        self
    }

    pub fn nested(mut self) -> Self {
        self.row = self.row.nested();
        self
    }

    /// Pressing the row, by pointer or keyboard, with the new value (`!on`).
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        let next = !self.on;
        self.acts.press_tx(move |s: &mut S, tx: &mut Tx| f(s, next, tx));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let switch = Switch::new(self.on).build(t.k).key("switch").focusable(false).a11y_hidden();
        let r = self.row.control(switch).build(t).role("switch").checked(self.on).focusable(true).focus_inset(t.p);
        self.acts.apply(r, true)
    }
}

/// `ManagedRow::new("Auto-update", "Managed by your organisation").build(t)`: a setting an
/// organisation holds off. An off switch that cannot be turned on, and `note` as the row's
/// description; pressing it does nothing.
pub struct ManagedRow {
    row: SettingRow,
}

impl ManagedRow {
    pub fn new(title: impl Into<String>, note: impl Into<String>) -> Self {
        Self { row: SettingRow::new(title).description(note) }
    }

    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.row = self.row.icon(i);
        self
    }

    pub fn nested(mut self) -> Self {
        self.row = self.row.nested();
        self
    }

    pub fn build(self, t: Theme) -> El {
        let switch = Switch::new(false).disabled(true).build(t.k).key("switch").focusable(false).a11y_hidden();
        self.row.control(switch).build(t).role("switch").checked(false).disabled(true)
    }
}

#[cfg(test)]
mod tests {
    use rune::el;

    use super::*;
    use crate::elements::Tag;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount, states};
    use crate::foundations::Tone;
    use crate::icons;

    /// A row as wide as a settings panel.
    const ROW_W: f32 = 420.0;

    /// A stand-in control of width `w`.
    fn block(w: f32) -> El {
        el().key("block").size(w, 16.0)
    }

    fn plain(t: Theme<'static>) -> El {
        col()
            .child(SettingRow::new("Folder").control(block(80.0)).build(t).w(ROW_W).key("plain"))
            .child(SettingRow::new("Folder").description("Where shots go").control(block(80.0)).build(t).w(ROW_W).key("described"))
            .child(SettingRow::new("Folder").icon(&icons::FOLDER).tag(Tag::new("Beta").tone(Tone::Accent)).build(t).w(ROW_W).key("icon"))
            .child(SettingRow::new("Nested").nested().build(t).w(ROW_W).key("nested"))
    }

    fn toggles(t: Theme<'static>) -> El {
        col()
            .child(
                ToggleRow::new("Launch at login", true)
                    .description("Open when you sign in")
                    .on_toggle(|s: &mut Mounted, on, _: &mut Tx| s.log.push(if on { "on" } else { "off" }))
                    .build(t)
                    .w(ROW_W)
                    .key("on"),
            )
            .child(
                ToggleRow::new("Sounds", false)
                    .on_toggle(|s: &mut Mounted, on, _: &mut Tx| s.log.push(if on { "on" } else { "off" }))
                    .build(t)
                    .w(ROW_W)
                    .key("off"),
            )
    }

    fn managed(t: Theme<'static>) -> El {
        ManagedRow::new("Auto-update", "Managed by your organisation").icon(&icons::FOLDER).build(t).w(ROW_W).key("managed")
    }

    #[test]
    fn forms_setting_row_takes_its_height_from_the_density() {
        for t in both() {
            let rt = mount(t, plain);
            let m = t.metrics();
            assert_eq!(info(&rt, "plain").rect[3], m.row_h);
            assert_eq!(info(&rt, "described").rect[3], m.row_h_described);
            assert_eq!(info(&rt, "icon").rect[3], m.row_h);
        }
        let compact = both()[0].density(Density::Compact);
        let rt = mount(compact, plain);
        assert_eq!(info(&rt, "plain").rect[3], compact.metrics().row_h);
        // Two lines of copy are taller than a compact row's minimum: the minimum is a floor.
        assert!(info(&rt, "described").rect[3] >= compact.metrics().row_h_described);
        assert!(info(&rt, "described").rect[3] < both()[0].metrics().row_h_described);
    }

    #[test]
    fn forms_setting_row_shows_its_description_only_when_it_has_one() {
        for t in both() {
            let rt = mount(t, plain);
            let d = inside(&rt, "described", "description");
            assert_eq!((d.text.as_deref(), d.text_color), (Some("Where shots go"), Some(t.muted())));
            let title = inside(&rt, "described", "title");
            assert!(d.rect[1] > title.rect[1], "under the title");
            let has = |row: &str| {
                let p = info(&rt, row);
                rt.elements().iter().any(|e| e.key.as_deref() == Some("description") && e.path.starts_with(&p.path))
            };
            assert!(has("described") && !has("plain") && !has("icon"));
            assert_eq!(info(&rt, "described").label.as_deref(), Some("Folder"));
        }
    }

    #[test]
    fn forms_setting_row_description_can_take_an_ink_of_its_own() {
        fn view(t: Theme<'static>) -> El {
            SettingRow::new("Upload").description("Failed").description_ink(t.tone(Tone::Danger).fg).build(t).key("row")
        }
        let t = both()[1];
        let rt = mount(t, view);
        assert_eq!(inside(&rt, "row", "description").text_color, Some(t.tone(Tone::Danger).fg));
    }

    #[test]
    fn forms_setting_row_puts_the_control_on_the_right_and_names_the_row_by_its_title() {
        let rt = mount(both()[0], plain);
        let (row, title, control) = (info(&rt, "plain"), inside(&rt, "plain", "title"), inside(&rt, "plain", "control"));
        assert!(control.rect[0] > title.rect[0]);
        assert_eq!(control.rect[0] + control.rect[2], row.rect[0] + row.rect[2] - both()[0].metrics().row_px);
        let tree = a11y(&rt, "plain").map(|n| n.to_string()).unwrap_or_default();
        assert_eq!(tree.matches("Folder").count(), 1, "the title's text is not a second name: {tree}");
    }

    #[test]
    fn forms_setting_row_icon_sits_in_a_28_pt_column_and_a_tag_follows_the_title() {
        for t in both() {
            let rt = mount(t, plain);
            let m = t.metrics();
            let (row, glyph, title, tag) = (info(&rt, "icon"), inside(&rt, "icon", "icon"), inside(&rt, "icon", "title"), inside(&rt, "icon", "tag"));
            assert_eq!((glyph.rect[2], glyph.rect[3]), (m.icon, m.icon));
            assert_eq!(title.rect[0] - (row.rect[0] + m.row_px), m.icon_lead, "the title starts a column after the row's text");
            assert!(tag.rect[0] >= title.rect[0] + title.rect[2]);
            assert_eq!(tag.role, "status");
        }
    }

    #[test]
    fn forms_setting_row_nested_starts_where_an_icon_rows_title_does() {
        let rt = mount(both()[0], plain);
        assert_eq!(inside(&rt, "nested", "title").rect[0], inside(&rt, "icon", "title").rect[0]);
        assert_ne!(inside(&rt, "plain", "title").rect[0], inside(&rt, "icon", "title").rect[0]);
    }

    #[test]
    fn forms_setting_row_control_wraps_below_when_the_copy_would_be_squeezed() {
        fn narrow(t: Theme<'static>) -> El {
            col().w(220.0).child(SettingRow::new("Folder").control(block(160.0)).build(t).key("row"))
        }
        fn wide(t: Theme<'static>) -> El {
            col().w(420.0).child(SettingRow::new("Folder").control(block(160.0)).build(t).key("row"))
        }
        let t = both()[0];
        let (n, w) = (mount(t, narrow), mount(t, wide));
        let (nt, nc) = (inside(&n, "row", "title"), inside(&n, "row", "control"));
        assert!(nc.rect[1] >= nt.rect[1] + nt.rect[3], "below the title");
        let (wt, wc) = (inside(&w, "row", "title"), inside(&w, "row", "control"));
        assert!(wc.rect[1] < wt.rect[1] + wt.rect[3], "beside the title");
        assert!(info(&n, "row").rect[3] > info(&w, "row").rect[3], "the wrapped row is taller");
    }

    #[test]
    fn forms_toggle_row_is_one_switch_with_its_state_and_a_hidden_inner_switch() {
        for t in both() {
            let rt = mount(t, toggles);
            let (on, off) = (info(&rt, "on"), info(&rt, "off"));
            assert_eq!((on.role, off.role), ("switch", "switch"));
            assert!(on.focusable && off.focusable);
            assert_eq!(on.label.as_deref(), Some("Launch at login"));
            assert_eq!(states(&rt, "on"), r#"["checked"]"#);
            assert_eq!(states(&rt, "off"), r#"["unchecked"]"#);
            let inner = inside(&rt, "on", "switch");
            assert!(!inner.focusable);
            assert!(a11y(&rt, "switch").is_none(), "the inner switch is out of the tree");
            assert_eq!(on.fill, off.fill, "no row fill of its own");
            assert_eq!(on.rect[3], t.metrics().row_h_described);
        }
    }

    #[test]
    fn forms_toggle_row_press_anywhere_calls_back_with_the_new_value() {
        let mut rt = mount(both()[0], toggles);
        click(&mut rt, "on");
        click(&mut rt, "off");
        click(&mut rt, "switch");
        assert_eq!(rt.state.log[..2], ["off", "on"]);
        assert_eq!(rt.state.log.len(), 3, "a press on the visual switch reaches the row once");
    }

    #[test]
    fn forms_toggle_row_is_reached_and_pressed_by_keyboard() {
        use rune::{Key, KeyEvent, Mods};
        let mut rt = mount(both()[0], toggles);
        for key in [Key::Tab, Key::Text(" ".into())] {
            rt.key(KeyEvent { key, mods: Mods::default() });
            rt.frame(0.0);
        }
        assert!(info(&rt, "on").focused, "the row, not its hidden switch, is the Tab stop");
        assert_eq!(rt.state.log, ["off"], "Space toggles it, with the new value");
    }

    #[test]
    fn forms_toggle_row_shows_no_fill_under_the_pointer() {
        let t = both()[0];
        let mut rt = mount(t, toggles);
        let r = info(&rt, "off").rect;
        let before = info(&rt, "off").fill;
        rt.pointer_move(r[0] + 8.0, r[1] + r[3] / 2.0);
        rt.frame(0.0);
        assert_eq!(info(&rt, "off").fill, before);
    }

    #[test]
    fn forms_managed_row_is_an_off_disabled_switch_with_its_note() {
        for t in both() {
            let mut rt = mount(t, managed);
            let row = info(&rt, "managed");
            assert_eq!((row.role, row.label.as_deref()), ("switch", Some("Auto-update")));
            assert!(states(&rt, "managed").contains("unchecked"));
            assert!(states(&rt, "managed").contains("disabled"), "{}", states(&rt, "managed"));
            assert_eq!(inside(&rt, "managed", "description").text.as_deref(), Some("Managed by your organisation"));
            assert!(!inside(&rt, "managed", "switch").focusable);
            assert_eq!(row.rect[3], t.metrics().row_h_described);
            click(&mut rt, "managed");
            assert!(rt.state.log.is_empty());
        }
    }
}
