//! SearchPopover: a search field over ranked results, picked with the keyboard.
//!
//! The field is the library's [`SearchField`] (a magnifier, a × once there is text); under it
//! hangs a surface of results: a row each, with an icon, a title and a muted detail. One row is
//! lit, the keyboard's: Up and Down move the light, Enter picks the lit row, Escape dismisses.
//! Focus never leaves the field (the list is focus-free, as the command palette's is), so the
//! person types and moves the light at once; a press on a row picks it. The lit row is
//! revealed when the list scrolls.
//!
//! The library draws; the app owns the state. It keeps the query's `TextEdit` and the lit
//! index, ranks the results, and acts on a pick. The popover only reports:
//!
//! ```ignore
//! SearchPopover::new("find", "find-field", &s.query)
//!     .placeholder("Find a setting")
//!     .results(hits.iter().map(|h| SearchResult::new(&h.id, &h.title).icon(h.icon).detail(&h.path)))
//!     .highlight(s.lit)
//!     .on_edit(|s: &mut App| &mut s.query)
//!     .on_query(|s: &mut App, _tx| s.lit = 0)
//!     .on_move(|s: &mut App, i, _tx| s.lit = i)
//!     .on_pick(|s: &mut App, id, tx| s.go_to(id, tx))
//!     .on_dismiss(|s: &mut App, _tx| s.find_open = false)
//!     .build(t, layer)
//! ```
//!
//! Choices:
//!
//! - **The light stops at the ends** (Up on the first row, Down on the last, stay put), as
//!   rune-kit's lists and hex's find do; Page Up and Page Down jump a screen of rows and Ctrl+N
//!   and Ctrl+P step (rune-kit's [`NavPolicy::search_list`]). `.on_move` is given the index to
//!   light, and not asked when the light would stay.
//! - **The light returns to the first result when the query changes**: the app does that in
//!   `.on_query`, which runs after each edit of the text (a stale index is clamped to the
//!   last row meanwhile).
//! - **No surface while the query is blank** (only spaces count as blank): a field alone has
//!   nothing to say yet. With text and no results, the surface holds one line ("No results").
//! - **A press outside the field and the surface dismisses**, and still reaches what it
//!   pressed: the popover watches presses (Rune's `on_any_press`) rather than covering the
//!   window, so a press on the field places the caret and keeps the results. Whether the
//!   results show is the app's: `.open(false)` after a dismiss, `.open(true)` again in
//!   `.on_query` when the person types.
//! - **One state type**: every callback is over the same app state `S` (a debug build
//!   asserts it); the builder is not generic, so each is kept type-erased until it runs.
//! - **A result is drawn once**: an id that comes twice is kept where it first comes.
//!
//! Keys: the field wrapper `{key}` holds the field `{key}-field`; the surface is `{key}-panel`,
//! its list `{key}-scroll` (a `listbox` named like the
//! field) over `{key}-list`, each row `{key}-row-{id}` (an `option` named by its title, the
//! detail its description, the lit one selected) and the empty line `{key}-empty` (a `status`).
//!
//! Rows are memoised: a row's version is a hash of what it draws (its id, title, icon, detail,
//! whether it is lit, its place, the theme and the locale); the row is rebuilt only when that
//! changes, so a callback that captures values (not only the state it is given) bumps
//! [`SearchPopover::memo_version`] when they change.

use std::any::{Any, TypeId};
use std::cell::Cell;
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use orcflow_i18n::t;
use rune::{Color, El, GrowthSpec, Icon, KeyEvent, PointerButton, PointerEvent, Spring, TextEdit, Transition, Tx, col, icon, row, text};
use rune_kit::list_nav::{NavAction, NavPolicy};
use rune_kit::{Placement, popover};

use crate::forms::search::SearchField;
use crate::foundations::radius::inner;
use crate::foundations::{METRICS, RADIUS, SPACE, TextRole, Theme, motion};
use crate::overlay::popover::{GUTTER, surface};
use crate::style::UI;

/// The surface's width unless [`SearchPopover::width`] says otherwise.
pub const WIDTH: f32 = 360.0;
/// The room between the surface's edge and its rows.
pub const INSET: f32 = SPACE.xs;
/// A row: its height, its sides, the gap between its parts, its icon and its corners (what is
/// left of the surface's, inside the inset).
pub const ROW_H: f32 = 32.0;
const ROW_PX: f32 = SPACE.sm;
const ROW_GAP: f32 = SPACE.sm;
const ICON: f32 = METRICS.icon;
const ROW_RADIUS: f32 = RADIUS.sm;
/// A lit row in a contrast theme also has an edge, where a wash alone may be lost.
const LIT_EDGE: f32 = 2.0;
/// The most rows in sight; more scroll.
pub const MAX_ROWS: usize = 8;
/// The empty line's room.
pub const EMPTY_H: f32 = SPACE.xxxl;

// The rows' corners are what is left of the surface's, inside the inset.
const _: () = assert!(inner(RADIUS.lg, INSET) == ROW_RADIUS);

/// One result: what a row draws, and the id the callbacks are given.
#[derive(Clone, Debug)]
pub struct SearchResult {
    id: String,
    title: String,
    icon: Option<&'static Icon>,
    detail: Option<String>,
}

impl SearchResult {
    /// A result `id` (keys its row and is what `.on_pick` gets) named `title`.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self { id: id.into(), title: title.into(), icon: None, detail: None }
    }

    /// An icon before the title.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Where it is, or what it is: muted after the title, truncating.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// What its row draws, as a number to compare.
    fn version(&self, lit: bool, place: (usize, usize), extra: u64, t: Theme) -> u64 {
        let mut v = DefaultHasher::new();
        let p = t.p;
        (&self.id, &self.title, self.icon.map(|i| i.name), &self.detail, lit, place, extra).hash(&mut v);
        (p.theme, p.generation, p.dark, p.forced, orcflow_i18n::locale().id()).hash(&mut v);
        v.finish()
    }
}

type Move = Rc<dyn Fn(&mut dyn Any, usize, &mut Tx)>;
type Pick = Rc<dyn Fn(&mut dyn Any, &str, &mut Tx)>;
type Done = Rc<dyn Fn(&mut dyn Any, &mut Tx)>;
/// What a field does to its [`SearchField`] before it builds: its hooks are generic over the
/// app's state, so they are kept as closures until then.
type Hook = Box<dyn FnOnce(SearchField) -> SearchField>;

/// What the popover does with the app's state type, which the builder knows only when a
/// callback is given: the pieces that bind a handler, as function pointers over that type.
#[derive(Clone, Copy)]
struct Bind {
    ty: TypeId,
    keys: fn(El, Rc<Keys>) -> El,
    press: fn(El, Pick, String) -> El,
    escape: fn(El, Done) -> El,
    watch: fn(El, Rc<Outside>) -> El,
}

impl Bind {
    fn of<S: 'static>() -> Self {
        Self {
            ty: TypeId::of::<S>(),
            keys: |e, keys| e.on_key_preview(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| keys.handle(s, ev, tx)),
            press: |e, pick, id| e.on_press_tx(move |s: &mut S, tx: &mut Tx| pick(s, &id, tx)),
            escape: |e, done| e.on_escape(move |s: &mut S, tx: &mut Tx| done(s, tx)),
            watch: |e, outside| e.on_any_press(move |s: &mut S, _: PointerButton, p: PointerEvent, tx: &mut Tx| outside.press(s, &p, tx)),
        }
    }
}

/// A press seen by both watchers, the field's and the surface's: the second to see it
/// dismisses when it fell inside neither. (Watchers run in tree order, which this needn't know.)
/// A press is told apart by its clock and place, so one a watcher missed (Rune skips a watcher
/// behind a modal or leaving) is forgotten at the next press rather than counted into it.
struct Outside {
    seen: Cell<Option<Seen>>,
    done: Done,
}

/// The press being watched, how many watchers saw it, and whether it fell inside one.
#[derive(Clone, Copy)]
struct Seen {
    press: (f64, f32, f32),
    count: u8,
    inside: bool,
}

impl Outside {
    const WATCHERS: u8 = 2;

    fn press(&self, s: &mut dyn Any, p: &PointerEvent, tx: &mut Tx) {
        let press = (tx.clock(), p.window_x, p.window_y);
        let inside = p.x >= 0.0 && p.y >= 0.0 && p.x <= p.w && p.y <= p.h;
        let seen = match self.seen.get() {
            Some(seen) if seen.press == press => Seen { count: seen.count + 1, inside: seen.inside || inside, ..seen },
            _ => Seen { press, count: 1, inside },
        };
        if seen.count < Self::WATCHERS {
            self.seen.set(Some(seen));
            return;
        }
        self.seen.set(None);
        if !seen.inside {
            (self.done)(s, tx);
        }
    }
}

/// What the keys do: the light's place among the ids, and the callbacks they run.
struct Keys {
    ids: Vec<String>,
    lit: usize,
    page: usize,
    on_move: Option<Move>,
    on_pick: Option<Pick>,
    on_dismiss: Option<Done>,
}

impl Keys {
    /// Whether `ev` was this popover's: it is then taken, and the field never sees it.
    fn handle(&self, s: &mut dyn Any, ev: &KeyEvent, tx: &mut Tx) -> bool {
        // There are never results to home or end over, so Home and End stay the field's.
        match NavPolicy::search_list(false).decode(ev, self.page) {
            Some(NavAction::Escape) => match &self.on_dismiss {
                Some(done) => {
                    if !tx.key_repeat() {
                        done(s, tx);
                    }
                    true
                }
                None => false,
            },
            Some(NavAction::Move { step, .. }) => match (step.target(Some(self.lit), self.ids.len(), false), &self.on_move) {
                (Some(i), Some(f)) => {
                    if i != self.lit {
                        f(s, i, tx);
                    }
                    true
                }
                _ => false,
            },
            Some(NavAction::Activate) => match (self.ids.get(self.lit), &self.on_pick) {
                (Some(id), Some(f)) => {
                    if !tx.key_repeat() {
                        f(s, id, tx);
                    }
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }
}

/// `SearchPopover::new("find", "find-field", &s.query).results(hits).highlight(lit).build(t, layer)`.
pub struct SearchPopover {
    key: String,
    anchor: String,
    edit: TextEdit,
    placeholder: Option<String>,
    results: Vec<SearchResult>,
    highlight: usize,
    empty: Option<String>,
    width: f32,
    memo_version: u64,
    hooks: Vec<Hook>,
    on_move: Option<Move>,
    on_pick: Option<Pick>,
    on_dismiss: Option<Done>,
    bind: Option<Bind>,
    open: bool,
}

impl SearchPopover {
    /// A search keyed `key` over the app's query `edit`, its results hanging from the element
    /// keyed `anchor_key`: `{key}-field` for the field itself, or the header that holds it.
    pub fn new(key: impl Into<String>, anchor_key: impl Into<String>, edit: &TextEdit) -> Self {
        Self {
            key: key.into(),
            anchor: anchor_key.into(),
            edit: edit.clone(),
            placeholder: None,
            results: Vec::new(),
            highlight: 0,
            empty: None,
            width: WIDTH,
            memo_version: 0,
            hooks: Vec::new(),
            on_move: None,
            on_pick: None,
            on_dismiss: None,
            bind: None,
            open: true,
        }
    }

    /// Whether the results show while the query has text: the app's, true unless set. Turn it
    /// off in `.on_dismiss` and on again in `.on_query`, so typing brings them back.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// The handlers' binding over `S`: every callback must be over the same state.
    fn bind_over<S: 'static>(&self) -> Option<Bind> {
        debug_assert!(self.bind.is_none_or(|b| b.ty == TypeId::of::<S>()), "SearchPopover's callbacks are over two state types");
        Some(Bind::of::<S>())
    }

    /// The field's hint, which also names it and its list. Default "Search".
    pub fn placeholder(mut self, p: impl Into<String>) -> Self {
        self.placeholder = Some(p.into());
        self
    }

    /// The results, best first: the app ranks and cuts them. An id that comes twice is drawn
    /// once, where it first comes.
    pub fn results(mut self, results: impl IntoIterator<Item = SearchResult>) -> Self {
        self.results = results.into_iter().collect();
        self
    }

    /// The index of the lit row: the app's state, 0 (the first) unless set. One past the last
    /// is the last.
    pub fn highlight(mut self, index: usize) -> Self {
        self.highlight = index;
        self
    }

    /// What the surface says when nothing matches. Default "No results".
    pub fn empty(mut self, line: impl Into<String>) -> Self {
        self.empty = Some(line.into());
        self
    }

    /// The surface's width, [`WIDTH`] unless set.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }

    /// What the rows' callbacks capture, as a number to compare: a row keeps the `on_pick` it
    /// was built with until what it draws or this changes. Callbacks that capture nothing
    /// never need it.
    pub fn memo_version(mut self, version: u64) -> Self {
        self.memo_version = version;
        self
    }

    /// Where the query lives in the app's state: typing, the caret and the selection edit it.
    pub fn on_edit<S: 'static>(mut self, f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self {
        self.hooks.push(Box::new(move |field| field.on_edit(f)));
        self
    }

    /// After each edit of the query: the light goes back to the first result here, and a
    /// dismissed search wakes.
    pub fn on_query<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.hooks.push(Box::new(move |field| field.on_change(f)));
        self
    }

    /// The × pressed: empty the query, and the results follow.
    pub fn on_clear<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.hooks.push(Box::new(move |field| field.on_clear(f)));
        self
    }

    /// Up or Down (and Page Up, Page Down, Ctrl+N and Ctrl+P): the index to light. The light
    /// stops at the ends, so it is not asked to stay.
    pub fn on_move<S: 'static>(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        self.on_move = Some(Rc::new(move |s, i, tx| {
            if let Some(s) = s.downcast_mut::<S>() {
                f(s, i, tx);
            }
        }));
        self.bind = self.bind_over::<S>();
        self
    }

    /// Enter on the lit row, or a press on a row: its id.
    pub fn on_pick<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_pick = Some(Rc::new(move |s, id, tx| {
            if let Some(s) = s.downcast_mut::<S>() {
                f(s, id, tx);
            }
        }));
        self.bind = self.bind_over::<S>();
        self
    }

    /// Escape, or a press outside the field and the surface.
    pub fn on_dismiss<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(move |s, tx| {
            if let Some(s) = s.downcast_mut::<S>() {
                f(s, tx);
            }
        }));
        self.bind = self.bind_over::<S>();
        self
    }

    /// The field, which the caller places; the results go onto the view's overlay `layer`
    /// under the anchor, once the query has text.
    pub fn build(self, t: Theme, layer: &mut Vec<El>) -> El {
        let key = self.key;
        let name = self.placeholder.unwrap_or_else(|| t!("navigation.search").to_owned());
        let mut field = SearchField::new(&self.edit).placeholder(name.clone()).width(None);
        for hook in self.hooks {
            field = hook(field);
        }
        let results = distinct(self.results);
        let lit = self.highlight.min(results.len().saturating_sub(1));
        let keys = Rc::new(Keys {
            ids: results.iter().map(|r| r.id.clone()).collect(),
            lit,
            page: MAX_ROWS - 1,
            on_move: self.on_move,
            on_pick: self.on_pick.clone(),
            on_dismiss: self.on_dismiss.clone(),
        });
        let mut wrapper = col().key(key.clone()).w_full().child(field.build(t).key(format!("{key}-field")));
        if let Some(bind) = self.bind {
            wrapper = (bind.keys)(wrapper, keys);
        }
        if !self.open || self.edit.text.trim().is_empty() {
            return wrapper;
        }
        let body = if results.is_empty() {
            let line = self.empty.unwrap_or_else(|| t!("navigation.no_results").to_owned());
            empty_line(t, &key, line)
        } else {
            let hooks = self.bind.zip(self.on_pick);
            list(t, &key, &name, &results, lit, hooks, self.memo_version)
        };
        let mut panel = surface(t, format!("{key}-panel")).padding(INSET).w(self.width).preserve_focus_on_press(true).child(body);
        if let (Some(bind), Some(done)) = (self.bind, self.on_dismiss) {
            let outside = Rc::new(Outside { seen: Cell::new(None), done: done.clone() });
            wrapper = (bind.watch)(wrapper, Rc::clone(&outside));
            panel = (bind.watch)((bind.escape)(panel, done), outside);
        }
        layer.push(popover::anchored(t.k, panel, &self.anchor, Placement::BottomStart, GUTTER));
        wrapper
    }
}

/// `results` with each id once, where it first comes: row keys must be unique.
fn distinct(results: Vec<SearchResult>) -> Vec<SearchResult> {
    let mut seen = HashSet::new();
    results.into_iter().filter(|r| seen.insert(r.id.clone())).collect()
}

/// The one line a search with no results says.
fn empty_line(t: Theme, key: &str, line: String) -> El {
    let line = text(line).font(t.font(TextRole::Row)).color(t.p.muted);
    col().key(format!("{key}-empty")).role("status").w_full().h(EMPTY_H).center().child(line)
}

/// The rows in a scroll, up to [`MAX_ROWS`] tall. The lit one is revealed as it moves, though
/// the field holds focus.
fn list(t: Theme, key: &str, name: &str, results: &[SearchResult], lit: usize, hooks: Option<(Bind, Pick)>, version: u64) -> El {
    let size = results.len();
    let rows = results
        .iter()
        .enumerate()
        .fold(col().key(format!("{key}-list")).w_full().growth(GrowthSpec::default()).virtualize(ROW_H).reveal_selected(true), |rows, (i, r)| {
            rows.child(memo_row(t, key, r, i == lit, (i + 1, size), hooks.clone(), version))
        });
    popover::fit_scroll(rows).key(format!("{key}-scroll")).role("listbox").label(name.to_owned()).h(size.min(MAX_ROWS) as f32 * ROW_H).min_h(ROW_H)
}

/// A row is rebuilt only when what it draws changes.
fn memo_row(t: Theme, key: &str, r: &SearchResult, lit: bool, place: (usize, usize), hooks: Option<(Bind, Pick)>, version: u64) -> El {
    // The memo's id is the row's key.
    rune::memo(format!("{key}-row-{}", r.id), r.version(lit, place, version, t), || option(t, r, lit, hooks).position_in_set(place.0, place.1))
}

/// A row: 32 tall, its icon, its title and its detail, a rounded wash while lit (an edge too in
/// a contrast theme) and under the pointer. Named by its title once, the detail its
/// description; its words and icon stay out of the tree.
fn option(t: Theme, r: &SearchResult, lit: bool, hooks: Option<(Bind, Pick)>) -> El {
    #[cfg(test)]
    tests::BUILDS.with(|n| n.set(n.get() + 1));
    let p = t.p;
    let mut option = row()
        .role("option")
        .label(r.title.clone())
        .focus_selected(lit)
        .w_full()
        .h(ROW_H)
        .px(ROW_PX)
        .gap(ROW_GAP)
        .center_y()
        .radius(ROW_RADIUS)
        .fill(if lit { p.hover } else { Color::TRANSPARENT })
        .border(if lit && p.forced { LIT_EDGE } else { 0.0 }, p.text)
        .hover(p.hover)
        .press(p.pressed)
        .hover_motion(motion::INSTANT, motion::INSTANT)
        .transition(Transition::none())
        .motion(Spring::NONE);
    if let Some(detail) = &r.detail {
        option = option.description(detail.clone());
    }
    if let Some((bind, pick)) = hooks {
        option = (bind.press)(option, pick, r.id.clone());
    }
    let glyph = r.icon.map(|i| icon(i, ICON).key("icon").color(p.icon_muted).a11y_hidden());
    let title = text(r.title.clone()).key("title").font(UI).color(p.text).truncate_fade().shrink().min_w(0.0).a11y_hidden();
    let detail = r
        .detail
        .clone()
        .map(|d| text(d).key("detail").font(t.font(TextRole::Description)).color(p.muted).truncate().grow(1.0).shrink().min_w(0.0).a11y_hidden());
    option.children(glyph).child(title).children(detail)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::elements::testing::{a11y, both, click, info, inside};
    use crate::icons;
    use rune::{Cx, Env, Key, Mods, Runtime, el};

    thread_local! {
        /// How many row elements this thread built: a memoised row is built once.
        pub(super) static BUILDS: Cell<usize> = const { Cell::new(0) };
    }

    /// The app: a query, a light, and what the callbacks did.
    struct Demo {
        t: Theme<'static>,
        query: TextEdit,
        lit: usize,
        count: usize,
        open: bool,
        log: Vec<String>,
    }

    fn hits(n: usize) -> Vec<SearchResult> {
        (0..n)
            .map(|i| {
                let r = SearchResult::new(format!("r{i}"), format!("Result {i}"));
                match i {
                    0 => r.icon(&icons::MAGNIFYING_GLASS).detail("Settings, Appearance"),
                    1 => r.detail("Settings, General"),
                    _ => r,
                }
            })
            .collect()
    }

    fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
        let mut layer = Vec::new();
        let field = SearchPopover::new("find", "find-field", &s.query)
            .placeholder("Find a setting")
            .results(hits(s.count))
            .highlight(s.lit)
            .open(s.open)
            .on_edit(|s: &mut Demo| &mut s.query)
            .on_query(|s: &mut Demo, _: &mut Tx| {
                s.lit = 0;
                s.open = true;
                s.log.push("query".to_owned());
            })
            .on_move(|s: &mut Demo, i, _: &mut Tx| {
                s.lit = i;
                s.log.push(format!("move {i}"));
            })
            .on_pick(|s: &mut Demo, id: &str, _: &mut Tx| s.log.push(format!("pick {id}")))
            .on_dismiss(|s: &mut Demo, _: &mut Tx| {
                s.open = false;
                s.log.push("dismiss".to_owned());
            })
            .build(s.t, &mut layer);
        let page = col().key("page").w(300.0).pt(SPACE.xl).ml(SPACE.xl).child(field);
        el().key("window").w_full().h_full().child(page).children(layer)
    }

    fn mount_demo(t: Theme<'static>, query: &str, count: usize) -> Runtime<Demo> {
        let mut rt = Runtime::new(
            Demo { t, query: TextEdit::new(query), lit: 0, count, open: true, log: Vec::new() },
            view,
            (480.0, 360.0),
            Env::new(t.dark(), 2.0),
        );
        rt.frame(0.0);
        rt
    }

    fn press(rt: &mut Runtime<Demo>, key: Key) {
        rt.key(rune::KeyEvent { key, mods: Mods::default() });
        rt.frame(0.0);
    }

    fn focus_field(rt: &mut Runtime<Demo>) {
        press(rt, Key::Tab);
        assert!(inside(rt, "find-field", "input").focused, "the field holds focus");
    }

    fn has(rt: &Runtime<Demo>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
    }

    #[test]
    fn navigation_search_popover_hangs_under_its_anchor_with_the_field_alone_above() {
        for t in both() {
            let rt = mount_demo(t, "res", 3);
            let (field, panel) = (info(&rt, "find-field"), info(&rt, "find-panel"));
            assert!(panel.rect[1] >= field.rect[1] + field.rect[3] + GUTTER - 0.5, "below the field: {:?} {:?}", panel.rect, field.rect);
            assert!((panel.rect[0] - field.rect[0]).abs() < 0.5, "start-aligned with it");
            assert_eq!(panel.rect[2], WIDTH);
            assert_eq!((panel.fill, panel.radius), (t.k.c.layer_01, RADIUS.lg));
            assert_eq!(panel.inset, [INSET; 4]);
            assert!(has(&rt, "find"), "the wrapper");
        }
    }

    #[test]
    fn navigation_search_popover_has_no_surface_while_the_query_is_blank() {
        for query in ["", "   "] {
            let rt = mount_demo(both()[0], query, 3);
            assert!(has(&rt, "find-field"));
            assert!(!has(&rt, "find-panel") && !has(&rt, "find-empty"), "{query:?}");
        }
    }

    #[test]
    fn navigation_search_popover_rows_are_options_named_once_by_title_in_a_listbox() {
        for t in both() {
            let rt = mount_demo(t, "res", 3);
            let list = info(&rt, "find-scroll");
            assert_eq!((list.role, list.label.as_deref()), ("listbox", Some("Find a setting")));
            assert_eq!(list.rect[3], 3.0 * ROW_H);
            let first = info(&rt, "find-row-r0");
            assert_eq!((first.role, first.label.as_deref(), first.rect[3]), ("option", Some("Result 0"), ROW_H));
            let node = a11y(&rt, "find-row-r0").expect("the row is in the tree");
            assert_eq!(node["name"].as_str(), Some("Result 0"));
            assert_eq!(node["description"].as_str(), Some("Settings, Appearance"), "the detail describes it");
            assert_eq!(node["position"].as_u64(), Some(1));
            assert!(a11y(&rt, "find-row-r1").is_some_and(|n| n["description"] == "Settings, General" && n["position"] == 2));
            assert!(a11y(&rt, "find-row-r2").is_some_and(|n| n.get("description").is_none()), "no detail, no description");
            // The words and the icon are pictures: nothing in the tree says the title again.
            for part in ["title", "detail", "icon"] {
                assert!(a11y(&rt, part).is_none(), "{part}");
            }
            assert_eq!(inside(&rt, "find-row-r0", "detail").text.as_deref(), Some("Settings, Appearance"));
            assert_eq!(inside(&rt, "find-row-r0", "detail").text_color, Some(t.p.muted));
            assert_eq!(inside(&rt, "find-row-r0", "title").text_color, Some(t.p.text));
            assert!(inside(&rt, "find-row-r0", "icon").rect[2] > 0.0);
        }
    }

    #[test]
    fn navigation_search_popover_names_its_field_by_placeholder_and_defaults_to_search() {
        fn plain(s: &Demo, _: &mut Cx<Demo>) -> El {
            SearchPopover::new("find", "find", &s.query).build(s.t, &mut Vec::new())
        }
        let rt = mount_demo(both()[0], "", 0);
        assert_eq!(inside(&rt, "find-field", "input").label.as_deref(), Some("Find a setting"));
        let mut other = Runtime::new(
            Demo { t: both()[0], query: TextEdit::new(""), lit: 0, count: 0, open: true, log: Vec::new() },
            plain,
            (480.0, 360.0),
            Env::new(false, 2.0),
        );
        other.frame(0.0);
        assert_eq!(inside(&other, "find-field", "input").label.as_deref(), Some("Search"));
    }

    #[test]
    fn navigation_search_popover_lights_one_row_and_selects_it() {
        for t in both() {
            let mut rt = mount_demo(t, "res", 3);
            let (lit, other) = (info(&rt, "find-row-r0"), info(&rt, "find-row-r1"));
            assert_eq!(lit.fill, t.p.hover);
            assert_eq!(other.fill, Color::TRANSPARENT);
            assert!(lit.item_selected && !other.item_selected);
            rt.update(|s, _| s.lit = 2);
            rt.frame(0.0);
            assert!(info(&rt, "find-row-r2").item_selected && !info(&rt, "find-row-r0").item_selected, "the light moved");
            rt.update(|s, _| s.lit = 40);
            rt.frame(0.0);
            assert!(info(&rt, "find-row-r2").item_selected, "past the last is the last");
        }
    }

    #[test]
    fn navigation_search_popover_down_and_up_move_the_light_and_stop_at_the_ends() {
        let mut rt = mount_demo(both()[0], "res", 3);
        focus_field(&mut rt);
        press(&mut rt, Key::Up);
        assert_eq!(rt.state.log, Vec::<String>::new(), "the first row stays lit");
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.log, ["move 1", "move 2"], "the last stays lit");
        assert!(info(&rt, "find-row-r2").item_selected);
        press(&mut rt, Key::Up);
        assert_eq!(rt.state.log.last().map(String::as_str), Some("move 1"));
        assert!(inside(&rt, "find-field", "input").focused, "focus stays in the field while the light moves");
    }

    #[test]
    fn navigation_search_popover_enter_picks_the_lit_row_and_escape_dismisses() {
        let mut rt = mount_demo(both()[1], "res", 3);
        focus_field(&mut rt);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.log, ["move 1", "pick r1", "dismiss"]);
        assert!(inside(&rt, "find-field", "input").focused);
    }

    #[test]
    fn navigation_search_popover_escape_dismisses_with_nothing_to_show_too() {
        let mut rt = mount_demo(both()[0], "", 0);
        focus_field(&mut rt);
        press(&mut rt, Key::Escape);
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.log, ["dismiss"], "Enter has no row to pick");
    }

    #[test]
    fn navigation_search_popover_a_press_on_a_row_picks_it_and_one_outside_dismisses() {
        let mut rt = mount_demo(both()[0], "res", 3);
        click(&mut rt, "find-row-r2");
        assert_eq!(rt.state.log, ["pick r2"]);
        let (x, y) = (440.0, 340.0);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["pick r2", "dismiss"], "one dismissal per outside press");
    }

    #[test]
    fn navigation_search_popover_a_press_on_the_field_keeps_the_results() {
        let mut rt = mount_demo(both()[0], "res", 3);
        let in_field = |rt: &Runtime<Demo>| rt.elements().iter().any(|e| e.focused && e.path.contains("/find-field/"));
        click(&mut rt, "find-field");
        assert!(in_field(&rt), "the press reached the field");
        // The surface's inset, beside its rows.
        let panel = info(&rt, "find-panel").rect;
        rt.pointer_down(panel[0] + 1.0, panel[1] + 1.0);
        rt.pointer_up(panel[0] + 1.0, panel[1] + 1.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log, Vec::<String>::new(), "inside the field or the surface is not outside");
        assert!(has(&rt, "find-panel"));
    }

    /// Presses only one watcher sees (the other behind a modal, or leaving) never add up to a
    /// dismissal. (Rune rebuilds the view after a press, so each press meets a fresh counter;
    /// the press identity in `Outside` holds even where it would not.)
    #[test]
    fn navigation_search_popover_a_press_one_watcher_missed_is_forgotten() {
        fn lone(s: &Demo, _: &mut Cx<Demo>) -> El {
            let done: Done = Rc::new(|s, _| {
                if let Some(s) = s.downcast_mut::<Demo>() {
                    s.log.push("dismiss".to_owned());
                }
            });
            let outside = Rc::new(Outside { seen: Cell::new(None), done });
            let watched = el().key("watched").size(40.0, 40.0);
            el().key("window").w_full().h_full().child((Bind::of::<Demo>().watch)(watched, outside)).child(el().key("spare").size(s.t.hair, s.t.hair))
        }
        let mut rt = Runtime::new(
            Demo { t: both()[0], query: TextEdit::new(""), lit: 0, count: 0, open: true, log: Vec::new() },
            lone,
            (480.0, 360.0),
            Env::new(false, 2.0),
        );
        rt.frame(0.0);
        for (x, y) in [(200.0, 200.0), (300.0, 300.0), (400.0, 100.0)] {
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.0);
        }
        assert_eq!(rt.state.log, Vec::<String>::new());
    }

    #[test]
    fn navigation_search_popover_a_dismissed_search_hides_until_the_app_opens_it() {
        let mut rt = mount_demo(both()[0], "res", 3);
        focus_field(&mut rt);
        press(&mut rt, Key::Escape);
        assert!(!has(&rt, "find-panel"), "open(false) hides the results");
        press(&mut rt, Key::Text("u".into()));
        assert!(has(&rt, "find-panel"), "typing opened them again");
        assert_eq!(rt.state.log, ["dismiss", "query"]);
    }

    #[test]
    fn navigation_search_popover_typing_runs_on_query_and_keeps_focus() {
        let mut rt = mount_demo(both()[0], "", 3);
        focus_field(&mut rt);
        rt.update(|s, _| s.lit = 2);
        press(&mut rt, Key::Text("a".into()));
        assert_eq!(rt.state.query.text, "a");
        assert_eq!(rt.state.log, ["query"]);
        assert_eq!(rt.state.lit, 0, "the app put the light back on the first result");
        assert!(has(&rt, "find-panel"), "text opens the results");
        assert!(inside(&rt, "find-field", "input").focused);
    }

    #[test]
    fn navigation_search_popover_the_light_is_revealed_in_a_long_list() {
        for t in both() {
            let mut rt = mount_demo(t, "res", 30);
            assert_eq!(info(&rt, "find-scroll").rect[3], MAX_ROWS as f32 * ROW_H, "a long list shows eight rows");
            focus_field(&mut rt);
            for _ in 0..20 {
                press(&mut rt, Key::Down);
            }
            for _ in 0..30 {
                rt.frame(0.016);
            }
            assert_eq!(rt.state.lit, 20);
            let (view, row) = (info(&rt, "find-scroll").rect, info(&rt, "find-row-r20"));
            assert!(row.item_selected);
            assert!(
                row.rect[1] >= view[1] - 0.5 && row.rect[1] + row.rect[3] <= view[1] + view[3] + 0.5,
                "the lit row is in sight: {:?} in {:?}",
                row.rect,
                view
            );
            assert!(inside(&rt, "find-field", "input").focused);
        }
    }

    #[test]
    fn navigation_search_popover_says_so_when_nothing_matches() {
        for t in both() {
            let rt = mount_demo(t, "zzz", 0);
            let empty = info(&rt, "find-empty");
            assert_eq!((empty.role, empty.rect[3]), ("status", EMPTY_H));
            assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("No results") && e.text_color == Some(t.p.muted)));
            assert!(!rt.elements().iter().any(|e| e.role == "option" || e.role == "listbox"));
            assert!(has(&rt, "find-panel"));
        }
    }

    #[test]
    fn navigation_search_popover_the_empty_line_takes_the_callers_words() {
        fn quiet(s: &Demo, _: &mut Cx<Demo>) -> El {
            let mut layer = Vec::new();
            let field = SearchPopover::new("find", "find-field", &s.query).empty("Nothing here").build(s.t, &mut layer);
            el().key("window").w_full().h_full().child(col().pt(SPACE.xl).w(300.0).child(field)).children(layer)
        }
        let mut rt = Runtime::new(
            Demo { t: both()[0], query: TextEdit::new("q"), lit: 0, count: 0, open: true, log: Vec::new() },
            quiet,
            (480.0, 360.0),
            Env::new(false, 2.0),
        );
        rt.frame(0.0);
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Nothing here")));
    }

    #[test]
    fn navigation_search_popover_draws_an_id_once() {
        let results = distinct(vec![SearchResult::new("a", "One"), SearchResult::new("b", "Two"), SearchResult::new("a", "Again")]);
        let ids: Vec<_> = results.iter().map(|r| (r.id.as_str(), r.title.as_str())).collect();
        assert_eq!(ids, [("a", "One"), ("b", "Two")]);
    }

    #[test]
    fn navigation_search_popover_a_row_is_built_once_while_what_it_draws_holds() {
        let mut rt = mount_demo(both()[0], "res", 3);
        let built = BUILDS.with(Cell::get);
        assert!(built >= 3, "the rows are built: {built}");
        for _ in 0..4 {
            rt.update(|_, tx| tx.instant());
            rt.frame(0.016);
        }
        assert_eq!(BUILDS.with(Cell::get), built, "a frame rebuilds none");
        rt.update(|s, _| s.lit = 1);
        rt.frame(0.0);
        assert_eq!(BUILDS.with(Cell::get), built + 2, "moving the light rebuilds the two rows that changed");
    }

    #[test]
    fn navigation_search_popover_sizes_are_tokens() {
        assert_eq!((INSET, ROW_RADIUS, EMPTY_H), (SPACE.xs, RADIUS.sm, SPACE.xxxl));
        assert_eq!(ROW_H, 32.0);
    }
}
