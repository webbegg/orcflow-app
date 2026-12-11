//! ListDetailPage: a searchable list grouped by day beside the detail of what it selects (hex's
//! `list_detail`: Commands, Meetings and History share it).
//!
//! ```ignore
//! ListDetailPage::new("notes", &s.query)
//!     .today(today)
//!     .label("Notes")
//!     .items(s.notes.iter().map(|n| Item::new(n.id.clone(), n.day, &n.title).meta(&n.kind).time(&n.at)))
//!     .selected(s.open.as_deref())
//!     .on_edit(|s: &mut App| &mut s.query)
//!     .on_clear(|s: &mut App, _| s.query = TextEdit::new(""))
//!     .on_select(|s: &mut App, id, _| s.open = Some(id.to_owned()))
//!     .empty(EmptyState::new("notes-none", &icons::FILE_DOCUMENT, "No notes yet").build(t))
//!     .detail(
//!         Detail::new("note", DetailHeader::new("note-head", &open.title).meta(&open.when))
//!             .body(open_body)
//!             .facts(DescriptionList::new("note-facts").row("Length", "12 min"))
//!             .build::<App>(t),
//!     )
//!     .build::<App>(t)
//! ```
//!
//! The page is a [`MasterDetail`]: a list column with the search field pinned above the list,
//! a hairline, and the detail. State is the app's: the query's [`TextEdit`], the selected id and
//! what the detail shows.
//!
//! - **Search**: a [`SearchField`] on the app's `TextEdit` (`on_edit` says where it lives,
//!   `on_clear` what the × does), filling the column. Its name and placeholder are "Search".
//!   The query narrows the items by [`matches()`]: the trimmed query, case-folded (Unicode
//!   lowercase), found in the title or the meta; an empty query keeps every item.
//! - **Items**: each an [`Item`] (id, day, title; optional meta, time, note, icon), grouped by
//!   day, the newest day first, an item's order within a day as given ([`by_day`]). A day's
//!   [`GroupHeading`](sleipnir_ui::data::group_heading::GroupHeading) reads [`relative_day`]`(day, today).text()`; `today` is the app's (days
//!   since 1970-01-01 in its calendar; the page reads no clock). The rows are [`ListItem`]s in
//!   a [`SourceList`]: Tab enters at the selected row, the arrows move the selection, as the
//!   library's list does.
//! - **Selection**: the app's. `selected(Some(id))` marks that row; pressing a row (pointer
//!   down, Enter, Space or an arrow landing on it) runs `on_select(state, id, tx)`. Pressing
//!   the selected row runs nothing.
//! - **Detail**: the app's [`detail`](ListDetailPage::detail) element, shown while an id is
//!   `selected` and is one of the items (the selection stands when the query hides its row, as
//!   in a mail client; an id that is no item's shows nothing).
//!   [`Detail`] builds the usual one: a [`DetailHeader`] over the app's body and an optional
//!   [`DescriptionList`] of facts, in a scroller on the detail's gutters.
//! - **The empty cases are told apart**: with **no items** the list's place shows the app's
//!   [`empty`](ListDetailPage::empty) element (an `EmptyState`; nothing without one); with
//!   items but **none matching** the query it reads "No matches for “`<query>`”" (the trimmed
//!   query); with **nothing selected** (no id, an id that is no item's, or no detail given) the detail is one quiet
//!   centred line, "Nothing selected". The search field stays in the first two.
//! - **Accessibility**: the list is a `list` (named by [`label`](ListDetailPage::label), if
//!   given) of `listitem`s named by their titles and described by their meta, note and time;
//!   the detail is the window's `main` unless [`detail_label`](ListDetailPage::detail_label)
//!   makes it a `region`; the search field is a text input named "Search".
//!
//! Keyed `<key>` (the row holding the page); the library's `MasterDetail` parts `<key>-list`,
//! `-search`, `-list-scroll`, `-list-content`, `-empty`, `-rule` and `-detail`; ours `<key>-field`
//! (the search field's box), `-items` (the `SourceList`), `-heading-<day>` (day number),
//! `-no-match` and `-nothing` (with its text `-nothing-line`); an item `<key>-item-<id>` with its parts after it
//! (`<key>-item-<id>-title`). The app's ids stay behind `item-`, so none takes a block key; an id
//! given twice keeps its first item. As with every keyed part, an id ending in a part's name
//! (`a-title` beside `a`) can meet another item's part: keep ids plain.

use std::rc::Rc;

use rune::{Align, El, Icon, TextEdit, Tx, col};
use sleipnir_i18n::t;
use sleipnir_ui::data::description_list::DescriptionList;
use sleipnir_ui::data::group_heading::relative_day;
use sleipnir_ui::data::list_item::ListItem;
use sleipnir_ui::data::source_list::SourceList;
use sleipnir_ui::forms::search::SearchField;
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};
use sleipnir_ui::layout::master_detail::MasterDetail;
use sleipnir_ui::layout::scroll_area::ScrollArea;

use super::header::DetailHeader;
use crate::feed::whats_new::by_day;

/// The detail's inset on both sides, and above its first row and under its last.
const DETAIL_PX: f32 = SPACE.xl;
const DETAIL_PY: f32 = SPACE.lg;
/// Between the detail's header, body and facts.
const DETAIL_GAP: f32 = SPACE.lg;
/// The side room a centred line keeps clear of the pane's edges.
const LINE_PX: f32 = SPACE.lg;

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// One thing in the list: an id the app picks, the day it belongs to and its words.
pub struct Item {
    id: String,
    day: i64,
    title: String,
    meta: Option<String>,
    time: Option<String>,
    note: Option<String>,
    icon: Option<&'static Icon>,
}

impl Item {
    /// `Item::new("take-4", day, "Standup notes")`: `id` keys the row (unique in its list),
    /// `day` counts days since 1970-01-01 in the app's calendar.
    pub fn new(id: impl Into<String>, day: i64, title: impl Into<String>) -> Self {
        Self { id: id.into(), day, title: title.into(), meta: None, time: None, note: None, icon: None }
    }

    /// The line under the title: what the item is. Searched with the title.
    pub fn meta(mut self, meta: impl Into<String>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// The short value at the title line's end (a time of day, a duration).
    pub fn time(mut self, time: impl Into<String>) -> Self {
        self.time = Some(time.into());
        self
    }

    /// A muted line under the meta.
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// A faint glyph before the words.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// Whether `item` answers `query`: the query trimmed and case-folded (Unicode lowercase) is in
/// the title or the meta, folded likewise. An empty (or blank) query matches every item. Pure.
pub fn matches(item: &Item, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || item.title.to_lowercase().contains(&q) || item.meta.as_deref().is_some_and(|m| m.to_lowercase().contains(&q))
}

/// Gives a row its press, from the app's callback and the row's id.
type Wire = Box<dyn Fn(&str, ListItem) -> ListItem>;

/// `ListDetailPage::new("notes", &s.query).today(day).items(items).selected(id).build::<App>(t)`.
pub struct ListDetailPage {
    key: String,
    today: i64,
    label: Option<String>,
    query: String,
    search: SearchField,
    items: Vec<Item>,
    selected: Option<String>,
    select: Option<Wire>,
    empty: Option<El>,
    detail: Option<El>,
    detail_label: Option<String>,
}

impl ListDetailPage {
    /// The page keyed `key`, searching with the app's `query` field. Set [`today`](Self::today)
    /// before building: it starts at day 0 (1970-01-01).
    pub fn new(key: impl Into<String>, query: &TextEdit) -> Self {
        let name = t!("blocks.list.search");
        Self {
            key: key.into(),
            today: 0,
            label: None,
            query: query.text.clone(),
            search: SearchField::new(query).placeholder(name).label(name).width(None),
            items: Vec::new(),
            selected: None,
            select: None,
            empty: None,
            detail: None,
            detail_label: None,
        }
    }

    /// The day numbered `today` (days since 1970-01-01, in the app's calendar): what the day
    /// groups' headings are relative to.
    pub fn today(mut self, day: i64) -> Self {
        self.today = day;
        self
    }

    /// The list's accessible name.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Where the query's text lives in the app's state: typing, the caret and the selection
    /// edit it.
    pub fn on_edit<S: 'static>(mut self, f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self {
        self.search = self.search.on_edit(f);
        self
    }

    /// The search field's × pressed: empty the query.
    pub fn on_clear<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.search = self.search.on_clear(f);
        self
    }

    /// The next item, unless one with its id is already in.
    pub fn item(mut self, item: Item) -> Self {
        if self.items.iter().all(|i| i.id != item.id) {
            self.items.push(item);
        }
        self
    }

    pub fn items(self, items: impl IntoIterator<Item = Item>) -> Self {
        items.into_iter().fold(self, Self::item)
    }

    /// The id of the app's selected item, if any: its row is marked and Tab enters the list there.
    pub fn selected(mut self, id: Option<&str>) -> Self {
        self.selected = id.map(str::to_owned);
        self
    }

    /// What pressing a row runs, given its id: the app stores the choice.
    pub fn on_select<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        self.select = Some(Box::new(move |id: &str, item: ListItem| {
            let (f, id) = (Rc::clone(&f), id.to_owned());
            item.on_select(move |s: &mut S, tx: &mut Tx| f(s, &id, tx))
        }));
        self
    }

    /// What the list's place shows with no items at all (an `EmptyState`). Without it, nothing
    /// does.
    pub fn empty(mut self, empty: El) -> Self {
        self.empty = Some(empty);
        self
    }

    /// The detail of the selected item (see [`Detail`]); shown only while an id is
    /// [`selected`](Self::selected) and is one of the items.
    pub fn detail(mut self, detail: El) -> Self {
        self.detail = Some(detail);
        self
    }

    /// Reads the detail as a `region` named `label` instead of the window's `main`.
    pub fn detail_label(mut self, label: impl Into<String>) -> Self {
        self.detail_label = Some(label.into());
        self
    }

    /// `S` is the app's state, which the list's scroll view reports its size to.
    pub fn build<S: 'static>(self, t: Theme) -> El {
        let key = self.key;
        let field = col().key(part(&key, "field")).w_full().child(self.search.build(t));
        let mut page = MasterDetail::new(key.clone()).search(field);
        // The detail belongs to an item the list has, shown or hidden by the query.
        let chosen = self.selected.as_deref().is_some_and(|id| self.items.iter().any(|i| i.id == id));
        if self.items.is_empty() {
            if let Some(empty) = self.empty {
                page = page.empty(empty);
            }
        } else {
            let shown: Vec<_> = self.items.into_iter().filter(|i| matches(i, &self.query)).collect();
            if shown.is_empty() {
                page = page.empty(no_match(t, &key, self.query.trim()));
            } else {
                let mut list = SourceList::new(part(&key, "items"));
                if let Some(label) = self.label {
                    list = list.label(label);
                }
                let selected = self.selected.as_deref();
                for (day, items) in by_day(shown.into_iter().map(|i| (i.day, i))) {
                    list = list.group(format!("{key}-heading-{day}"), relative_day(day, self.today).text());
                    list = list.entries(items.into_iter().map(|item| row(&key, item, selected, self.select.as_ref())));
                }
                page = page.list(list.build(t));
            }
        }
        page = page.detail(match self.detail {
            Some(detail) if chosen => detail,
            _ => nothing_selected(t, &key),
        });
        if let Some(label) = self.detail_label {
            page = page.detail_label(label);
        }
        page.build::<S>(t)
    }
}

fn row(key: &str, item: Item, selected: Option<&str>, select: Option<&Wire>) -> ListItem {
    let mut row = ListItem::new(format!("{key}-item-{}", item.id), item.title).selected(selected == Some(item.id.as_str()));
    if let Some(meta) = item.meta {
        row = row.meta(meta);
    }
    if let Some(time) = item.time {
        row = row.time(time);
    }
    if let Some(note) = item.note {
        row = row.note(note);
    }
    if let Some(icon) = item.icon {
        row = row.icon(icon);
    }
    match select {
        Some(select) => select(&item.id, row),
        None => row,
    }
}

/// The list's place when items exist but the query hides them all.
fn no_match(t: Theme, key: &str, query: &str) -> El {
    t.typeset(TextRole::Description, t!("blocks.list.no_match", query = query)).key(part(key, "no-match")).wrap().align(Align::Center)
}

/// The detail when there is nothing to show: one quiet line, centred in the pane.
fn nothing_selected(t: Theme, key: &str) -> El {
    col()
        .key(part(key, "nothing"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(LINE_PX)
        .center()
        .child(t.typeset(TextRole::Description, t!("blocks.list.nothing_selected")).key(part(key, "nothing-line")).wrap().align(Align::Center))
}

/// `Detail::new("note", header).body(el).facts(list).build::<App>(t)`: the usual detail of a
/// [`ListDetailPage`]: a [`DetailHeader`], the app's body and an optional [`DescriptionList`] of
/// facts, `DETAIL_GAP` (16 pt) apart, in a scroller that fills the pane (its content inset
/// `DETAIL_PX` (24 pt) either side). Keyed `<key>` (the scroll) with the content `<key>-content`.
pub struct Detail {
    key: String,
    header: DetailHeader,
    body: Option<El>,
    facts: Option<DescriptionList>,
}

impl Detail {
    pub fn new(key: impl Into<String>, header: DetailHeader) -> Self {
        Self { key: key.into(), header, body: None, facts: None }
    }

    /// What the item holds: a paragraph, a transcript, a form. Wide as the pane.
    pub fn body(mut self, body: El) -> Self {
        self.body = Some(body);
        self
    }

    /// The item's facts, under the body. The app sets the list's `narrow` for a narrow pane.
    pub fn facts(mut self, facts: DescriptionList) -> Self {
        self.facts = Some(facts);
        self
    }

    /// `S` is the app's state, which the scroller reports its size to.
    pub fn build<S: 'static>(self, t: Theme) -> El {
        let content = col()
            .key(part(&self.key, "content"))
            .w_full()
            .px(DETAIL_PX)
            .py(DETAIL_PY)
            .gap(DETAIL_GAP)
            .child(self.header.build(t))
            .children(self.body)
            .children(self.facts.map(|f| f.build(t)));
        ScrollArea::new(self.key, content).build::<S>(t, col().w_full().grow(1.0).shrink().min_h(0.0))
    }
}

#[cfg(test)]
mod tests;
