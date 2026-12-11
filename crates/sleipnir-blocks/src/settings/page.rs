//! SettingsPage: an app's settings window, a rail of pages beside the current page, with a
//! search over the app's entries (the shell's own settings screen, for an app's own windows).
//!
//! ```ignore
//! SettingsPage::new("prefs", "Settings")
//!     .pages([PageItem::new("general", "General").icon(&icons::CUBE), PageItem::new("about", "About")])
//!     .current(&s.page)
//!     .sections(general_sections(s))
//!     .foot(version_row)
//!     .entries(s.entries())
//!     .query(&s.query)
//!     .highlight(s.lit.as_deref())
//!     .on_page(|s: &mut App, id: &str, _| s.page = id.to_owned())
//!     .on_edit(|s: &mut App| &mut s.query)
//!     .on_query(|s: &mut App, _| s.lit = None)
//!     .on_move(|s: &mut App, id: &str, _| s.lit = Some(id.to_owned()))
//!     .on_open(|s: &mut App, id: &str, _| s.open_entry(id))
//!     .on_clear(|s: &mut App, _| s.query.clear())
//!     .build(t)
//! ```
//!
//! The block draws; the app owns the state: the open page, the query's `TextEdit`, the lit
//! result. Nothing here is generic over it but the callbacks, which must all be over the app's
//! one state type. Over two, a debug build asserts; a release build keeps the last given as the
//! block's, and a callback of a pick-style setter (`on_page`, `on_move`, `on_open`) over another
//! type then does nothing, while `on_edit`, `on_query` and `on_clear` are wired to Rune's own
//! handlers, which panic for a state type that is not the app's.
//!
//! - **Layout**: a `MasterDetail` keyed `<key>`, a `region` named by the title given to `new`,
//!   the rail [`RAIL_W`] wide (`<key>-rail`: a muted title, the search field, then the pages or
//!   the results, then the foot rows pinned to its bottom) and the page beside it, no rule
//!   between, on one surface. The page is a `Page` keyed `<key>-body` (its header `-header`,
//!   `-title`; its scroll `-scroll`), held to [`CONTENT_MAX`] wide and centred, scrolling with
//!   the overlay thumb. It is the detail, a `region` named by the page's title, and it opens
//!   with that title as its level-1 heading, over the app's `.section`s (FormSections).
//! - **Pages**: a `SidebarNav` keyed `<key>-nav` with one section `<key>-pages` (a tablist
//!   named by the title), a `NavItem` per page keyed `<key>-page-<id>`, the open one selected.
//!   Pressing one is `.on_page(id)`. The nav scrolls in `<key>-nav-scroll` when it is taller than
//!   the rail. A repeated page id keeps its first.
//! - **Search**: the field is the library's `FilterField`, keyed `<key>-search` (the `clear`
//!   cross inside it), named and hinted by `t!("blocks.settings.search")`. While the query holds
//!   text (not only spaces) the rail lists, in the pages' place, the entries [`rank`] finds,
//!   in `<key>-results-scroll` over `<key>-results-list`: a `listbox` named like the field
//!   (`<key>-results`) of two `group`s, `<key>-group-pages` named `t!("blocks.settings.pages")`
//!   and `<key>-group-settings` named `t!("blocks.settings.settings")` (each only when it has
//!   results; pages first, each in rank order). A result is an `option` keyed `<key>-result-<id>`
//!   named by its title and described by its location, 32 pt, the title with the location
//!   muted after it; the lit one is selected. A repeated entry id keeps its first. With no hit
//!   the line `<key>-empty` (a `status`) reads `t!("blocks.settings.no_match")`.
//! - **The light**: the result lit is the one `.highlight(id)` names, or the first when none
//!   (or one that is not among the results) is. Focus never leaves the field: Up and Down ask
//!   `.on_move(id)` for the next result and stop at the ends ([`step`]; not asked to stay),
//!   Enter asks `.on_open(id)` for the lit one, Escape asks `.on_clear` (and so does the field's
//!   × cross). The keys are the search's only while focus is in the text field (not on the
//!   ×), with no modifier held, and not while an IME composes; Escape clears while the field
//!   holds any text (spaces too), the others need results. A pointer moving over an unlit result
//!   asks `.on_move` too (not one that rests while the keys scroll rows under it); a press on
//!   one asks `.on_open`. The lit result is
//!   scrolled into view by the keys. `.on_query` runs after each edit of the text (the
//!   app clears the light there) and the results go back to their top.
//! - **Keys**: every part is keyed `<key>-<part>`, and what the app names is scoped by a prefix
//!   (`-page-<id>`, `-result-<id>`) that no part of the block's own begins with, so no id can
//!   take another key; ids that end in a part's name stay in their own scope.
//! - **Direction**: Up and Down are the same either way; the rail's side is `MasterDetail`'s
//!   own (the row mirrors).
//!
//! Strings: `blocks.settings.search`, `.pages`, `.settings` and `.no_match`; everything else
//! (the rail's title, the pages' and entries' words) comes from the caller.

use std::any::{Any, TypeId};
use std::collections::HashSet;
use std::rc::Rc;

use rune::{Color, El, Icon, Key, KeyEvent, PointerEvent, TextEdit, Tx, col, el, row};
use sleipnir_i18n::t;
use sleipnir_ui::forms::search::FilterField;
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::layout::master_detail::MasterDetail;
use sleipnir_ui::layout::page::{Page, PageHeader};
use sleipnir_ui::navigation::nav_item::NavItem;
use sleipnir_ui::navigation::sidebar_nav::{NavSection, SidebarNav};
use sleipnir_ui::scroller::{Bar, scroller};
use sleipnir_ui::style::HOVER_FADE;

use super::rank::{Kind, SettingsEntry, rank};

/// The key of the `TextInput` inside the library's `FilterField`: the keys are the search's only
/// while focus is on it, not on the field's × cross, a Tab stop of its own under the same wrapper.
const FIELD_INPUT: &str = "input";
/// The rail's width (the shell's settings screen is the same).
pub const RAIL_W: f32 = 240.0;
/// The page's widest: its column, padding included.
pub const CONTENT_MAX: f32 = 640.0;
/// A result's height.
pub const RESULT_H: f32 = SPACE.xxl;
/// The rail's room at its sides, above its title, below its foot, and between its parts.
const RAIL_PX: f32 = SPACE.md;
const RAIL_PT: f32 = SPACE.xxxl;
const RAIL_PB: f32 = SPACE.md;
const RAIL_GAP: f32 = SPACE.md;
/// The title's inset from the rail's edge, so its text sits over the rows' (`HEADING_PX` of the
/// nav's own headings).
const TITLE_PX: f32 = 6.0;
/// A result: its sides, the gap between its words, its corners.
const RESULT_PX: f32 = SPACE.sm;
const RESULT_GAP: f32 = SPACE.sm;
const RESULT_RADIUS: f32 = RADIUS.md;
/// Between results; a group's room above its heading (not the first's) and under it.
const RESULTS_GAP: f32 = 1.0;
const GROUP_GAP: f32 = SPACE.md;
const HEADING_PB: f32 = SPACE.xs;
/// A lit result in a contrast theme also has an edge, where a wash alone may be lost.
const LIT_EDGE: f32 = 2.0;
/// The no-match line's room.
const EMPTY_PY: f32 = SPACE.xl;

/// One page in the rail: `PageItem::new("general", "General").icon(&icons::CUBE)`.
#[derive(Clone, Debug)]
pub struct PageItem {
    id: String,
    title: String,
    icon: Option<&'static Icon>,
}

impl PageItem {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self { id: id.into(), title: title.into(), icon: None }
    }

    /// A glyph before its title.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// Which way the keyboard's light moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
}

/// Where the light goes from `at` among `len` results: one step `dir`, stopping at the ends.
/// An `at` past the last counts as the last, and no results keep 0. Pure.
pub fn step(len: usize, at: usize, dir: Dir) -> usize {
    let last = len.saturating_sub(1);
    let at = at.min(last);
    match dir {
        Dir::Up => at.saturating_sub(1),
        Dir::Down => (at + 1).min(last),
    }
}

type Pick = Rc<dyn Fn(&mut dyn Any, &str, &mut Tx)>;
type Done = Rc<dyn Fn(&mut dyn Any, &mut Tx)>;
/// What the field does to its `FilterField` before it builds: its hooks are generic over the
/// app's state, so they are kept as closures until then.
type Hook = Box<dyn FnOnce(FilterField) -> FilterField>;

/// What the block does with the app's state type, which the builder knows only when a callback
/// is given: the pieces that bind a handler, as function pointers over that type.
#[derive(Clone, Copy)]
struct Bind {
    ty: TypeId,
    keys: fn(El, Rc<Keys>) -> El,
    page: fn(NavItem, Pick, String) -> NavItem,
    press: fn(El, Pick, String) -> El,
    hover: fn(El, Pick, String) -> El,
}

impl Bind {
    fn of<S: 'static>() -> Self {
        Self {
            ty: TypeId::of::<S>(),
            keys: |e, keys| e.on_key_preview(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| keys.handle(s, ev, tx)),
            page: |item, pick, id| item.on_select(move |s: &mut S, tx: &mut Tx| pick(s, &id, tx)),
            press: |e, pick, id| e.on_press(move |s: &mut S, tx: &mut Tx| pick(s, &id, tx)),
            // The pointer's own movement, not its entering: rows that slide under a pointer at
            // rest (the keys scroll the lit one into view) are entered once the motion settles,
            // and must not take the light from the keys.
            hover: |e, pick, id| {
                e.on_pointer_move_local(move |s: &mut S, _: PointerEvent, tx: &mut Tx| {
                    tx.instant();
                    pick(s, &id, tx);
                })
            },
        }
    }
}

/// What the field's keys do: the results in the order shown, the lit one's place, and the
/// callbacks they run.
struct Keys {
    key: String,
    ids: Vec<String>,
    lit: usize,
    composing: bool,
    on_move: Option<Pick>,
    on_open: Option<Pick>,
    on_clear: Option<Done>,
}

impl Keys {
    /// Whether `ev` was this search's: it is then taken, and the field never sees it. Only
    /// while focus is in the text field, and not while an input method composes.
    fn handle(&self, s: &mut dyn Any, ev: &KeyEvent, tx: &mut Tx) -> bool {
        if self.composing || tx.focused() != Some(FIELD_INPUT) {
            return false;
        }
        let m = &ev.mods;
        if m.shift || m.ctrl || m.cmd || m.alt || m.logo {
            return false;
        }
        match ev.key {
            Key::Escape => match &self.on_clear {
                Some(clear) => {
                    tx.instant();
                    clear(s, tx);
                    true
                }
                None => false,
            },
            Key::Up | Key::Down => {
                let dir = if ev.key == Key::Up { Dir::Up } else { Dir::Down };
                let (Some(on_move), false) = (&self.on_move, self.ids.is_empty()) else {
                    return false;
                };
                let to = step(self.ids.len(), self.lit, dir);
                if to != self.lit {
                    tx.instant();
                    on_move(s, &self.ids[to], tx);
                    tx.scroll_into_view(result_key(&self.key, &self.ids[to]));
                }
                true
            }
            Key::Enter => match (self.ids.get(self.lit), &self.on_open) {
                (Some(id), Some(open)) => {
                    if !tx.key_repeat() {
                        open(s, id, tx);
                    }
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }
}

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

fn result_key(key: &str, id: &str) -> String {
    format!("{key}-result-{id}")
}

/// `items` with each id once, where it first comes: keys must be unique.
fn distinct<T>(items: Vec<T>, id: impl Fn(&T) -> &str) -> Vec<T> {
    let mut seen = HashSet::new();
    items.into_iter().filter(|i| seen.insert(id(i).to_owned())).collect()
}

/// What a query finds, as the rail lists it: the pages, then the settings, each in rank order.
fn shown<'a>(entries: &'a [SettingsEntry], query: &str) -> Vec<&'a SettingsEntry> {
    let hits = rank(entries, query);
    let (pages, settings): (Vec<_>, Vec<_>) = hits.into_iter().partition(|e| e.kind == Kind::Page);
    pages.into_iter().chain(settings).collect()
}

/// The light's place among `shown`: where `highlight` is, else the first.
fn lit_at(shown: &[&SettingsEntry], highlight: Option<&str>) -> usize {
    highlight.and_then(|id| shown.iter().position(|e| e.id == id)).unwrap_or(0)
}

/// `SettingsPage::new("prefs", "Settings").pages(..).current(id).sections(..).entries(..)
/// .query(&s.query).build(t)`.
pub struct SettingsPage {
    key: String,
    title: String,
    pages: Vec<PageItem>,
    current: String,
    body: Vec<El>,
    foot: Vec<El>,
    entries: Vec<SettingsEntry>,
    query: TextEdit,
    highlight: Option<String>,
    hooks: Vec<Hook>,
    on_page: Option<Pick>,
    on_move: Option<Pick>,
    on_open: Option<Pick>,
    on_clear: Option<Done>,
    bind: Option<Bind>,
}

impl SettingsPage {
    /// The page keyed `key`; `title` heads the rail and names the window's region.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            pages: Vec::new(),
            current: String::new(),
            body: Vec::new(),
            foot: Vec::new(),
            entries: Vec::new(),
            query: TextEdit::new(""),
            highlight: None,
            hooks: Vec::new(),
            on_page: None,
            on_move: None,
            on_open: None,
            on_clear: None,
            bind: None,
        }
    }

    /// The rail's pages, in order; a repeated id keeps its first.
    pub fn pages(mut self, pages: impl IntoIterator<Item = PageItem>) -> Self {
        self.pages = distinct(pages.into_iter().collect(), |p| &p.id);
        self
    }

    /// The id of the open page: the app's state. Its title heads the page.
    pub fn current(mut self, id: impl Into<String>) -> Self {
        self.current = id.into();
        self
    }

    /// The next block of the open page, under its heading (a `FormSection`, built by the app).
    pub fn section(mut self, e: El) -> Self {
        self.body.push(e);
        self
    }

    /// Several blocks of the open page, in order.
    pub fn sections(mut self, items: impl IntoIterator<Item = El>) -> Self {
        self.body.extend(items);
        self
    }

    /// A row at the rail's foot (a version line, a Quit button): any element, keyed and named
    /// by the app.
    pub fn foot(mut self, row: El) -> Self {
        self.foot.push(row);
        self
    }

    /// What the search can find; a repeated id keeps its first.
    pub fn entries(mut self, entries: impl IntoIterator<Item = SettingsEntry>) -> Self {
        self.entries = distinct(entries.into_iter().collect(), |e| &e.id);
        self
    }

    /// The query: the app's `TextEdit`. Say where it lives with [`on_edit`](Self::on_edit).
    pub fn query(mut self, edit: &TextEdit) -> Self {
        self.query = edit.clone();
        self
    }

    /// The id of the lit result: the app's state. The first result is lit when it is `None` or
    /// not among the results.
    pub fn highlight(mut self, id: Option<&str>) -> Self {
        self.highlight = id.map(str::to_owned);
        self
    }

    /// The handlers' binding over `S`: every callback must be over the same state (a debug
    /// build asserts; see the module doc for a release build).
    fn bind_over<S: 'static>(&mut self) {
        debug_assert!(self.bind.is_none_or(|b| b.ty == TypeId::of::<S>()), "SettingsPage's callbacks are over two state types");
        self.bind = Some(Bind::of::<S>());
    }

    /// A page pressed in the rail: its id. Over the same state type as every callback: one over
    /// another does nothing in a release build (a debug build asserts).
    pub fn on_page<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_page = Some(pick(f));
        self.bind_over::<S>();
        self
    }

    /// Where the query lives in the app's state: typing, the caret and the selection edit it.
    pub fn on_edit<S: 'static>(mut self, f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self {
        self.hooks.push(Box::new(move |field| field.on_edit(f)));
        self.bind_over::<S>();
        self
    }

    /// After each edit of the query: the light goes back to the first result here. The results
    /// scroll to their top first.
    pub fn on_query<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let results = part(&self.key, "results-scroll");
        self.hooks.push(Box::new(move |field| {
            field.on_change(move |s: &mut S, tx: &mut Tx| {
                tx.scroll_to_instant(results.clone(), 0.0, 0.0);
                f(s, tx);
            })
        }));
        self.bind_over::<S>();
        self
    }

    /// Up or Down, or a pointer moving over an unlit result: the id to light. Not asked to
    /// stay. As for [`on_page`](Self::on_page), a mismatched state type does nothing in release.
    pub fn on_move<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_move = Some(pick(f));
        self.bind_over::<S>();
        self
    }

    /// Enter on the lit result, or a press on one: its id. As for [`on_page`](Self::on_page), a
    /// mismatched state type does nothing in release.
    pub fn on_open<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_open = Some(pick(f));
        self.bind_over::<S>();
        self
    }

    /// Escape in the field while it holds any text (spaces too), or its × cross: empty the
    /// query, and the pages come back. Escape's callback does nothing in release over a
    /// mismatched state type (a debug build asserts); the ×'s is Rune's own and panics.
    pub fn on_clear<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        let erased = Rc::clone(&f);
        self.hooks.push(Box::new(move |field| field.on_clear(move |s: &mut S, tx: &mut Tx| f(s, tx))));
        self.on_clear = Some(Rc::new(move |s, tx| {
            if let Some(s) = s.downcast_mut::<S>() {
                erased(s, tx);
            }
        }));
        self.bind_over::<S>();
        self
    }

    pub fn build(mut self, t: Theme) -> El {
        let key = self.key.clone();
        let current = self.pages.iter().find(|p| p.id == self.current).map(|p| p.title.clone());
        let (hooks, foot) = (std::mem::take(&mut self.hooks), std::mem::take(&mut self.foot));
        let rail = self.rail(t, hooks, foot);
        let mut page = Page::new(part(&key, "body")).max_width(CONTENT_MAX).bar(Bar::ScrollView);
        if let Some(title) = &current {
            page = page.header(PageHeader::new(part(&key, "body"), title.clone()));
        }
        // `()` is sound: the state type only feeds the scroller's overflow measuring, which
        // `Bar::ScrollView` and `.list_scrolls(false)` never use, and the scroll offsets live in
        // Rune's keyed scroll state. So the block is not generic over the app.
        let detail = page.sections(self.body).build::<()>(t);
        MasterDetail::new(key)
            .list(rail)
            .list_width(RAIL_W)
            .list_scrolls(false)
            .rule(false)
            .detail(detail)
            .detail_label(current.unwrap_or_else(|| self.title.clone()))
            .build::<()>(t) // `()`: as for the page above.
            .role("region")
            .label(self.title)
    }

    /// The rail: the title, the field, the pages or the results, the foot.
    fn rail(&self, t: Theme, hooks: Vec<Hook>, foot: Vec<El>) -> El {
        let key = &self.key;
        let name = t!("blocks.settings.search").to_owned();
        // Results show for a query with a word in it; the keys are the field's for any text.
        let searching = !self.query.text.trim().is_empty();
        let hits = if searching { shown(&self.entries, &self.query.text) } else { Vec::new() };
        let lit = lit_at(&hits, self.highlight.as_deref());

        let title = t.typeset(TextRole::Label, self.title.clone()).key(part(key, "title")).color(t.muted()).px(TITLE_PX).a11y_hidden();
        let mut rail = col().key(part(key, "rail")).w(RAIL_W).h_full().px(RAIL_PX).pt(RAIL_PT).pb(RAIL_PB).gap(RAIL_GAP).child(title);
        rail = rail.child(self.field(t, &name, hooks, (hits.as_slice(), lit)));
        rail = rail.child(if searching { self.results(t, &name, &hits, lit) } else { self.nav(t) });
        if !foot.is_empty() {
            rail = rail.child(col().key(part(key, "foot")).w_full().children(foot));
        }
        rail
    }

    /// The field, with the keys while it holds any text, spaces too: Escape clears it, and the
    /// light moves over `found` (the results shown, empty for a blank query, and the lit one's
    /// place).
    fn field(&self, t: Theme, name: &str, hooks: Vec<Hook>, found: (&[&SettingsEntry], usize)) -> El {
        let key = &self.key;
        let field = hooks.into_iter().fold(FilterField::new(&self.query).placeholder(name).label(name), |field, hook| hook(field));
        let mut wrapper = col().key(part(key, "search")).w_full().child(field.build(t));
        let (hits, lit) = found;
        if let (false, Some(bind)) = (self.query.text.is_empty(), self.bind) {
            let keys = Keys {
                key: key.clone(),
                ids: hits.iter().map(|e| e.id.clone()).collect(),
                lit,
                composing: self.query.is_composing(),
                on_move: self.on_move.clone(),
                on_open: self.on_open.clone(),
                on_clear: self.on_clear.clone(),
            };
            wrapper = (bind.keys)(wrapper, Rc::new(keys));
        }
        wrapper
    }

    /// The pages: a tablist, scrolling when the rail is shorter than it.
    fn nav(&self, t: Theme) -> El {
        let key = &self.key;
        let items = self.pages.iter().map(|p| {
            let mut item = NavItem::new(part(key, &format!("page-{}", p.id)), p.title.clone()).selected(p.id == self.current);
            if let Some(icon) = p.icon {
                item = item.icon(icon);
            }
            match (self.bind, &self.on_page) {
                (Some(bind), Some(pick)) => (bind.page)(item, Rc::clone(pick), p.id.clone()),
                _ => item,
            }
        });
        let nav = SidebarNav::new(part(key, "nav")).section(NavSection::new(part(key, "pages")).label(self.title.clone()).items(items)).build(t);
        scroll(t, part(key, "nav-scroll"), nav)
    }

    /// The results, grouped under Pages and Settings, or the no-match line.
    fn results(&self, t: Theme, name: &str, hits: &[&SettingsEntry], lit: usize) -> El {
        let key = &self.key;
        if hits.is_empty() {
            let line = t.typeset(TextRole::Row, t!("blocks.settings.no_match").to_owned()).color(t.muted()).wrap();
            return col().key(part(key, "empty")).role("status").w_full().py(EMPTY_PY).px(RESULT_PX).child(line);
        }
        let size = hits.len();
        let mut list = col().key(part(key, "results-list")).w_full();
        let mut first = true;
        for (kind, group, heading) in
            [(Kind::Page, "group-pages", t!("blocks.settings.pages")), (Kind::Setting, "group-settings", t!("blocks.settings.settings"))]
        {
            let rows: Vec<El> =
                hits.iter().enumerate().filter(|(_, e)| e.kind == kind).map(|(i, e)| self.result(t, e, i == lit, (i + 1, size))).collect();
            if rows.is_empty() {
                continue;
            }
            let label = t
                .typeset(TextRole::Label, heading.to_owned())
                .key(part(key, &format!("{group}-heading")))
                .color(t.muted())
                .px(RESULT_PX)
                .pb(HEADING_PB);
            let rows = col().w_full().gap(RESULTS_GAP).children(rows);
            let group = col().key(part(key, group)).role("group").label(heading.to_owned()).w_full().pt(if first { 0.0 } else { GROUP_GAP });
            list = list.child(group.child(label.a11y_hidden()).child(rows));
            first = false;
        }
        let scrolled = scroll(t, part(key, "results-scroll"), list);
        col()
            .key(part(key, "results"))
            .role("listbox")
            .label(name.to_owned())
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .preserve_focus_on_press(true)
            .child(scrolled)
    }

    /// A result: its title, its location muted after it; lit with a wash (and an edge in a
    /// contrast theme); named once, by its title, described by its location.
    fn result(&self, t: Theme, e: &SettingsEntry, lit: bool, place: (usize, usize)) -> El {
        let p = t.p;
        let rkey = result_key(&self.key, &e.id);
        let mut option = row()
            .key(rkey.clone())
            .role("option")
            .label(e.title.clone())
            .focus_selected(lit)
            .w_full()
            .h(RESULT_H)
            .px(RESULT_PX)
            .gap(RESULT_GAP)
            .center_y()
            .radius(RESULT_RADIUS)
            .fill(if lit { p.layer3 } else { Color::TRANSPARENT })
            .border(if lit && p.forced { LIT_EDGE } else { 0.0 }, p.text)
            .hover(if lit { p.layer3 } else { p.layer1 })
            .hover_motion(HOVER_FADE, HOVER_FADE)
            .position_in_set(place.0, place.1);
        let mut words = vec![t.typeset(TextRole::Row, e.title.clone()).key(part(&rkey, "title")).truncate().shrink().min_w(0.0).a11y_hidden()];
        if !e.location.is_empty() {
            option = option.description(e.location.clone());
            let spread = el().grow(1.0);
            let place = t
                .typeset(TextRole::Description, e.location.clone())
                .key(part(&rkey, "location"))
                .color(t.muted())
                .truncate()
                .shrink()
                .min_w(0.0)
                .a11y_hidden();
            words.extend([spread, place]);
        }
        if let Some(bind) = self.bind {
            if let Some(open) = &self.on_open {
                option = (bind.press)(option, Rc::clone(open), e.id.clone());
            }
            if let (Some(on_move), false) = (&self.on_move, lit) {
                option = (bind.hover)(option, Rc::clone(on_move), e.id.clone());
            }
        }
        option.children(words)
    }
}

/// `f` over the app's state `S`, kept type-erased until it runs.
fn pick<S: 'static>(f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Pick {
    Rc::new(move |s, id, tx| {
        if let Some(s) = s.downcast_mut::<S>() {
            f(s, id, tx);
        }
    })
}

#[cfg(test)]
mod tests;

/// `content` in a scroll filling the room it is given, with the overlay thumb.
fn scroll(t: Theme, key: String, content: El) -> El {
    scroller(key).bar(Bar::ScrollView).build::<()>(t.p, col().w_full().grow(1.0).min_h(0.0), content)
}
