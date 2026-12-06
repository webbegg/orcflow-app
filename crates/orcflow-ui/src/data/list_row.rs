//! ListRow: a list's row, its title and trailing over its meta (hex's `list_row`).
//!
//! ```ignore
//! ListRow::new("note-4", "Morning notes").meta("12 words · Mail").trailing_text("9:41")
//!     .selected(open == 4).on_select(|s: &mut App, _| s.open(4)).build(t)
//! ```
//!
//! - **Look**: the title ([`TextRole::Strong`]) and an optional trailing on the first line, the
//!   optional meta ([`TextRole::Meta`], muted) under it. The row is inset [`PX`] across and
//!   [`SPACE.sm`](crate::foundations::SPACE) down, on `RADIUS.md`; at rest it is clear, under the
//!   pointer it takes the kit's `hover` and selected it takes `layer_02`.
//! - **Trailing**: `.trailing_text("9:41")` is a faint text at the first line's end;
//!   `.trailing(el)` is any element there (a status pill, a play button) and is the caller's to
//!   key and name.
//! - **Check column**: `.checked(on)` puts a 16 pt checkbox-like mark before the lines, ticked
//!   when `on`, for a list that selects several rows. The row is then read as checked, and a press
//!   is the app's to turn into a toggle. The mark is drawing only.
//! - **Named once**: the row is a `listitem` (or an `option` with `.option(true)`, for a
//!   `listbox`) named by its title and described by its meta and trailing text; the texts, and the
//!   mark, are out of the accessibility tree.
//! - **Selecting** happens on pointer down, instantly ([`Tx::instant`]), as
//!   [`NavItem`](crate::navigation::nav_item::NavItem) does; Enter and Space on the focused row
//!   press it too. A press on the row that is `.selected(true)` already runs nothing (the arrows
//!   at a source list's end press the row they stay on); a row with a check column always runs it,
//!   for it toggles. The row is a tab stop and shows the library's ring inside its edge. In a
//!   [`SourceList`](super::source_list::SourceList) the selected row is the one Tab enters at.
//!
//! Keys: `<key>` is the row; parts are `<key>-check`, `-lines`, `-top`, `-title`, `-trailing`
//! (text) and `-meta`. The selection and what is checked belong to the app.

use rune::{Color, El, Tx, col, el, icon, row};

use crate::focus::FocusExt;
use crate::foundations::{METRICS, RADIUS, SPACE, TextRole, Theme};
use crate::icons;

/// A row's text inset across: hex's list rows (`LIST_ROW_PX`), a step in from the 12 pt a list
/// column keeps clear of its edges so the text sits on the page's rail.
pub const PX: f32 = 10.0;
/// A row's inset above and below its lines.
pub(super) const PY: f32 = SPACE.sm;
/// Between the title's line and the meta's.
pub(super) const LINES_GAP: f32 = SPACE.xxs;
/// Between the check, the lines, and the title and its trailing.
pub(super) const GAP: f32 = SPACE.sm;
/// The check's box: the metrics' icon.
const CHECK: f32 = METRICS.icon;
/// The tick inside the box.
const TICK: f32 = 14.0;
/// The box's edge.
const CHECK_EDGE: f32 = 1.0;

pub(super) fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// What a row does when pressed, made at `build` over the app's state type; `true` when the row
/// is the selected one of a list that selects one.
pub(super) type Press = Box<dyn FnOnce(El, bool) -> El>;

/// A press that selects: on pointer down, at once; also Enter and Space on the focused row. A
/// press on the row that is selected already (`settled`) runs nothing: the arrows at a list's
/// end press the row they stay on, and a click on it has nothing to choose.
pub(super) fn select_on_press<S: 'static>(f: impl Fn(&mut S, &mut Tx) + 'static) -> Press {
    Box::new(move |row: El, settled: bool| {
        row.press_on_down().press_on_return().on_press_tx(move |s: &mut S, tx: &mut Tx| {
            if !settled {
                tx.instant();
                f(s, tx)
            }
        })
    })
}

/// A row's box: its inset, corners, fills and focus, whichever lines it holds.
pub(super) fn surface(t: Theme, item: El, selected: bool) -> El {
    let c = &t.k.c;
    item.focusable(true)
        .focus_selected(selected)
        .focus_inset(t.p)
        .px(PX)
        .py(PY)
        .radius(RADIUS.md)
        .fill(if selected { c.layer_02 } else { Color::TRANSPARENT })
        .hover(c.hover)
}

/// `ListRow::new("note-4", "Morning notes").meta("…").selected(true).on_select(..).build(t)`.
pub struct ListRow {
    key: String,
    title: String,
    meta: Option<String>,
    trailing_text: Option<String>,
    trailing: Option<El>,
    selected: bool,
    checked: Option<bool>,
    option: bool,
    select: Option<Press>,
}

impl ListRow {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            meta: None,
            trailing_text: None,
            trailing: None,
            selected: false,
            checked: None,
            option: false,
            select: None,
        }
    }

    /// A muted line under the title; it describes the row.
    pub fn meta(mut self, meta: impl Into<String>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// A faint text at the title line's end (a time, a count); it describes the row too.
    pub fn trailing_text(mut self, text: impl Into<String>) -> Self {
        self.trailing_text = Some(text.into());
        self
    }

    /// Any element at the title line's end: the caller keys it, and names it if it is a control.
    pub fn trailing(mut self, e: El) -> Self {
        self.trailing = Some(e);
        self
    }

    /// Whether this is the app's selected row: the one Tab enters a source list at.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// A check column before the lines, ticked when `on`: the row of a list that selects several.
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }

    /// Reads the row as an `option` (of a `listbox`) instead of a `listitem` (of a `list`).
    pub fn option(mut self, on: bool) -> Self {
        self.option = on;
        self
    }

    /// The row pressed (pointer down, Enter or Space): `f` stores the choice in the app's state.
    pub fn on_select<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.select = Some(select_on_press(f));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let described =
            [self.meta.as_deref(), self.trailing_text.as_deref()].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");

        let mut top = row()
            .key(part(&key, "top"))
            .gap(GAP)
            .center_y()
            .child(t.typeset(TextRole::Strong, self.title.clone()).key(part(&key, "title")).grow(1.0).shrink().truncate().a11y_hidden());
        if let Some(text) = self.trailing_text {
            top = top.child(t.typeset(TextRole::Meta, text).key(part(&key, "trailing")).a11y_hidden());
        }
        if let Some(e) = self.trailing {
            top = top.child(e);
        }
        let mut lines = col().key(part(&key, "lines")).gap(LINES_GAP).grow(1.0).shrink().min_w(0.0).child(top);
        if let Some(meta) = self.meta {
            lines = lines.child(t.typeset(TextRole::Meta, meta).color(t.muted()).key(part(&key, "meta")).truncate().a11y_hidden());
        }

        let mut item = row().key(key.clone()).role(if self.option { "option" } else { "listitem" }).label(self.title).gap(GAP).center_y();
        if !described.is_empty() {
            item = item.description(described);
        }
        if let Some(on) = self.checked {
            item = item.checked(on).child(check_mark(t, &key, on));
        }
        let item = surface(t, item.child(lines), self.selected);
        match self.select {
            // A row with a check column toggles: every press counts.
            Some(select) => select(item, self.selected && self.checked.is_none()),
            None => item,
        }
    }
}

/// The check column's mark: a box, filled in the accent with a tick when `on`.
fn check_mark(t: Theme, key: &str, on: bool) -> El {
    let c = &t.k.c;
    let (fill, edge) = if on { (c.bg_accent, c.bg_accent) } else { (Color::TRANSPARENT, c.border_strong) };
    el().key(part(key, "check"))
        .size(CHECK, CHECK)
        .radius(RADIUS.sm)
        .center()
        .fill(fill)
        .border(CHECK_EDGE, edge)
        .a11y_hidden()
        .child(icon(&icons::CHECK_SMALL, TICK).color(c.text_contrast).opacity(if on { 1.0 } else { 0.0 }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, info, mount, states};
    use rune::{Color, Key, KeyEvent, Mods};

    fn plain(t: Theme<'static>) -> El {
        ListRow::new("r", "Morning notes").meta("12 words · Mail").trailing_text("9:41").build(t).w(240.0)
    }

    fn chosen(t: Theme<'static>) -> El {
        ListRow::new("r", "Morning notes").meta("12 words").selected(true).build(t).w(240.0)
    }

    fn ticked(t: Theme<'static>) -> El {
        ListRow::new("r", "Morning notes").meta("12 words").checked(true).build(t).w(240.0)
    }

    fn unticked(t: Theme<'static>) -> El {
        ListRow::new("r", "Morning notes").meta("12 words").checked(false).build(t).w(240.0)
    }

    fn pressable(t: Theme<'static>) -> El {
        ListRow::new("r", "Morning notes").on_select(|s: &mut Mounted, _: &mut Tx| s.log.push("select")).build(t).w(240.0)
    }

    #[test]
    fn data_list_row_is_a_listitem_named_by_its_title_once() {
        let rt = mount(both()[0], plain);
        let r = info(&rt, "r");
        assert_eq!((r.role, r.label.as_deref(), r.description.as_deref()), ("listitem", Some("Morning notes"), Some("12 words · Mail · 9:41")));
        let node = a11y(&rt, "r").unwrap_or_default();
        assert_eq!(node["name"], "Morning notes");
        assert_eq!(node.to_string().matches("Morning notes").count(), 1, "the title is the name once: {node}");
        for part in ["title", "meta", "trailing"] {
            assert!(a11y(&rt, &format!("r-{part}")).is_none(), "{part} is out of the tree");
        }
    }

    #[test]
    fn data_list_row_may_be_read_as_an_option() {
        let rt = mount(both()[0], |t| ListRow::new("r", "Morning notes").option(true).build(t).w(240.0));
        assert_eq!(info(&rt, "r").role, "option");
    }

    #[test]
    fn data_list_row_title_and_trailing_sit_over_the_meta() {
        for t in both() {
            let rt = mount(t, plain);
            let (r, title, trailing, meta) = (info(&rt, "r"), info(&rt, "r-title"), info(&rt, "r-trailing"), info(&rt, "r-meta"));
            assert_eq!((r.radius, r.inset[0]), (RADIUS.md, PX));
            assert_eq!(title.rect[0] - r.rect[0], PX, "the title starts a row's inset in");
            assert_eq!(title.rect[1] - r.rect[1], PY);
            assert_eq!(trailing.rect[0] + trailing.rect[2] + PX, r.rect[0] + r.rect[2], "the trailing ends on the inset");
            assert!(title.rect[0] + title.rect[2] <= trailing.rect[0]);
            assert_eq!(meta.rect[1] - (title.rect[1] + title.rect[3]), LINES_GAP);
            assert_eq!(meta.rect[0], title.rect[0]);
            assert_eq!(title.text.as_deref(), Some("Morning notes"));
            assert_eq!((title.text_color, meta.text_color, trailing.text_color), (Some(t.text()), Some(t.muted()), Some(t.faint())));
            assert!(title.truncate && meta.truncate);
        }
    }

    #[test]
    fn data_list_row_trailing_may_be_any_element() {
        let rt = mount(both()[0], |t| ListRow::new("r", "Morning notes").trailing(el().key("badge").size(20.0, 12.0)).build(t).w(240.0));
        let (r, b, title) = (info(&rt, "r"), info(&rt, "badge"), info(&rt, "r-title"));
        assert_eq!(b.rect[0] + b.rect[2] + PX, r.rect[0] + r.rect[2]);
        assert!(title.rect[0] + title.rect[2] <= b.rect[0]);
    }

    #[test]
    fn data_list_row_selected_takes_layer_02_and_hover_fades_in() {
        for t in both() {
            let rt = mount(t, plain);
            assert_eq!(info(&rt, "r").fill, Color::TRANSPARENT);
            let rt = mount(t, chosen);
            assert_eq!(info(&rt, "r").fill, t.k.c.layer_02);
            assert!(info(&rt, "r").item_selected);
        }
        let mut rt = mount(both()[0], plain);
        assert_eq!(info(&rt, "r").hover, 0.0);
        let r = info(&rt, "r").rect;
        rt.pointer_move(r[0] + 20.0, r[1] + 10.0);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        assert!(info(&rt, "r").hover > 0.0, "the pointer lights the row");
    }

    #[test]
    fn data_list_row_pointer_down_selects_without_waiting_for_release() {
        let mut rt = mount(both()[0], pressable);
        let r = info(&rt, "r").rect;
        rt.pointer_down(r[0] + 4.0, r[1] + 4.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["select"]);
        rt.pointer_up(r[0] + 4.0, r[1] + 4.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["select"], "the release runs nothing more");
    }

    #[test]
    fn data_list_row_enter_and_space_on_the_focused_row_select() {
        let mut rt = mount(both()[0], pressable);
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(0.0);
        assert!(info(&rt, "r").focused && info(&rt, "r").focusable);
        for key in [Key::Enter, Key::Text(" ".into())] {
            rt.key(KeyEvent { key, mods: Mods::default() });
            rt.frame(0.0);
        }
        assert_eq!(rt.state.log, ["select", "select"]);
    }

    #[test]
    fn data_list_row_check_column_shows_whether_it_is_checked() {
        for t in both() {
            let rt = mount(t, ticked);
            let (r, check, title) = (info(&rt, "r"), info(&rt, "r-check"), info(&rt, "r-title"));
            assert_eq!((check.rect[2], check.rect[3]), (CHECK, CHECK));
            assert_eq!(check.fill, t.k.c.bg_accent, "ticked: the accent");
            assert_eq!(check.rect[0] - r.rect[0], PX);
            assert_eq!(title.rect[0], check.rect[0] + CHECK + GAP, "the lines follow the check by a gap");
            assert_eq!(states(&rt, "r"), r#"["checked"]"#, "read as checked");
            assert!(a11y(&rt, "r-check").is_none(), "the mark is drawing only");

            let rt = mount(t, unticked);
            assert_eq!(info(&rt, "r-check").fill, Color::TRANSPARENT, "unticked: an empty box");
            assert_eq!(states(&rt, "r"), r#"["unchecked"]"#, "read as not checked");
        }
    }

    #[test]
    fn data_list_row_a_press_on_the_selected_row_runs_nothing_but_a_checked_row_always_toggles() {
        let mut rt = mount(both()[0], |t| {
            ListRow::new("r", "Morning notes").selected(true).on_select(|s: &mut Mounted, _: &mut Tx| s.log.push("select")).build(t).w(240.0)
        });
        let r = info(&rt, "r").rect;
        rt.pointer_down(r[0] + 4.0, r[1] + 4.0);
        rt.frame(0.0);
        assert!(rt.state.log.is_empty(), "the row is selected already");
        let mut rt = mount(both()[0], |t| {
            ListRow::new("r", "Morning notes")
                .selected(true)
                .checked(true)
                .on_select(|s: &mut Mounted, _: &mut Tx| s.log.push("toggle"))
                .build(t)
                .w(240.0)
        });
        rt.pointer_down(r[0] + 4.0, r[1] + 4.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["toggle"]);
    }

    #[test]
    fn data_list_row_without_checked_has_no_check_column() {
        let rt = mount(both()[0], plain);
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("r-check")));
        assert_eq!(info(&rt, "r-title").rect[0] - info(&rt, "r").rect[0], PX);
    }
}
