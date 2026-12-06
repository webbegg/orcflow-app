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
//!   [`GroupHeading`](orcflow_ui::data::group_heading::GroupHeading) reads [`relative_day`]`(day, today).text()`; `today` is the app's (days
//!   since 1970-01-01 in its calendar; the page reads no clock). The rows are [`ListItem`]s in
//!   a [`SourceList`]: Tab enters at the selected row, the arrows move the selection, as the
//!   library's list does.
//! - **Selection**: the app's. `selected(Some(id))` marks that row; pressing a row (pointer
//!   down, Enter, Space or an arrow landing on it) runs `on_select(state, id, tx)`. Pressing
//!   the selected row runs nothing.
//! - **Detail**: the app's [`detail`](ListDetailPage::detail) element, shown while an id is
//!   `selected` (the selection stands when the query hides its row, as in a mail client).
//!   [`Detail`] builds the usual one: a [`DetailHeader`] over the app's body and an optional
//!   [`DescriptionList`] of facts, in a scroller on the detail's gutters.
//! - **The empty cases are told apart**: with **no items** the list's place shows the app's
//!   [`empty`](ListDetailPage::empty) element (an `EmptyState`; nothing without one); with
//!   items but **none matching** the query it reads "No matches for “`<query>`”" (the trimmed
//!   query); with **nothing selected** (no id, or no detail given) the detail is one quiet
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

use orcflow_i18n::t;
use orcflow_ui::data::description_list::DescriptionList;
use orcflow_ui::data::group_heading::relative_day;
use orcflow_ui::data::list_item::ListItem;
use orcflow_ui::data::source_list::SourceList;
use orcflow_ui::forms::search::SearchField;
use orcflow_ui::foundations::{SPACE, TextRole, Theme};
use orcflow_ui::layout::master_detail::MasterDetail;
use orcflow_ui::layout::scroll_area::ScrollArea;
use rune::{Align, El, Icon, TextEdit, Tx, col};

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
    /// [`selected`](Self::selected).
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
        page = page.detail(match (self.selected, self.detail) {
            (Some(_), Some(detail)) => detail,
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
mod tests {
    use super::*;
    use orcflow_ui::elements::testing::{a11y, both, click, info, inside};
    use orcflow_ui::icons;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, el};

    /// 2026-12-06, a Sunday.
    const TODAY: i64 = 20_793;
    const W: f32 = 720.0;
    const H: f32 = 460.0;
    const TALL: &str = "A paragraph of the note, which goes on long enough to wrap onto several lines in the detail pane.";

    /// The page's app: its query, its selection, and what it was asked to show.
    struct Demo {
        t: Theme<'static>,
        query: TextEdit,
        selected: Option<String>,
        items: bool,
        empty: bool,
        tall: bool,
        log: Vec<String>,
    }

    fn items() -> Vec<Item> {
        // Out of order on purpose: the page sorts the days and keeps each day's own order.
        vec![
            Item::new("c", TODAY - 1, "Design critique").meta("Studio").time("16:30").note("Moved to Friday"),
            Item::new("a", TODAY, "Standup notes").meta("Team sync").time("9:41").icon(&icons::FILE_DOCUMENT),
            Item::new("e", TODAY - 400, "Launch plan").meta("Archive").time("10:00"),
            Item::new("b", TODAY, "Budget review").meta("Finance").time("8:15"),
            Item::new("d", TODAY - 2, "Retro").time("11:00"),
        ]
    }

    fn root(s: &Demo, _: &mut Cx<Demo>) -> El {
        let mut page = ListDetailPage::new("n", &s.query)
            .today(TODAY)
            .label("Notes")
            .items(if s.items { items() } else { Vec::new() })
            .selected(s.selected.as_deref())
            .on_edit(|s: &mut Demo| &mut s.query)
            .on_clear(|s: &mut Demo, _: &mut Tx| s.query = TextEdit::new(""))
            .on_select(|s: &mut Demo, id: &str, _: &mut Tx| {
                s.selected = Some(id.to_owned());
                s.log.push(format!("select {id}"));
            });
        if s.empty {
            page = page.empty(el().key("none").size(40.0, 40.0));
        }
        if let Some(id) = &s.selected {
            let mut body = col().key("body").w_full().child(s.t.typeset(TextRole::Body, TALL).key("body-text").wrap());
            if s.tall {
                body = body.child(el().key("body-tall").w_full().h(900.0));
            }
            let detail = Detail::new("d", DetailHeader::new("d-head", id.to_uppercase()).meta("Today"))
                .body(body)
                .facts(DescriptionList::new("d-facts").row("Length", "12 min").row("Kind", "Notes"))
                .build::<Demo>(s.t);
            page = page.detail(detail);
        }
        el().key("window").w_full().h_full().child(col().key("box").w(W).h(H).child(page.build::<Demo>(s.t)))
    }

    fn app(t: Theme<'static>, query: &str, selected: Option<&str>) -> Runtime<Demo> {
        let s =
            Demo { t, query: TextEdit::new(query), selected: selected.map(str::to_owned), items: true, empty: false, tall: false, log: Vec::new() };
        mounted(s)
    }

    fn mounted(s: Demo) -> Runtime<Demo> {
        let dark = s.t.dark();
        let mut rt = Runtime::new(s, root, (W + 80.0, H + 80.0), Env::new(dark, 2.0));
        for _ in 0..4 {
            rt.frame(1.0 / 60.0);
        }
        rt
    }

    fn present(rt: &Runtime<Demo>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
    }

    fn y(rt: &Runtime<Demo>, key: &str) -> f32 {
        info(rt, key).rect[1]
    }

    fn item(id: &str, title: &str, meta: Option<&str>) -> Item {
        let item = Item::new(id, 0, title);
        match meta {
            Some(m) => item.meta(m),
            None => item,
        }
    }

    #[test]
    fn blocks_list_detail_matches_folds_case_trims_and_looks_in_title_and_meta() {
        let note = item("a", "Standup Notes", Some("Team Sync"));
        let bare = item("b", "Retro", None);
        let cases = [
            (&note, "", true),
            (&note, "   ", true),
            (&note, "stand", true),
            (&note, "  STANDUP notes ", true),
            (&note, "sync", true),
            (&note, "team", true),
            (&note, "up no", true),
            (&note, "notes team", false),
            (&note, "retro", false),
            (&bare, "retro", true),
            (&bare, "sync", false),
            (&bare, "ré", false),
            (&item("c", "Élan", None), "élan", true),
            (&item("c", "Élan", None), "ÉLAN", true),
        ];
        for (item, query, want) in cases {
            assert_eq!(matches(item, query), want, "{} / {:?} for {query:?}", item.title, item.meta);
        }
    }

    #[test]
    fn blocks_list_detail_groups_by_day_newest_first_under_relative_day_headings() {
        for t in both() {
            let rt = app(t, "", None);
            let days = [TODAY, TODAY - 1, TODAY - 2, TODAY - 400];
            let names: Vec<_> = days
                .iter()
                .map(|d| {
                    let node = a11y(&rt, &format!("n-heading-{d}")).unwrap_or_default();
                    assert_eq!((node["role"].as_str(), node["level"].as_u64()), (Some("heading"), Some(3)), "{node}");
                    node["name"].as_str().unwrap_or_default().to_owned()
                })
                .collect();
            assert_eq!(names, ["Today", "Yesterday", "Friday", "Nov 1, 2025"]);
            // Heading, its items, next heading: top to bottom, a day's items in the order given.
            let order = [
                format!("n-heading-{TODAY}"),
                "n-item-a".into(),
                "n-item-b".into(),
                format!("n-heading-{}", TODAY - 1),
                "n-item-c".into(),
                format!("n-heading-{}", TODAY - 2),
                "n-item-d".into(),
                format!("n-heading-{}", TODAY - 400),
                "n-item-e".into(),
            ];
            assert!(order.windows(2).all(|w| y(&rt, &w[0]) < y(&rt, &w[1])), "{order:?}");
        }
    }

    #[test]
    fn blocks_list_detail_rows_are_list_items_named_by_title_and_described_by_the_rest() {
        let rt = app(both()[0], "", None);
        let list = info(&rt, "n-items");
        assert_eq!((list.role, a11y(&rt, "n-items").unwrap_or_default()["name"].clone()), ("list", "Notes".into()));
        let row = info(&rt, "n-item-c");
        assert_eq!((row.role, row.label.as_deref()), ("listitem", Some("Design critique")));
        assert_eq!(row.description.as_deref(), Some("Studio · Moved to Friday · 16:30"));
        assert_eq!(info(&rt, "n-item-d").description.as_deref(), Some("11:00"), "no meta, no gap");
        assert!(present(&rt, "n-item-a-icon"), "an item's icon leads its words");
    }

    #[test]
    fn blocks_list_detail_the_query_narrows_the_items_and_drops_the_days_left_empty() {
        for t in both() {
            // The title, case-folded and trimmed; and the meta.
            for (query, left, gone) in [(" BUDGET ", "b", ["a", "c", "d", "e"]), ("studio", "c", ["a", "b", "d", "e"])] {
                let rt = app(t, query, None);
                assert!(present(&rt, &format!("n-item-{left}")), "{left} stays for {query:?}");
                for g in gone {
                    assert!(!present(&rt, &format!("n-item-{g}")), "{g} goes for {query:?}");
                }
            }
            let rt = app(t, "studio", None);
            assert!(present(&rt, &format!("n-heading-{}", TODAY - 1)), "its day stays");
            for day in [TODAY, TODAY - 2, TODAY - 400] {
                assert!(!present(&rt, &format!("n-heading-{day}")), "day {day} has nothing left");
            }
        }
    }

    #[test]
    fn blocks_list_detail_typing_in_the_field_edits_the_apps_query_and_narrows_the_list() {
        let mut rt = app(both()[1], "", None);
        click(&mut rt, "n-field");
        rt.key(KeyEvent { key: Key::Text("retro".into()), mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.query.text, "retro");
        assert!(present(&rt, "n-item-d") && !present(&rt, "n-item-a"), "the list follows the query");
    }

    #[test]
    fn blocks_list_detail_the_search_field_is_named_search_and_its_clear_runs_on_clear() {
        let mut rt = app(both()[0], "stand", None);
        let field = rt.accessibility_json();
        let mut named = Vec::new();
        fn walk(v: &serde_json::Value, out: &mut Vec<(String, String)>) {
            if v.get("name").and_then(|n| n.as_str()) == Some("Search") {
                out.push((v["role"].as_str().unwrap_or_default().to_owned(), v["name"].as_str().unwrap_or_default().to_owned()));
            }
            for c in v.get("children").and_then(|c| c.as_array()).into_iter().flatten() {
                walk(c, out);
            }
        }
        walk(&field, &mut named);
        assert_eq!(named.len(), 1, "one control named Search: {named:?}");
        assert!(info(&rt, "n-field").rect[2] > 200.0, "it fills the column");
        click(&mut rt, "clear");
        assert_eq!(rt.state.query.text, "", "the × cleared the query");
        assert!(present(&rt, "n-item-e"), "and every item is back");
    }

    #[test]
    fn blocks_list_detail_with_no_items_the_list_place_shows_the_apps_empty_element_and_search_stays() {
        for t in both() {
            let mut s = Demo { t, query: TextEdit::new(""), selected: None, items: false, empty: true, tall: false, log: Vec::new() };
            let rt = mounted({
                s.empty = true;
                s
            });
            let (none, list) = (info(&rt, "none"), info(&rt, "n-list"));
            assert!(none.rect[0] >= list.rect[0] && none.rect[0] + none.rect[2] <= list.rect[0] + list.rect[2], "in the list column");
            assert!(present(&rt, "n-field") && present(&rt, "n-search"), "the search stays above it");
            assert!(!present(&rt, "n-no-match") && !present(&rt, "n-items"), "no list, no no-match line");
            assert!(present(&rt, "n-nothing"), "and nothing is selected");
        }
    }

    #[test]
    fn blocks_list_detail_with_no_items_and_no_empty_element_the_list_place_is_bare() {
        let rt = mounted(Demo { t: both()[0], query: TextEdit::new(""), selected: None, items: false, empty: false, tall: false, log: Vec::new() });
        assert!(!present(&rt, "none") && !present(&rt, "n-empty") && !present(&rt, "n-items") && !present(&rt, "n-no-match"));
    }

    #[test]
    fn blocks_list_detail_items_none_matching_says_so_with_the_query_and_not_the_empty_state() {
        for t in both() {
            let rt = mounted(Demo { t, query: TextEdit::new("  zzz "), selected: None, items: true, empty: true, tall: false, log: Vec::new() });
            let line = info(&rt, "n-no-match");
            let node = a11y(&rt, "n-no-match").unwrap_or_default();
            assert_eq!(node["name"], "No matches for “zzz”", "the trimmed query");
            assert_eq!(line.text_color, Some(t.muted()));
            assert!(!present(&rt, "none"), "not the app's empty element: there are items");
            assert!(!present(&rt, "n-items") && !present(&rt, "n-item-a"), "no rows");
            assert!(present(&rt, "n-field"), "the field stays, to change the query");
            let (list, rule) = (info(&rt, "n-list"), info(&rt, "n-rule"));
            assert!(line.rect[0] + line.rect[2] <= rule.rect[0] && line.rect[0] >= list.rect[0], "in the column");
        }
    }

    #[test]
    fn blocks_list_detail_nothing_selected_is_a_quiet_centred_line_in_the_detail() {
        for t in both() {
            let rt = app(t, "", None);
            let pane = info(&rt, "n-detail");
            let text = inside(&rt, "n-nothing", "n-nothing-line");
            assert_eq!(text.text_color, Some(t.muted()));
            let mid = |r: [f32; 4]| (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
            let (m, p) = (mid(text.rect), mid(pane.rect));
            assert!((m.0 - p.0).abs() < 1.0 && (m.1 - p.1).abs() < 1.0, "centred: {m:?} in {p:?}");
            assert!(!present(&rt, "d"), "no detail");
        }
    }

    #[test]
    fn blocks_list_detail_a_selected_id_without_a_detail_is_still_nothing_selected() {
        fn bare(s: &Demo, _: &mut Cx<Demo>) -> El {
            let page = ListDetailPage::new("n", &s.query).today(TODAY).items(items()).selected(Some("a")).build::<Demo>(s.t);
            col().key("box").w(W).h(H).child(page)
        }
        let t = both()[0];
        let mut rt = Runtime::new(
            Demo { t, query: TextEdit::new(""), selected: None, items: true, empty: false, tall: false, log: Vec::new() },
            bare,
            (W, H),
            Env::new(false, 2.0),
        );
        rt.frame(0.0);
        assert!(present(&rt, "n-nothing"));
        assert_eq!(info(&rt, "n-item-a").fill, t.k.c.layer_02, "the row is marked all the same");
    }

    #[test]
    fn blocks_list_detail_the_selected_detail_replaces_the_line_and_the_selection_stands_when_the_query_hides_it() {
        let rt = app(both()[0], "", Some("a"));
        assert!(present(&rt, "d-head") && present(&rt, "d-facts") && !present(&rt, "n-nothing"));
        let rt = app(both()[0], "budget", Some("a"));
        assert!(!present(&rt, "n-item-a") && present(&rt, "d-head"), "hidden row, detail stays");
    }

    #[test]
    fn blocks_list_detail_pressing_a_row_selects_it_once_and_marks_it() {
        for t in both() {
            let mut rt = app(t, "", None);
            click(&mut rt, "n-item-b");
            assert_eq!(rt.state.log, ["select b"]);
            for _ in 0..4 {
                rt.frame(1.0 / 60.0);
            }
            assert_eq!(info(&rt, "n-item-b").fill, t.k.c.layer_02, "the selected row takes the selected fill");
            assert_ne!(info(&rt, "n-item-a").fill, t.k.c.layer_02, "the others do not");
            assert_eq!(a11y(&rt, "d-head-title").unwrap_or_default()["name"], "B", "the detail follows");
            click(&mut rt, "n-item-b");
            assert_eq!(rt.state.log, ["select b"], "the selected row's press runs nothing");
            click(&mut rt, "n-item-c");
            assert_eq!(rt.state.log, ["select b", "select c"]);
        }
    }

    #[test]
    fn blocks_list_detail_arrows_move_the_selection_through_the_days() {
        let mut rt = app(both()[0], "", Some("a"));
        // The search field is the first stop; the next Tab enters the list at the selection.
        for _ in 0..2 {
            rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
            rt.frame(0.0);
        }
        assert_eq!(rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).as_deref(), Some("n-item-a"));
        for _ in 0..2 {
            rt.key(KeyEvent { key: Key::Down, mods: Mods::default() });
            rt.frame(0.0);
        }
        assert_eq!(rt.state.selected.as_deref(), Some("c"), "a, b, then the next day's c");
    }

    #[test]
    fn blocks_list_detail_a_detail_is_its_header_over_the_body_over_the_facts_in_a_scroller() {
        for t in both() {
            let rt = app(t, "", Some("a"));
            let (pane, head, body, facts, scroll) =
                (info(&rt, "n-detail"), info(&rt, "d-head"), info(&rt, "body"), info(&rt, "d-facts"), info(&rt, "d"));
            assert!(head.rect[1] + head.rect[3] <= body.rect[1] && body.rect[1] + body.rect[3] <= facts.rect[1], "header, body, facts");
            assert!(head.rect[0] > pane.rect[0] && head.rect[0] + head.rect[2] < pane.rect[0] + pane.rect[2], "inset from the pane's edges");
            assert_eq!((scroll.rect[0], scroll.rect[2], scroll.rect[3]), (pane.rect[0], pane.rect[2], pane.rect[3]), "the scroller fills the pane");
            assert_eq!(info(&rt, "d-head-title").text_color, Some(t.text()));
        }
    }

    #[test]
    fn blocks_list_detail_a_detail_longer_than_the_pane_scrolls_inside_it() {
        let mut s =
            Demo { t: both()[0], query: TextEdit::new(""), selected: Some("a".into()), items: true, empty: false, tall: true, log: Vec::new() };
        s.tall = true;
        let rt = mounted(s);
        let (pane, content) = (info(&rt, "n-detail"), info(&rt, "d-content"));
        assert!(content.rect[3] > pane.rect[3], "the content runs on past the pane");
        assert_eq!(info(&rt, "d").rect[3], pane.rect[3], "its scroller does not grow");
    }

    #[test]
    fn blocks_list_detail_the_page_fills_its_box_with_a_list_column_a_rule_and_the_detail() {
        for t in both() {
            let rt = app(t, "", Some("a"));
            let (page, list, rule, detail) = (info(&rt, "n"), info(&rt, "n-list"), info(&rt, "n-rule"), info(&rt, "n-detail"));
            assert_eq!((page.rect[2], page.rect[3]), (W, H));
            assert_eq!(list.rect[2], 320.0);
            assert!(list.rect[0] + list.rect[2] <= rule.rect[0] && rule.rect[0] + rule.rect[2] <= detail.rect[0]);
            assert_eq!(detail.role, "main");
        }
    }

    #[test]
    fn blocks_list_detail_ids_keep_clear_of_the_block_keys_and_a_repeat_is_dropped() {
        fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
            let page = ListDetailPage::new("n", &s.query)
                .today(TODAY)
                .item(Item::new("items", TODAY, "Looks like the list"))
                .item(Item::new(format!("heading-{TODAY}"), TODAY, "Looks like a heading"))
                .item(Item::new("field", TODAY, "Looks like the field"))
                .item(Item::new("twice", TODAY, "First"))
                .item(Item::new("twice", TODAY - 1, "Second"))
                .build::<Demo>(s.t);
            col().key("box").w(W).h(H).child(page)
        }
        let t = both()[0];
        let mut rt = Runtime::new(
            Demo { t, query: TextEdit::new(""), selected: None, items: true, empty: false, tall: false, log: Vec::new() },
            view,
            (W, H),
            Env::new(false, 2.0),
        );
        rt.frame(0.0);
        let count = |key: &str| rt.elements().iter().filter(|e| e.key.as_deref() == Some(key)).count();
        for key in ["n-items".to_owned(), format!("n-heading-{TODAY}"), "n-field".to_owned(), "n-item-twice".to_owned()] {
            assert_eq!(count(&key), 1, "{key} once");
        }
        assert_eq!(info(&rt, "n-items").role, "list", "the list, not an item");
        assert_eq!(info(&rt, "n-item-twice").label.as_deref(), Some("First"), "the first item with an id wins");
        assert_eq!(count(&format!("n-heading-{}", TODAY - 1)), 0, "the dropped repeat leaves no day behind");
    }

    #[test]
    fn blocks_list_detail_detail_label_makes_the_detail_a_named_region() {
        fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
            col().key("box").w(W).h(H).child(ListDetailPage::new("n", &s.query).items(items()).detail_label("Note").build::<Demo>(s.t))
        }
        let t = both()[1];
        let mut rt = Runtime::new(
            Demo { t, query: TextEdit::new(""), selected: None, items: true, empty: false, tall: false, log: Vec::new() },
            view,
            (W, H),
            Env::new(true, 2.0),
        );
        rt.frame(0.0);
        let d = info(&rt, "n-detail");
        assert_eq!((d.role, d.label.as_deref()), ("region", Some("Note")));
    }
}
