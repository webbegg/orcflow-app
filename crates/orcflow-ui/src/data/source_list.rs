//! SourceList: a list whose selection is the focus, as in a native sidebar (hex's `source_list`
//! and `source_item`).
//!
//! ```ignore
//! SourceList::new("notes").label("Notes")
//!     .group("notes-today", "Today")
//!     .entries(today.iter().map(|n| ListRow::new(format!("note-{}", n.id), &n.title)
//!         .selected(open == n.id).on_select(move |s: &mut App, _| s.open(n.id))))
//!     .group("notes-yesterday", "Yesterday")
//!     .entries(yesterday.iter().map(..))
//!     .build(t)
//! ```
//!
//! - **Entries**: [`ListRow`], [`ListItem`], or any [`El`] the caller has built (keyed, focusable,
//!   named, with `focus_selected` on the selected one), in order, [`ROWS_GAP`] apart. A
//!   [`GroupHeading`] may stand between them: `.group(key, label)` adds one (the first close
//!   under the top), so rows fall under day groups (`relative_day(..).text()`) or any other.
//!   Headings are text: focus skips them.
//! - **One tab stop**: the list is a `focus_group` that follows focus. Tab enters at the selected
//!   row (the first when none is selected) and the next Tab leaves the list; Up and Down move
//!   focus to the next row and **select it** (the row's press runs), stopping at the ends, as
//!   NSTableView does; Home and End jump to the first and last row; typing a row's title
//!   selects the row it begins. Enter and Space press the focused row. A selection the app
//!   changes from outside takes the focus with it.
//! - **Roles**: a `list` of `listitem`s; `.listbox(true)` makes it a `listbox` of `option`s (the
//!   rows then say `.option(true)`). `.label(..)` names it.
//! - **Rows only**: arrows rove over every focusable descendant, so a control inside a row would
//!   be a stop between rows. A [`ListItem`]'s hover actions are made no tab stop for this; give
//!   the same actions elsewhere for the keyboard (a menu, the detail beside the list).
//!
//! The selection is the app's: each row says whether it is selected and reports its press.
//! Key: `<key>` is the list.

use rune::{El, col};

use super::group_heading::GroupHeading;
use super::list_item::ListItem;
use super::list_row::ListRow;
use crate::foundations::{SPACE, Theme};

/// Between the rows (and a heading and its first row's own inset).
pub const ROWS_GAP: f32 = SPACE.xxs;

/// What a [`SourceList`] holds: a row it builds, one built already, or a group heading.
pub enum ListEntry {
    Row(ListRow),
    Item(ListItem),
    Built(El),
    Heading(GroupHeading),
}

impl From<ListRow> for ListEntry {
    fn from(row: ListRow) -> Self {
        ListEntry::Row(row)
    }
}

impl From<ListItem> for ListEntry {
    fn from(item: ListItem) -> Self {
        ListEntry::Item(item)
    }
}

impl From<El> for ListEntry {
    fn from(row: El) -> Self {
        ListEntry::Built(row)
    }
}

impl From<GroupHeading> for ListEntry {
    fn from(heading: GroupHeading) -> Self {
        ListEntry::Heading(heading)
    }
}

/// `SourceList::new("notes").label("Notes").entries(rows).build(t)`.
pub struct SourceList {
    key: String,
    label: Option<String>,
    listbox: bool,
    entries: Vec<ListEntry>,
}

impl SourceList {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), label: None, listbox: false, entries: Vec::new() }
    }

    /// The list's name.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// A `listbox` of `option`s instead of a `list` of `listitem`s: its rows say `.option(true)`.
    pub fn listbox(mut self, on: bool) -> Self {
        self.listbox = on;
        self
    }

    /// The next row, or heading.
    pub fn entry(mut self, entry: impl Into<ListEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    /// Several rows, in order.
    pub fn entries<E: Into<ListEntry>>(mut self, entries: impl IntoIterator<Item = E>) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }

    /// A [`GroupHeading`] keyed `key` before the rows that follow; the first of the list sits
    /// close under its top.
    pub fn group(mut self, key: impl Into<String>, label: impl Into<String>) -> Self {
        let first = self.entries.is_empty();
        self.entries.push(ListEntry::Heading(GroupHeading::new(key, label).first(first)));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let mut list = col().key(self.key).role(if self.listbox { "listbox" } else { "list" }).focus_group().focus_follows().gap(ROWS_GAP).children(
            self.entries.into_iter().map(|entry| match entry {
                ListEntry::Row(row) => row.build(t),
                ListEntry::Item(item) => item.build(t),
                ListEntry::Built(row) => row,
                ListEntry::Heading(heading) => heading.build(t),
            }),
        );
        if let Some(label) = self.label {
            list = list.label(label);
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info};
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, Tx, el};

    struct Demo {
        t: Theme<'static>,
        selected: usize,
        log: Vec<usize>,
        grouped: bool,
        items: bool,
    }

    /// Longer than the type-ahead's buffer lasts.
    const TYPE_PAUSE: f64 = 5.0;
    const TITLES: [&str; 6] = ["Apple", "Banana", "Cherry", "Damson", "Elder", "Fig"];

    fn pick(i: usize) -> impl Fn(&mut Demo, &mut Tx) {
        move |s: &mut Demo, _: &mut Tx| {
            s.selected = i;
            s.log.push(i);
        }
    }

    fn root(s: &Demo, _: &mut Cx<Demo>) -> El {
        let mut list = SourceList::new("list").label("Fruit");
        for (i, title) in TITLES.iter().enumerate() {
            if s.grouped && (i == 0 || i == 3) {
                list = list.group(if i == 0 { "g-today" } else { "g-yesterday" }, if i == 0 { "Today" } else { "Yesterday" });
            }
            list = if s.items {
                let more = el().key(format!("a{i}")).role("button").label("More").focusable(true).size(20.0, 20.0);
                list.entry(
                    ListItem::new(format!("r{i}"), *title).meta("fresh").time("9:41").action(more).selected(s.selected == i).on_select(pick(i)),
                )
            } else {
                list.entry(ListRow::new(format!("r{i}"), *title).selected(s.selected == i).on_select(pick(i)))
            };
        }
        let after = el().key("after").size(28.0, 28.0).role("button").label("After").focusable(true);
        el().key("window").w_full().h_full().child(col().child(list.build(s.t).w(240.0)).child(after))
    }

    fn demo(t: Theme<'static>) -> Runtime<Demo> {
        demo_with(t, false, false)
    }

    fn demo_with(t: Theme<'static>, grouped: bool, items: bool) -> Runtime<Demo> {
        let mut rt = Runtime::new(Demo { t, selected: 2, log: Vec::new(), grouped, items }, root, (480.0, 480.0), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt
    }

    fn key(rt: &mut Runtime<Demo>, key: Key, shift: bool) {
        rt.key(KeyEvent { key, mods: Mods { shift, ..Mods::default() } });
        rt.frame(0.0);
    }

    fn typed(rt: &mut Runtime<Demo>, s: &str) {
        key(rt, Key::Text(s.into()), false);
    }

    fn focused(rt: &Runtime<Demo>) -> Option<String> {
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)
    }

    #[test]
    fn data_source_list_is_a_named_list_of_listitems() {
        let rt = demo(both()[0]);
        let list = info(&rt, "list");
        assert_eq!(list.role, "list");
        assert_eq!(a11y(&rt, "list").unwrap_or_default()["name"], "Fruit");
        assert_eq!(info(&rt, "r0").role, "listitem");
        let rt = demo_with(both()[0], true, false);
        assert!(info(&rt, "r0").rect[1] > info(&rt, "g-today").rect[1] + info(&rt, "g-today").rect[3] - 1.0, "rows come under their heading");
    }

    #[test]
    fn data_source_list_listbox_reads_as_a_listbox() {
        let rt = crate::elements::testing::mount(both()[0], |t| {
            SourceList::new("list").listbox(true).entry(ListRow::new("a", "Apple").option(true)).build(t).w(240.0)
        });
        assert_eq!((info(&rt, "list").role, info(&rt, "a").role), ("listbox", "option"));
    }

    #[test]
    fn data_source_list_is_one_tab_stop_entering_at_the_selection() {
        let mut rt = demo(both()[0]);
        key(&mut rt, Key::Tab, false);
        assert_eq!(focused(&rt).as_deref(), Some("r2"), "Tab lands on the selected row");
        assert!(rt.state.log.is_empty(), "landing selects nothing");
        key(&mut rt, Key::Tab, false);
        assert_eq!(focused(&rt).as_deref(), Some("after"), "one stop: Tab leaves the whole list");
        key(&mut rt, Key::Tab, true);
        assert_eq!(focused(&rt).as_deref(), Some("r2"), "and Shift+Tab comes back to the selection");
    }

    #[test]
    fn data_source_list_a_selection_made_from_outside_takes_the_focus_with_it() {
        let mut rt = demo(both()[0]);
        key(&mut rt, Key::Tab, false);
        rt.update(|s, _| s.selected = 4);
        rt.frame(0.0);
        assert_eq!(focused(&rt).as_deref(), Some("r4"));
        key(&mut rt, Key::Tab, false);
        key(&mut rt, Key::Tab, true);
        assert_eq!(focused(&rt).as_deref(), Some("r4"), "and Tab enters there");
    }

    #[test]
    fn data_source_list_arrows_home_and_end_move_and_select() {
        let mut rt = demo(both()[0]);
        key(&mut rt, Key::Tab, false);
        key(&mut rt, Key::Down, false);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r3"), 3));
        key(&mut rt, Key::Up, false);
        key(&mut rt, Key::Up, false);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r1"), 1));
        key(&mut rt, Key::End, false);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r5"), 5));
        key(&mut rt, Key::Down, false);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r5"), 5), "it stops at the end");
        key(&mut rt, Key::Home, false);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r0"), 0));
        key(&mut rt, Key::Up, false);
        assert_eq!(focused(&rt).as_deref(), Some("r0"), "and at the start");
        assert_eq!(rt.state.log, [3, 2, 1, 5, 0], "a press on the row that is selected already runs nothing");
        // Left and Right are not a list's keys.
        key(&mut rt, Key::Right, false);
        assert_eq!(focused(&rt).as_deref(), Some("r0"));
    }

    #[test]
    fn data_source_list_typing_a_title_selects_the_row_it_begins() {
        let mut rt = demo(both()[0]);
        key(&mut rt, Key::Tab, false);
        typed(&mut rt, "d");
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r3"), 3), "{:?}", rt.state.log);
        // Letters typed together make one word; a pause starts another.
        rt.frame(TYPE_PAUSE);
        typed(&mut rt, "f");
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r5"), 5));
    }

    #[test]
    fn data_source_list_headings_are_not_stops_and_arrows_cross_groups() {
        let mut rt = demo_with(both()[0], true, false);
        for (key_, level) in [("g-today", Some(3)), ("g-yesterday", Some(3))] {
            let h = info(&rt, key_);
            assert_eq!((h.role, h.level, h.focusable), ("heading", level, false));
        }
        assert!(info(&rt, "g-today").rect[1] < info(&rt, "g-yesterday").rect[1]);
        assert!(info(&rt, "g-yesterday").rect[1] > info(&rt, "r2").rect[1], "the second group follows the third row");
        assert!(info(&rt, "g-yesterday").rect[1] + info(&rt, "g-yesterday").rect[3] <= info(&rt, "r3").rect[1] + 0.01);
        key(&mut rt, Key::Tab, false);
        assert_eq!(focused(&rt).as_deref(), Some("r2"));
        key(&mut rt, Key::Down, false);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r3"), 3), "from the last of a group into the next");
    }

    #[test]
    fn data_source_list_holds_list_items_and_built_rows_too() {
        let mut rt = demo_with(both()[0], false, true);
        key(&mut rt, Key::Tab, false);
        key(&mut rt, Key::Down, false);
        assert_eq!((focused(&rt).as_deref(), rt.state.selected), (Some("r3"), 3), "the rows' own buttons are not between them");
        let built = crate::elements::testing::mount(both()[0], |t| {
            let own = el().key("own").role("listitem").label("Own").focusable(true).size(100.0, 28.0);
            SourceList::new("list").entry(own).entry(ListRow::new("a", "Apple")).build(t).w(240.0)
        });
        assert_eq!(info(&built, "own").rect[1] + 28.0 + ROWS_GAP, info(&built, "a").rect[1], "rows sit ROWS_GAP apart");
    }
}
