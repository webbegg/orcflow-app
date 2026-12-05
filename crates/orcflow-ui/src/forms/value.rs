//! QuietSelect and ValueButton: a value and a chevron, with no field around it.
//!
//! Both are the value column of a settings row (hex's `pick_select` and `value_button`): the
//! current choice in the text ink and a muted chevron, 24 pt tall, lit only by the hover overlay.
//! A [`QuietSelect`] is the kit's [`Select`] in its inline look, whose menu opens under it; a
//! [`ValueButton`] opens something else (a sheet, a picker) and only shows what is chosen.
//!
//! Both hang past the row's content edge by an optical margin, so the chevron's glyph, not its
//! 4 pt of padding, lines up with the edge the other rows' controls end on.

use rune::{El, Icon, Tx, icon, row, text};
use rune_kit::{Acts, Placement, Select, SelectAppearance};
use std::rc::Rc;

use crate::focus::FocusExt;
use crate::foundations::{RADIUS, SPACE, TextRole, Theme, motion};
use crate::icons;

/// How far a quiet select hangs past its row's content edge (hex's `.mr(-8.0)`): the kit's
/// trigger pads its chevron by 4 pt, and the glyph has air of its own.
pub const QUIET_TRAILING_MARGIN: f32 = -8.0;
/// The same for a value button, whose 16 pt chevron sits 1 pt further in (hex's `.mr(-9.0)`).
pub const VALUE_TRAILING_MARGIN: f32 = -9.0;
/// A value button's height, its start and end padding, the gap before the chevron and its size.
pub const VALUE_H: f32 = 24.0;
const VALUE_PL: f32 = SPACE.sm;
const VALUE_PR: f32 = SPACE.xs;
const VALUE_GAP: f32 = SPACE.xs;
const VALUE_CHEVRON: f32 = 16.0;

/// What a select does to the kit's [`Select`] before it builds: the callbacks are generic over
/// the app's state, so they are kept as closures until then.
type Hook = Box<dyn FnOnce(Select) -> Select>;

/// `QuietSelect::new("sort", "Sort by", &["Name", "Date"]).selected(Some(0)).open(s.open)
/// .on_toggle(|s: &mut App, _| s.open = !s.open).on_close(|s: &mut App, _| s.open = false)
/// .on_pick(|s: &mut App, i, _| s.sort = i).build(t, layer)`: the value and a chevron, no
/// field. The trigger is keyed `<key>-trigger`, named `name` and read with the chosen label as
/// its value; its menu goes into the page's overlay `layer` while `open`.
pub struct QuietSelect {
    key: String,
    name: String,
    options: Vec<String>,
    selected: Option<usize>,
    open: bool,
    placement: Placement,
    hooks: Vec<Hook>,
}

impl QuietSelect {
    /// A select keyed `key` (the menu's parts are keyed from it too), named `name`, over `options`.
    pub fn new<S: AsRef<str>>(key: impl Into<String>, name: impl Into<String>, options: &[S]) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            options: options.iter().map(|o| o.as_ref().to_owned()).collect(),
            selected: None,
            open: false,
            placement: Placement::BottomEnd,
            hooks: Vec::new(),
        }
    }

    /// The chosen option, by index.
    pub fn selected(mut self, i: Option<usize>) -> Self {
        self.selected = i;
        self
    }

    /// Whether the menu is open: the app's, flipped by `.on_toggle` and `.on_close`.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Where the menu opens, under the trigger's end unless set.
    pub fn placement(mut self, p: Placement) -> Self {
        self.placement = p;
        self
    }

    /// The trigger pressed: open the menu, or close it.
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.hooks.push(Box::new(move |s| s.on_toggle_tx(f)));
        self
    }

    /// A press outside the open menu, or Escape: close it.
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.hooks.push(Box::new(move |s| s.on_close_tx(f)));
        self
    }

    /// An option chosen, by its index in `options`. The select tells options apart by their
    /// label, so give each a label of its own: of two alike, the first's index is reported.
    pub fn on_pick<S: 'static>(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        let options = self.options.clone();
        let f = Rc::new(f);
        self.hooks.push(Box::new(move |s| {
            s.on_choose(move |state: &mut S, value: &str, tx: &mut Tx| {
                if let Some(i) = options.iter().position(|o| o == value) {
                    f(state, i, tx);
                }
            })
        }));
        self
    }

    pub fn build(self, t: Theme, layer: &mut Vec<El>) -> El {
        let current = self.selected.and_then(|i| self.options.get(i)).map(String::as_str);
        let mut select = Select::new(self.key, &self.options)
            .appearance(SelectAppearance::Inline)
            .current(current)
            .label(self.name)
            .open(self.open)
            .placement(self.placement);
        for hook in self.hooks {
            select = hook(select);
        }
        select.build(t.k, layer).mr(QUIET_TRAILING_MARGIN)
    }
}

/// `ValueButton::new("Language", "English").on_press(|s: &mut App, _| s.sheet = true).build(t)`:
/// the value and a chevron, 24 pt tall, that opens something. Read as a button named
/// "Language: English".
pub struct ValueButton {
    label: String,
    value: String,
    glyph: &'static Icon,
    press: Acts,
}

impl ValueButton {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self { label: label.into(), value: value.into(), glyph: &icons::CHEVRON_DOWN, press: Acts::new() }
    }

    /// The glyph after the value, a chevron down unless set (a sheet might take a chevron right).
    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.glyph = glyph;
        self
    }

    /// Pressing it, by pointer or keyboard.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.press.press_tx(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let button = row()
            .role("button")
            .label(format!("{}: {}", self.label, self.value))
            .focusable(true)
            .focus_default(t.p)
            .h(VALUE_H)
            .pl(VALUE_PL)
            .pr(VALUE_PR)
            .mr(VALUE_TRAILING_MARGIN)
            .gap(VALUE_GAP)
            .center_y()
            .radius(RADIUS.sm)
            .hover(c.hover)
            .press(c.pressed)
            .hover_motion(motion::INSTANT, motion::INSTANT)
            .child(text(self.value).key("value").font(t.font(TextRole::Label)).color(t.text()).truncate().a11y_hidden())
            .child(icon(self.glyph, VALUE_CHEVRON).key("chevron").color(c.icon_muted).a11y_hidden());
        self.press.apply(button, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount};
    use rune::{Env, Runtime, col};

    fn value_view(t: Theme<'static>) -> El {
        row()
            .gap(SPACE.md)
            .child(ValueButton::new("Language", "English").on_press(|s: &mut Mounted, _: &mut Tx| s.log.push("open")).build(t).key("value-button"))
            .child(ValueButton::new("Theme", "System").icon(&icons::CHEVRON_RIGHT).build(t).key("plain"))
    }

    #[test]
    fn forms_value_button_is_named_label_colon_value() {
        for t in both() {
            let rt = mount(t, value_view);
            let b = info(&rt, "value-button");
            assert_eq!((b.role, b.label.as_deref()), ("button", Some("Language: English")));
            assert!(b.focusable);
            assert_eq!((b.rect[3], b.radius), (VALUE_H, RADIUS.sm));
            assert_eq!(inside(&rt, "value-button", "value").text.as_deref(), Some("English"));
            assert_eq!(inside(&rt, "value-button", "value").text_color, Some(t.text()));
            assert_eq!(inside(&rt, "value-button", "chevron").rect[2], VALUE_CHEVRON);
            assert!(a11y(&rt, "value").is_none() && a11y(&rt, "chevron").is_none(), "the inner parts are not read again");
        }
    }

    #[test]
    fn forms_value_button_press_runs_its_handler() {
        let mut rt = mount(both()[0], value_view);
        click(&mut rt, "value-button");
        assert_eq!(rt.state.log, ["open"]);
        // Without a handler it still draws, but there is nothing to run.
        click(&mut rt, "plain");
        assert_eq!(rt.state.log, ["open"]);
    }

    /// Both hang past the row's edge, so the chevron's glyph lines up with the other controls'.
    const _: () = assert!(QUIET_TRAILING_MARGIN < 0.0 && VALUE_TRAILING_MARGIN < 0.0);

    /// A window with one quiet select in it, drawing its menu into the overlay layer.
    struct Window {
        open: bool,
        picked: Option<usize>,
    }

    fn select_view(w: &Window, layer: &mut Vec<El>, t: Theme<'static>) -> El {
        QuietSelect::new("sort", "Sort by", &["Name", "Date", "Size"])
            .selected(w.picked)
            .open(w.open)
            .on_toggle(|w: &mut Window, _: &mut Tx| w.open = !w.open)
            .on_close(|w: &mut Window, _: &mut Tx| w.open = false)
            .on_pick(|w: &mut Window, i: usize, _: &mut Tx| {
                w.picked = Some(i);
                w.open = false;
            })
            .build(t, layer)
    }

    fn window(t: Theme<'static>, open: bool) -> Runtime<Window> {
        fn root(w: &Window, cx: &mut rune::Cx<Window>) -> El {
            let t = Theme::new(crate::palette::pal(cx.env().system_dark), cx.env().scale);
            // The window's layer is rune's: the menu goes in as the second child of a stack.
            let mut layer = Vec::new();
            let trigger = select_view(w, &mut layer, t);
            col().items_start().child(trigger).children(layer)
        }
        let mut rt = Runtime::new(Window { open, picked: Some(0) }, root, (480.0, 360.0), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn forms_quiet_select_is_a_named_borderless_combobox_with_a_value() {
        for t in both() {
            let rt = window(t, false);
            let trigger = info(&rt, "sort-trigger");
            assert_eq!((trigger.role, trigger.label.as_deref()), ("combobox", Some("Sort by")));
            assert_eq!(trigger.rect[3], 24.0);
            assert_eq!(trigger.border_color, None);
            assert_eq!(inside(&rt, "sort-trigger", "value").text.as_deref(), Some("Name"));
            let node = a11y(&rt, "sort-trigger").map(|n| n.to_string()).unwrap_or_default();
            assert!(node.contains("Name"), "the chosen label is its value: {node}");
            assert!(rt.elements().into_iter().all(|e| e.key.as_deref() != Some("sort-content")), "closed: no menu");
        }
    }

    #[test]
    fn forms_quiet_select_opens_its_menu_into_the_layer_and_picks_by_index() {
        let mut rt = window(both()[0], true);
        let menu = info(&rt, "sort-content");
        assert_eq!(menu.role, "listbox");
        assert_eq!(inside(&rt, "sort-content", "option2").label.as_deref(), Some("Size"));
        click(&mut rt, "option2");
        assert_eq!(rt.state.picked, Some(2));
        assert!(!rt.state.open);
    }

    #[test]
    fn forms_quiet_select_trigger_toggles_the_menu() {
        let mut rt = window(both()[0], false);
        click(&mut rt, "sort-trigger");
        assert!(rt.state.open);
    }
}
