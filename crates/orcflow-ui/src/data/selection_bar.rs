//! SelectionBar: what is selected in a list that selects several, and what to do with it (hex's
//! history selection card).
//!
//! ```ignore
//! SelectionBar::new("notes-selection", picked.len())
//!     .action(Button::new("Copy").build(t.k).key("notes-copy"))
//!     .action(Button::new("Delete").variant(ButtonVariant::Danger).build(t.k).key("notes-delete"))
//!     .on_clear(|s: &mut App, _| s.picked.clear())
//!     .build(t)
//! ```
//!
//! - **Look**: a bar filling its parent's width on `layer_02` (`RADIUS.md`, inset [`PX`] and [`PY`]): the count, "3
//!   selected" (`data.selected`, tabular so it doesn't jitter as it changes), at the start; the
//!   caller's action buttons, then a quiet **Clear** ("Clear selection", `data.clear`), at the end,
//!   [`SPACE.sm`](crate::foundations::SPACE) apart.
//! - **Named once**: a `toolbar` named by its count; the count text is out of the tree. Its
//!   buttons are one tab stop and the arrows rove between them.
//! - **Actions** are the caller's built, keyed buttons (the library's [`Button`]); what each does
//!   with the selection is the app's.
//! - **Clear** runs [`on_clear`](SelectionBar::on_clear): the app empties its selection. The
//!   button shows without it (a bar with nothing to clear to is the app's to hide).
//!
//! Keys: `<key>` is the bar; parts are `<key>-count`, `-actions` (what holds the caller's buttons)
//! and `-clear`. The selection is the app's; so is when the bar shows.

use rune::{El, Tx, row};

use crate::elements::{Button, ButtonVariant, ControlSize};
use crate::foundations::{RADIUS, SPACE, TextRole, Theme};

/// The bar's inset across.
pub const PX: f32 = SPACE.md;
/// The bar's inset above and below.
pub const PY: f32 = SPACE.sm;
/// Between the count, the actions and Clear, and between the actions.
const GAP: f32 = SPACE.sm;

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// `SelectionBar::new("notes-selection", 3).action(..).on_clear(..).build(t)`.
pub struct SelectionBar {
    key: String,
    count: usize,
    actions: Vec<El>,
    /// The Clear button's press, made at `build` over the app's state type.
    clear: Option<Box<dyn FnOnce(Button) -> Button>>,
}

impl SelectionBar {
    /// A bar keyed `key` over `count` selected rows.
    pub fn new(key: impl Into<String>, count: usize) -> Self {
        Self { key: key.into(), count, actions: Vec::new(), clear: None }
    }

    /// A button (or any control) for what to do with the selection; the caller keys it.
    pub fn action(mut self, action: El) -> Self {
        self.actions.push(action);
        self
    }

    /// Several actions, in order.
    pub fn actions(mut self, actions: impl IntoIterator<Item = El>) -> Self {
        self.actions.extend(actions);
        self
    }

    /// Clear pressed: `f` empties the app's selection.
    pub fn on_clear<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.clear = Some(Box::new(move |b: Button| b.on_press_tx(f)));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let count = orcflow_i18n::t!("data.selected", count = self.count);
        let mut clear = Button::new(orcflow_i18n::t!("data.clear")).variant(ButtonVariant::Ghost).control_size(ControlSize::Small);
        if let Some(press) = self.clear {
            clear = press(clear);
        }
        let mut bar = row()
            .key(key.clone())
            .role("toolbar")
            .label(count.clone())
            .w_full()
            .focus_group()
            .gap(GAP)
            .center_y()
            .px(PX)
            .py(PY)
            .radius(RADIUS.md)
            .fill(t.k.c.layer_02)
            .child(
                t.typeset(TextRole::Strong, count)
                    .font(t.tabular(t.font(TextRole::Strong)))
                    .key(part(&key, "count"))
                    .grow(1.0)
                    .shrink()
                    .truncate()
                    .a11y_hidden(),
            );
        if !self.actions.is_empty() {
            bar = bar.child(row().key(part(&key, "actions")).gap(GAP).center_y().children(self.actions));
        }
        bar.child(clear.build(t.k).key(part(&key, "clear")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, mount};
    use rune::{Key, KeyEvent, Mods, el};

    fn action(key: &'static str, label: &'static str) -> El {
        el().key(key).role("button").label(label).focusable(true).size(60.0, 28.0)
    }

    fn bar(t: Theme<'static>) -> El {
        SelectionBar::new("bar", 3)
            .action(action("copy", "Copy"))
            .action(action("delete", "Delete"))
            .on_clear(|s: &mut Mounted, _: &mut Tx| s.log.push("clear"))
            .build(t)
            .w(400.0)
    }

    fn one(t: Theme<'static>) -> El {
        SelectionBar::new("bar", 1).build(t).w(400.0)
    }

    #[test]
    fn data_selection_bar_reads_how_many_are_selected() {
        let rt = mount(both()[0], bar);
        assert_eq!(info(&rt, "bar-count").text.as_deref(), Some("3 selected"));
        let rt = mount(both()[0], one);
        assert_eq!(info(&rt, "bar-count").text.as_deref(), Some("1 selected"));
    }

    #[test]
    fn data_selection_bar_is_a_toolbar_named_by_its_count_once() {
        let rt = mount(both()[0], bar);
        let b = info(&rt, "bar");
        assert_eq!((b.role, b.label.as_deref()), ("toolbar", Some("3 selected")));
        let node = a11y(&rt, "bar").unwrap_or_default();
        assert_eq!(node["name"], "3 selected");
        assert_eq!(node.to_string().matches("3 selected").count(), 1, "the count is the name once: {node}");
        assert!(a11y(&rt, "bar-count").is_none());
    }

    #[test]
    fn data_selection_bar_count_then_actions_then_clear() {
        for t in both() {
            let rt = mount(t, bar);
            let (b, count, copy, delete, clear) =
                (info(&rt, "bar"), info(&rt, "bar-count"), info(&rt, "copy"), info(&rt, "delete"), info(&rt, "bar-clear"));
            assert_eq!((b.radius, b.fill, b.inset[0]), (RADIUS.md, t.k.c.layer_02, PX));
            assert_eq!(count.rect[0] - b.rect[0], PX, "the count starts on the inset");
            assert_eq!(count.text_color, Some(t.text()));
            assert!(count.rect[0] + count.rect[2] <= copy.rect[0]);
            assert!(copy.rect[0] < delete.rect[0] && delete.rect[0] + delete.rect[2] <= clear.rect[0], "the caller's order, then Clear");
            assert_eq!(delete.rect[0] - (copy.rect[0] + copy.rect[2]), GAP);
            assert_eq!(clear.rect[0] - (delete.rect[0] + delete.rect[2]), GAP);
            assert_eq!(clear.rect[0] + clear.rect[2] + PX, b.rect[0] + b.rect[2], "Clear ends on the inset");
            let mid = |r: [f32; 4]| r[1] + r[3] / 2.0;
            assert!((mid(count.rect) - mid(b.rect)).abs() <= 0.5 && (mid(clear.rect) - mid(b.rect)).abs() <= 0.5, "centred in the bar");
            assert_eq!(a11y(&rt, "bar-clear").unwrap_or_default()["name"], "Clear selection");
        }
    }

    #[test]
    fn data_selection_bar_clear_runs_the_callback() {
        let mut rt = mount(both()[0], bar);
        click(&mut rt, "bar-clear");
        assert_eq!(rt.state.log, ["clear"]);
    }

    #[test]
    fn data_selection_bar_without_actions_is_just_the_count_and_clear() {
        let rt = mount(both()[1], one);
        assert!(info(&rt, "bar-clear").rect[0] > info(&rt, "bar-count").rect[0] + info(&rt, "bar-count").rect[2]);
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("bar-actions")));
    }

    #[test]
    fn data_selection_bar_is_one_tab_stop_and_arrows_rove_its_buttons() {
        let mut rt = mount(both()[0], bar);
        let press = |rt: &mut rune::Runtime<Mounted>, key: Key| {
            rt.key(KeyEvent { key, mods: Mods::default() });
            rt.frame(0.0);
            rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)
        };
        assert_eq!(press(&mut rt, Key::Tab).as_deref(), Some("copy"));
        assert_eq!(press(&mut rt, Key::Right).as_deref(), Some("delete"));
        assert_eq!(press(&mut rt, Key::Right).as_deref(), Some("bar-clear"));
        assert_eq!(press(&mut rt, Key::Home).as_deref(), Some("copy"));
    }
}
