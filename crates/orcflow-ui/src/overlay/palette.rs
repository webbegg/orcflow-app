//! CommandPalette: a searchable list of commands in a large dialog (the shell's palette, on
//! tokens).
//!
//! A card kept at its top edge: the search field under a magnifying glass, a hairline, then the
//! rows in sections, a header over each (none when there is only one section). A row is its
//! title with the letters that matched in the accent, then its shortcut as keycaps or, for a
//! setting, where it is. One row is lit; an empty list says so in one line. Only the lines near
//! sight are built (a virtual list), so a palette of hundreds of commands lays out a few dozen
//! rows, and each row is memoized: it rebuilds only when something it draws changes.
//!
//! The library draws; the app owns the state. It keeps the query's `TextEdit`, ranks and orders
//! the entries, finds the matched letters ([`PaletteRow::marks`], byte ranges of the title),
//! moves the light with its keys, and runs the row picked. Data goes in, callbacks come out:
//!
//! ```ignore
//! let mut input = search_input(t, &state.query, "Search commands").on_edit(|s: &mut App| &mut s.query);
//! CommandPalette::new("palette")
//!     .input(input)
//!     .rows(items, |s: &App, i| PaletteRow::new(titles[i].clone()).caps(shortcut(s, i)))
//!     .lit(lit)
//!     .window(window)
//!     .on_pick(|s: &mut App, id, tx| run(s, id, tx))
//!     .on_point(|s: &mut App, id, ev, tx| light(s, id, ev, tx))
//!     .on_key(|s: &mut App, ev, tx| keys(s, ev, tx))
//!     .on_close(|s: &mut App, _tx| close(s))
//!     .build(t, layer)
//! ```
//!
//! `.card(t)` is the dialog alone, with no scrim, key handling or modality: for a specimen.
//!
//! Keyed from the palette's `key`: the dialog `{key}`, `{key}-input`, `{key}-field`,
//! `{key}-search`, `{key}-divider`, `{key}-scroll`, `{key}-list`, `{key}-section-{group}`,
//! `{key}-line-{id}` (a row's place in the list; scroll it into view by this key, a row out of
//! sight isn't built), `{key}-row-{id}` (the row) and `{key}-empty`; the scrim and its layer are
//! `{key}-scrim` and `{key}-modal`. The dialog is a `dialog` named by [`CommandPalette::label`];
//! its list a `listbox`, each row an `option` named by its title and placed in its section; the
//! field's active descendant is the lit row, so a reader says each row the arrows land on.
//!
//! Row memo: a row's version is a hash of what it draws (its id, its [`PaletteRow`], whether it
//! is lit, its place in its section, the theme and the locale). The row function runs for each
//! built row every frame, so keep it cheap; the row element itself is built only when that hash
//! changes.

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use orcflow_i18n::t;
use rune::{Color, El, GrowthSpec, KeyEvent, PointerEvent, ScrollFade, Span, Spring, TextEdit, TextStyle, Transition, Tx, col, el, icon, row, text};
use rune_theme_opencode::icons as ic;

use crate::foundations::radius::inner;
use crate::foundations::{Elevation, METRICS, RADIUS, SPACE, TextRole, Theme};
use crate::scroller::{Bar, scroller};
use crate::style::{UI, field};
use crate::widgets::{DialogSize, keycaps, modal};

/// The card's size preset: 680 wide, up to 600 tall.
pub const SIZE: DialogSize = DialogSize::Large;
/// The window a palette is laid out for until [`CommandPalette::window`] says otherwise.
pub const WINDOW: [f32; 2] = [1280.0, 820.0];

/// The card's corners, and what it keeps between its edge and the field and the rows.
const CARD_RADIUS: f32 = 12.0;
const INSET: f32 = SPACE.xs + SPACE.xxs;
/// The field's row: its height, its icon, and the gap to the input.
const FIELD_H: f32 = METRICS.control_h;
const FIELD_ICON: f32 = METRICS.icon;
/// The hairline's height.
const RULE_H: f32 = 1.0;
/// The search block: 6 above the 28-tall field, then the hairline 6 under it and 2 over the list.
pub const HEAD_H: f32 = INSET + FIELD_H + INSET + RULE_H + SPACE.xxs;
/// A row: its height, its sides, the gap between its parts, and its corners.
pub const ROW_H: f32 = 32.0;
const ROW_PL: f32 = SPACE.sm;
const ROW_PR: f32 = INSET;
const ROW_GAP: f32 = SPACE.sm;
/// A lit row in a contrast theme also has an edge, where a wash alone may be lost.
const LIT_EDGE: f32 = 2.0;
/// A section's header: 10 above its 18-tall line and 2 under it.
const HEADER_PT: f32 = SPACE.sm + SPACE.xxs;
const HEADER_LINE: f32 = 18.0;
const HEADER_PB: f32 = SPACE.xxs;
const HEADER_PX: f32 = SPACE.sm;
pub const HEADER_H: f32 = HEADER_PT + HEADER_LINE + HEADER_PB;
/// Rows and their header sit 2 apart; a section ends 4 above the next.
pub const GAP: f32 = SPACE.xxs;
const SECTION_PB: f32 = SPACE.xs;
/// A lone section has no header: its first row sits 4 under the hairline.
const BARE_PT: f32 = SPACE.xs;
/// The list's foot, under its last row.
pub const FOOT: f32 = INSET;
/// The empty line's room.
pub const EMPTY_H: f32 = 120.0;
/// Rows fade out over the last 24 under the list's foot and the stuck header.
const FADE: f32 = 24.0;
/// The placeholder is the text colour at half strength.
const PLACEHOLDER_ALPHA: f32 = 0.5;
/// A row's words, the field's and the empty line's: Desktop's 13 on a 16 line (the kit's own
/// row type sits on 20, which would move every row's text).
const ROW_TEXT: TextStyle = UI;
/// A section header's line.
const HEADER: TextStyle = TextStyle::new(12.0, 440.0).lh(HEADER_LINE).tracking(0.05);

// The rows' corners are what is left of the card's, inside the inset.
const _: () = assert!(inner(CARD_RADIUS, INSET) == RADIUS.md);

/// What the list holds, one per row, in order: its id, and the section it sits in. A header is
/// drawn over each run of rows of one `group`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteItem {
    /// Keys the row (`{key}-row-{id}`) and is what the callbacks are given.
    pub id: String,
    /// Its section's key (`{key}-section-{group}`): every item of a group is drawn in one
    /// section, where the group first comes. An id is drawn once, where it first comes.
    pub group: String,
    /// Its section's header.
    pub header: String,
}

impl PaletteItem {
    pub fn new(id: impl Into<String>, group: impl Into<String>, header: impl Into<String>) -> Self {
        Self { id: id.into(), group: group.into(), header: header.into() }
    }
}

/// What a row draws. It is hashed to decide whether the row rebuilds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct PaletteRow {
    /// Its words, and its accessible name.
    pub title: String,
    /// Byte ranges of `title` drawn in the accent, in order and not overlapping.
    pub marks: Vec<(usize, usize)>,
    /// Its shortcut's keys, as keycaps at its end.
    pub caps: Vec<String>,
    /// Where a setting is ("Appearance"), muted at its end.
    pub place: Option<String>,
}

impl PaletteRow {
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), ..Self::default() }
    }

    /// The title's matched letters, as byte ranges.
    pub fn marks(mut self, marks: Vec<(usize, usize)>) -> Self {
        self.marks = marks;
        self
    }

    /// The keys of its shortcut.
    pub fn caps(mut self, caps: Vec<String>) -> Self {
        self.caps = caps;
        self
    }

    /// Where it is, muted at its end.
    pub fn place(mut self, place: impl Into<String>) -> Self {
        self.place = Some(place.into());
        self
    }
}

type Pick<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;
type Point<S> = Rc<dyn Fn(&mut S, &str, PointerEvent, &mut Tx)>;
type RowOf<S> = Rc<dyn Fn(&S, usize) -> PaletteRow>;
type Keys<S> = Rc<dyn Fn(&mut S, &KeyEvent, &mut Tx) -> bool>;
type Close<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// `CommandPalette::new("palette").input(field).rows(items, row_of).lit(id).window(win).build(t, layer)`.
pub struct CommandPalette<S> {
    key: String,
    input: Option<El>,
    items: Vec<PaletteItem>,
    row_of: RowOf<S>,
    lit: Option<String>,
    label: String,
    empty: String,
    window: [f32; 2],
    on_pick: Option<Pick<S>>,
    on_point: Option<Point<S>>,
    on_key: Option<Keys<S>>,
    on_close: Option<Close<S>>,
    memo_version: u64,
}

impl<S: 'static> CommandPalette<S> {
    /// A palette keyed `key` (its parts are keyed from it), named "Command palette".
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            input: None,
            items: Vec::new(),
            row_of: Rc::new(|_, _| PaletteRow::default()),
            lit: None,
            label: t!("overlay.palette").to_owned(),
            empty: t!("overlay.palette.empty").to_owned(),
            window: WINDOW,
            on_pick: None,
            on_point: None,
            on_key: None,
            on_close: None,
            memo_version: 0,
        }
    }

    /// What the rows' callbacks capture, as a number to compare. Rows are memoised: a row keeps
    /// the `on_pick` and `on_point` it was built with until what it draws or this changes, so
    /// a caller whose callbacks capture values (not only the state they are given) bumps it
    /// when those values change. Callbacks that capture nothing never need it.
    pub fn memo_version(mut self, version: u64) -> Self {
        self.memo_version = version;
        self
    }

    /// The search field, usually [`search_input`] with its `on_edit`. It is keyed `{key}-input`
    /// here, and the lit row is its active descendant.
    pub fn input(mut self, input: El) -> Self {
        self.input = Some(input);
        self
    }

    /// The rows, in order, and what each draws: `row_of(state, i)` is asked for item `i` when
    /// its row is built (the rows near sight, every frame), so it should be cheap.
    pub fn rows(mut self, items: Vec<PaletteItem>, row_of: impl Fn(&S, usize) -> PaletteRow + 'static) -> Self {
        self.items = items;
        self.row_of = Rc::new(row_of);
        self
    }

    /// The id of the row lit; `None` lights none.
    pub fn lit(mut self, id: Option<String>) -> Self {
        self.lit = id;
        self
    }

    /// The dialog's accessible name, and the list's. Default "Command palette".
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// What the list says when it has no rows. Default "No results".
    pub fn empty(mut self, line: impl Into<String>) -> Self {
        self.empty = line.into();
        self
    }

    /// The window it is laid out for, in points: the card is 680 wide and up to 600 tall, less
    /// 32 and 96 than the window, with its top edge kept where its full height would put it.
    pub fn window(mut self, window: [f32; 2]) -> Self {
        self.window = window;
        self
    }

    /// A row pressed.
    pub fn on_pick(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }

    /// The pointer moving over a row: the app lights it (and ignores a list that scrolls under a
    /// pointer at rest).
    pub fn on_point(mut self, f: impl Fn(&mut S, &str, PointerEvent, &mut Tx) + 'static) -> Self {
        self.on_point = Some(Rc::new(f));
        self
    }

    /// A key pressed in the dialog, before the field sees it: the arrows, Home, End and Enter.
    /// Returns whether it handled it. [`Self::build`] only.
    pub fn on_key(mut self, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> Self {
        self.on_key = Some(Rc::new(f));
        self
    }

    /// Escape, or a press outside the card. [`Self::build`] only.
    pub fn on_close(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    /// The dialog over its scrim, pushed onto the view's `layer`: focus trapped, closed by
    /// Escape or a press outside, its top edge kept.
    pub fn build(self, t: Theme, layer: &mut Vec<El>) {
        let (key, top) = (self.key.clone(), SIZE.top(self.window[1]));
        let (on_key, on_close) = (self.on_key.clone(), self.on_close.clone());
        let mut card = self.card(t);
        if let Some(f) = on_key {
            card = card.on_key_preview(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| f(s, ev, tx));
        }
        card = card.modal_tx(true, move |s: &mut S, tx: &mut Tx| {
            if let Some(f) = &on_close {
                f(s, tx);
            }
        });
        layer.extend(modal(&key, t.p, card, Some(top)));
    }

    /// The dialog alone, in place: no scrim, no key handling, not modal.
    pub fn card(self, t: Theme) -> El {
        let p = t.p;
        let key = self.key;
        let [win_w, win_h] = self.window;
        let (w, max_h) = (SIZE.width(win_w), SIZE.height(win_h));
        let input = self.input.unwrap_or_else(|| el().grow(1.0)).key(format!("{key}-input"));
        // The lit row is the field's active descendant: the arrows keep focus in the field.
        let input = match &self.lit {
            Some(id) => input.active_descendant(format!("{key}-row-{id}")),
            None => input,
        };
        let search = row()
            .key(format!("{key}-field"))
            .w_full()
            .h(FIELD_H)
            .px(INSET)
            .gap(INSET)
            .center_y()
            .child(icon(&ic::MAGNIFYING_GLASS, FIELD_ICON).color(p.icon_muted))
            .child(input);

        let list = List {
            key: key.clone(),
            items: self.items,
            row_of: self.row_of,
            lit: self.lit,
            empty: self.empty,
            on_pick: self.on_pick,
            on_point: self.on_point,
            memo_version: self.memo_version,
        };
        let (results, content_h) = list.build(t);
        let scroll_h = content_h.min(max_h - HEAD_H).max(0.0);
        let viewport =
            col().role("listbox").label(self.label.clone()).w_full().h(scroll_h).scroll_fade(ScrollFade::strength(FADE).linear().below_sticky());
        let scroll = scroller(format!("{key}-scroll")).bar(Bar::MenuScroll).build::<S>(p, viewport, results);
        let card = col()
            .key(key.clone())
            .role("dialog")
            .label(self.label)
            .w(w)
            .h(HEAD_H + scroll_h)
            .radius(CARD_RADIUS)
            .fill(p.bg_base)
            .clip_soft(0.0)
            .transition(Transition::none())
            .motion(Spring::NONE)
            .child(col().key(format!("{key}-search")).w_full().pt(INSET).px(INSET).child(search))
            .child(rune::hairline(p.border).key(format!("{key}-divider")).w_full().mt(INSET).mb(SPACE.xxs))
            .child(scroll);
        t.elevate(card, Elevation::Overlay)
    }
}

/// The search field as the palette sets it: a single line in the text colour, its placeholder
/// half as strong, named by the placeholder. Add `.on_edit(..)` to it, then pass it to
/// [`CommandPalette::input`].
pub fn search_input(t: Theme, edit: &TextEdit, placeholder: &str) -> El {
    let p = t.p;
    field(edit, ROW_TEXT)
        .single_line()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .color(p.text)
        .placeholder(placeholder, p.text.alpha(p.text.a * PLACEHOLDER_ALPHA))
        .caret(p.text, p.selection)
        .selection_style(p.field_selection)
        .label(placeholder)
}

/// The accent spans of a title's `marks`.
pub fn accent_spans(marks: &[(usize, usize)], accent: Color) -> Vec<Span> {
    marks.iter().map(|&(a, b)| Span::new(a, b).color(accent)).collect()
}

/// One line of the list, as it's built: a section's header, or a row.
enum Line {
    /// The header of the section starting at this item.
    Header(usize),
    /// Item `i`, `n`-th of its section's `size`, with the room above and under it.
    Row { i: usize, n: usize, size: usize, above: f32, under: f32 },
}

impl Line {
    fn key(&self, key: &str, items: &[PaletteItem]) -> String {
        match *self {
            Line::Header(i) => format!("{key}-section-{}", items[i].group),
            Line::Row { i, .. } => format!("{key}-line-{}", items[i].id),
        }
    }

    fn height(&self) -> f32 {
        match *self {
            Line::Header(_) => HEADER_H,
            Line::Row { above, under, .. } => above + ROW_H + under,
        }
    }
}

/// The list's lines, in its sections: a header over each unless there's only one, rows 2 apart
/// (and 2 under a header, 4 over a lone section's first), a section's last 4 over the next.
///
/// Every key in the list must be unique, so an id is drawn once (where it first comes) and a
/// group is one section (where it first comes, its rows in their order), however the items
/// are ordered.
fn lines(items: &[PaletteItem]) -> Vec<Line> {
    let mut seen = HashSet::new();
    let mut sections: Vec<(&str, Vec<usize>)> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if !seen.insert(item.id.as_str()) {
            continue;
        }
        match sections.iter_mut().find(|(group, _)| *group == item.group) {
            Some((_, rows)) => rows.push(i),
            None => sections.push((item.group.as_str(), vec![i])),
        }
    }
    let bare = sections.len() == 1;
    let last = sections.len().saturating_sub(1);
    let mut lines = Vec::with_capacity(items.len() + sections.len());
    for (s, (_, rows)) in sections.iter().enumerate() {
        if !bare {
            lines.push(Line::Header(rows[0]));
        }
        let size = rows.len();
        for (n, &i) in rows.iter().enumerate() {
            let above = if n == 0 && bare { BARE_PT } else { GAP };
            let under = if n + 1 == size && s != last { SECTION_PB } else { 0.0 };
            lines.push(Line::Row { i, n: n + 1, size, above, under });
        }
    }
    lines
}

/// Everything the list needs to build its lines.
struct List<S> {
    key: String,
    items: Vec<PaletteItem>,
    row_of: RowOf<S>,
    lit: Option<String>,
    empty: String,
    on_pick: Option<Pick<S>>,
    on_point: Option<Point<S>>,
    memo_version: u64,
}

impl<S: 'static> List<S> {
    /// The list, in its sections, and its height. Only the lines near sight are built, the
    /// section header over the rows in sight holds the top.
    fn build(self, t: Theme) -> (El, f32) {
        let p = t.p;
        let key = self.key;
        if self.items.is_empty() {
            let line = text(self.empty).font(ROW_TEXT).color(p.muted);
            let empty = col().key(format!("{key}-empty")).role("status").w_full().h(EMPTY_H).center().child(line);
            return (col().key(format!("{key}-list")).w_full().child(empty), EMPTY_H);
        }
        let lines = lines(&self.items);
        let h = FOOT + lines.iter().map(Line::height).sum::<f32>();
        let keys: Rc<Vec<String>> = Rc::new(lines.iter().map(|l| l.key(&key, &self.items)).collect());
        let headers: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| matches!(l, Line::Header(_))).map(|(n, _)| n).collect();
        let mut version = DefaultHasher::new();
        keys.hash(&mut version);
        let (items, lines, pal) = (Rc::new(self.items), Rc::new(lines), *p);
        let (row_of, lit, on_pick, on_point, memo_version) = (self.row_of, self.lit, self.on_pick, self.on_point, self.memo_version);
        let (row_keys, key_of) = (keys.clone(), key.clone());
        // The closure outlives the theme's borrow of the palette: it keeps a copy.
        let (kit, hair, density) = (t.k, t.hair, t.density);
        let out = col()
            .key(format!("{key}-list"))
            .w_full()
            .px(INSET)
            .pb(FOOT)
            .growth(GrowthSpec::default())
            .virtual_rows(
                keys.len(),
                GAP + ROW_H,
                move |_: &S, n| row_keys[n].clone().into(),
                move |s: &S, n| {
                    let t = Theme { p: &pal, k: kit, hair, density };
                    match lines[n] {
                        // For a reader each row says its place in its section; the header is only a picture.
                        Line::Header(i) => row()
                            .w_full()
                            .h(HEADER_H)
                            .pt(HEADER_PT)
                            .pb(HEADER_PB)
                            .px(HEADER_PX)
                            .fill(pal.bg_base)
                            .sticky_top(0.0)
                            .a11y_hidden()
                            .child(text(items[i].header.clone()).font(HEADER).color(pal.faint)),
                        Line::Row { i, n, size, above, under } => {
                            let item = &items[i];
                            let lit = lit.as_deref() == Some(item.id.as_str());
                            let data = row_of(s, i);
                            let hooks = Hooks { pick: on_pick.clone(), point: on_point.clone(), version: memo_version };
                            col().w_full().pt(above).pb(under).child(memo_row(t, &key_of, &item.id, &data, lit, (n, size), hooks))
                        }
                    }
                },
            )
            .virtual_rows_version(version.finish())
            .virtual_sticky_headers(headers);
        (out, h)
    }
}

/// A row's callbacks.
struct Hooks<S> {
    pick: Option<Pick<S>>,
    point: Option<Point<S>>,
    /// What they capture ([`CommandPalette::memo_version`]).
    version: u64,
}

/// A row is rebuilt only when what it draws changes.
fn memo_row<S: 'static>(t: Theme, key: &str, id: &str, data: &PaletteRow, lit: bool, place: (usize, usize), hooks: Hooks<S>) -> El {
    let p = t.p;
    let mut v = DefaultHasher::new();
    (id, data, lit, place, hooks.version, p.theme, p.generation, p.dark, p.forced, orcflow_i18n::locale().id()).hash(&mut v);
    // The memo's id is the row's key.
    rune::memo(format!("{key}-row-{id}"), v.finish(), || option(t, id, data, lit, hooks).position_in_set(place.0, place.1))
}

/// A row: 32 tall, 8 and 6 in, 6 pt corners, the hover overlay while lit (an edge too in a
/// contrast theme), its title and at its end its keycaps, or where a setting is.
fn option<S: 'static>(t: Theme, id: &str, line: &PaletteRow, lit: bool, hooks: Hooks<S>) -> El {
    #[cfg(test)]
    tests::BUILDS.with(|n| n.set(n.get() + 1));
    let p = t.p;
    let title = text(line.title.clone())
        .font(ROW_TEXT)
        .color(p.text)
        .spans(accent_spans(&line.marks, p.accent))
        .truncate_fade()
        .grow(1.0)
        .shrink()
        .min_w(0.0);
    let keys = (!line.caps.is_empty()).then(|| keycaps(p, &line.caps));
    let place = line.place.clone().map(|w| text(w).key("place").font(t.font(TextRole::Description)).color(p.muted));
    let mut option = row()
        .role("option")
        .label(line.title.clone())
        .focus_selected(lit)
        .w_full()
        .h(ROW_H)
        .pl(ROW_PL)
        .pr(ROW_PR)
        .gap(ROW_GAP)
        .radius(RADIUS.md)
        .center_y()
        .fill(if lit { p.hover } else { Color::TRANSPARENT })
        .border(if lit && p.forced { LIT_EDGE } else { 0.0 }, p.text)
        .transition(Transition::none())
        .motion(Spring::NONE);
    if let Some(f) = hooks.point {
        let id = id.to_owned();
        option = option.on_pointer_move_local(move |s: &mut S, ev: PointerEvent, tx: &mut Tx| f(s, &id, ev, tx));
    }
    if let Some(f) = hooks.pick {
        let id = id.to_owned();
        option = option.on_press_tx(move |s: &mut S, tx: &mut Tx| f(s, &id, tx));
    }
    option.child(title).children(keys).children(place)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::elements::testing::{Layered, Mounted, a11y, both, click, info, inside, mount, mount_layered};

    thread_local! {
        /// How many row elements this thread built: a memoized row is built once.
        pub(super) static BUILDS: Cell<usize> = const { Cell::new(0) };
    }

    const WIN: [f32; 2] = [480.0, 360.0];

    fn items(n: usize) -> Vec<PaletteItem> {
        (0..n)
            .map(|i| if i < 2 { PaletteItem::new(format!("r{i}"), "one", "First") } else { PaletteItem::new(format!("r{i}"), "two", "Second") })
            .collect()
    }

    fn data(_: &Mounted, i: usize) -> PaletteRow {
        match i {
            0 => PaletteRow::new("Toggle sidebar").marks(vec![(0, 3)]).caps(vec!["⌘".into(), "B".into()]),
            1 => PaletteRow::new("Zoom in"),
            _ => PaletteRow::new(format!("Command {i}")).place("Settings"),
        }
    }

    fn palette(t: Theme<'static>, n: usize, lit: Option<&str>) -> CommandPalette<Mounted> {
        let edit = TextEdit::new("tog");
        CommandPalette::new("pal").input(search_input(t, &edit, "Search")).rows(items(n), data).lit(lit.map(str::to_owned)).window(WIN)
    }

    fn three(t: Theme<'static>) -> El {
        palette(t, 3, Some("r1"))
            .on_pick(|s: &mut Mounted, id: &str, _: &mut Tx| s.log.push(if id == "r0" { "pick r0" } else { "pick other" }))
            .on_point(|s: &mut Mounted, id: &str, _, _: &mut Tx| s.log.push(if id == "r2" { "point r2" } else { "point other" }))
            .card(t)
    }

    fn none(t: Theme<'static>) -> El {
        palette(t, 0, None).empty("Nothing found").card(t)
    }

    fn one_section(t: Theme<'static>) -> El {
        CommandPalette::<Mounted>::new("pal").rows(vec![PaletteItem::new("a", "g", "G"), PaletteItem::new("b", "g", "G")], data).window(WIN).card(t)
    }

    fn has(rt: &rune::Runtime<Mounted>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
    }

    #[test]
    fn overlay_palette_keys_and_names_its_parts() {
        for t in both() {
            let rt = mount(t, three);
            for key in ["pal", "pal-field", "pal-input", "pal-search", "pal-divider", "pal-scroll", "pal-list"] {
                assert!(has(&rt, key), "{key}");
            }
            let dialog = info(&rt, "pal");
            assert_eq!((dialog.role, dialog.label.as_deref()), ("dialog", Some("Command palette")));
            let list = info(&rt, "pal-scroll");
            assert_eq!((list.role, list.label.as_deref()), ("listbox", Some("Command palette")));
            assert_eq!(info(&rt, "pal-input").label.as_deref(), Some("Search"), "the field is named by its placeholder");
        }
    }

    #[test]
    fn overlay_palette_rows_and_headers_are_keyed_and_named() {
        for t in both() {
            let rt = mount(t, three);
            for key in ["pal-section-one", "pal-section-two", "pal-line-r0", "pal-line-r1", "pal-line-r2", "pal-row-r0", "pal-row-r1", "pal-row-r2"] {
                assert!(has(&rt, key), "{key}");
            }
            let row = info(&rt, "pal-row-r0");
            assert_eq!((row.role, row.label.as_deref(), row.rect[3]), ("option", Some("Toggle sidebar"), ROW_H));
            assert_eq!(info(&rt, "pal-row-r2").label.as_deref(), Some("Command 2"));
            // A header is only a picture: each row says its place in its section.
            assert!(a11y(&rt, "pal-section-one").is_none() && a11y(&rt, "pal-section-two").is_none());
            let node = a11y(&rt, "pal-row-r1").expect("the row is in the tree");
            assert_eq!(node["position"].as_u64(), Some(2), "second of its section");
            assert_eq!(node["name"].as_str(), Some("Zoom in"));
            let header = info(&rt, "pal-section-two");
            assert_eq!(header.rect[3], HEADER_H);
        }
    }

    #[test]
    fn overlay_palette_a_lone_section_has_no_header() {
        let rt = mount(both()[0], one_section);
        assert!(!has(&rt, "pal-section-g") && has(&rt, "pal-row-a") && has(&rt, "pal-row-b"));
        let (list, row) = (info(&rt, "pal-list"), info(&rt, "pal-row-a"));
        assert_eq!(row.rect[1] - list.rect[1], BARE_PT, "its first row sits 4 under the hairline");
    }

    #[test]
    fn overlay_palette_lights_one_row() {
        for t in both() {
            let rt = mount(t, three);
            let (lit, other) = (info(&rt, "pal-row-r1"), info(&rt, "pal-row-r0"));
            assert_eq!(lit.fill, t.p.hover);
            assert_eq!(other.fill, Color::TRANSPARENT);
            assert!(lit.item_selected && !other.item_selected);
            let input = a11y(&rt, "pal-input").expect("the field is in the tree");
            assert_eq!(input["activeDescendant"].as_str(), Some("pal-row-r1"), "the lit row is the field's active descendant");
        }
    }

    #[test]
    fn overlay_palette_the_matched_letters_take_the_accent() {
        for t in both() {
            let accent = t.p.accent;
            assert_eq!(accent_spans(&[(0, 3), (5, 6)], accent), [Span::new(0, 3).color(accent), Span::new(5, 6).color(accent)]);
            assert!(accent_spans(&[], accent).is_empty());
        }
    }

    #[test]
    fn overlay_palette_a_row_ends_in_its_keycaps_or_its_place() {
        let rt = mount(both()[0], three);
        let keys = inside(&rt, "pal-row-r0", "keys");
        assert!(keys.rect[0] > info(&rt, "pal-row-r0").rect[0] + info(&rt, "pal-row-r0").rect[2] / 2.0, "at the row's end");
        assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("keys") && e.path.starts_with(&info(&rt, "pal-row-r1").path)));
        assert_eq!(inside(&rt, "pal-row-r2", "place").text.as_deref(), Some("Settings"));
    }

    #[test]
    fn overlay_palette_says_so_when_nothing_is_found() {
        for t in both() {
            let rt = mount(t, none);
            let empty = info(&rt, "pal-empty");
            assert_eq!((empty.role, empty.rect[3]), ("status", EMPTY_H));
            assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Nothing found")));
            assert!(!rt.elements().iter().any(|e| e.role == "option"));
            assert_eq!(info(&rt, "pal").rect[3], HEAD_H + EMPTY_H);
            assert!(a11y(&rt, "pal-input").is_some_and(|n| n.get("activeDescendant").is_none()), "no row to be active");
        }
    }

    #[test]
    fn overlay_palette_picking_a_row_fires_on_pick_with_its_id() {
        for t in both() {
            let mut rt = mount(t, three);
            click(&mut rt, "pal-row-r0");
            assert_eq!(rt.state.log.last(), Some(&"pick r0"), "{:?}", rt.state.log);
        }
    }

    #[test]
    fn overlay_palette_a_pointer_over_a_row_fires_on_point_with_its_id() {
        let mut rt = mount(both()[0], three);
        let r = info(&rt, "pal-row-r2").rect;
        rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.frame(0.0);
        assert!(rt.state.log.contains(&"point r2"), "{:?}", rt.state.log);
    }

    thread_local! {
        /// What the next build's pick callback captures, and which row it lights.
        static WORD: Cell<&'static str> = const { Cell::new("a") };
        static LIT: Cell<Option<&'static str>> = const { Cell::new(None) };
    }

    fn captured(t: Theme<'static>) -> El {
        let word = WORD.with(Cell::get);
        palette(t, 3, None)
            .memo_version(if word == "a" { 1 } else { 2 })
            .on_pick(move |s: &mut Mounted, _: &str, _: &mut Tx| s.log.push(word))
            .card(t)
    }

    fn rebuild<S: 'static>(rt: &mut rune::Runtime<S>) {
        rt.update(|_, tx| tx.instant());
        rt.frame(0.0);
    }

    #[test]
    fn overlay_palette_a_row_picks_with_the_callbacks_of_its_memo_version() {
        WORD.with(|w| w.set("a"));
        let mut rt = mount(both()[0], captured);
        click(&mut rt, "pal-row-r0");
        WORD.with(|w| w.set("b"));
        rebuild(&mut rt);
        click(&mut rt, "pal-row-r0");
        assert_eq!(rt.state.log, ["a", "b"], "a new version rebuilds the row with the new callback");
    }

    #[test]
    fn overlay_palette_a_row_redraws_when_it_is_lit_or_the_theme_flips() {
        fn view(t: Theme<'static>) -> El {
            palette(t, 3, LIT.with(Cell::get)).card(t)
        }
        let [light, dark] = both();
        LIT.with(|l| l.set(Some("r0")));
        let mut rt = mount(light, view);
        assert_eq!(info(&rt, "pal-row-r0").fill, light.p.hover);
        LIT.with(|l| l.set(Some("r1")));
        rebuild(&mut rt);
        assert_eq!((info(&rt, "pal-row-r0").fill, info(&rt, "pal-row-r1").fill), (Color::TRANSPARENT, light.p.hover), "the light moved");
        rt.update(|s, _| s.t = dark);
        rt.frame(0.0);
        assert_eq!(info(&rt, "pal-row-r1").fill, dark.p.hover, "the theme flipped");
    }

    #[test]
    fn overlay_palette_a_group_is_one_section_and_an_id_one_row() {
        let items = vec![
            PaletteItem::new("a", "g1", "One"),
            PaletteItem::new("b", "g2", "Two"),
            PaletteItem::new("c", "g1", "One"),
            PaletteItem::new("a", "g2", "Two"),
        ];
        let lines = lines(&items);
        let keys: Vec<String> = lines.iter().map(|l| l.key("pal", &items)).collect();
        assert_eq!(keys, ["pal-section-g1", "pal-line-a", "pal-line-c", "pal-section-g2", "pal-line-b"], "first come, together, once");
        assert!(matches!(lines[2], Line::Row { i: 2, n: 2, size: 2, .. }), "c is second of two in its section");
    }

    #[test]
    fn overlay_palette_a_row_is_built_once_while_what_it_draws_holds() {
        let mut rt = mount(both()[0], three);
        let built = BUILDS.with(Cell::get);
        assert!(built >= 3, "the rows in sight are built: {built}");
        for _ in 0..4 {
            rt.update(|_, _| {});
            rt.frame(0.016);
        }
        assert_eq!(BUILDS.with(Cell::get), built, "a frame rebuilds none");
    }

    fn few(s: &Layered, layer: &mut Vec<El>) -> El {
        modal_palette(s, layer, 2)
    }

    fn many(s: &Layered, layer: &mut Vec<El>) -> El {
        modal_palette(s, layer, 40)
    }

    fn modal_palette(s: &Layered, layer: &mut Vec<El>, n: usize) -> El {
        let rows = move |_: &Layered, i: usize| PaletteRow::new(format!("Command {i}"));
        CommandPalette::<Layered>::new("pal")
            .rows(items(n), rows)
            .window(WIN)
            .on_close(|s: &mut Layered, _: &mut Tx| s.log.push("close"))
            .build(s.t, layer);
        rune::el().key("page").size(10.0, 10.0)
    }

    #[test]
    fn overlay_palette_is_a_680_card_clamped_to_the_window_with_its_top_edge_kept() {
        for t in both() {
            let (few, many) = (mount_layered(t, few), mount_layered(t, many));
            for rt in [&few, &many] {
                let card = info(rt, "pal");
                assert_eq!(card.rect[2], SIZE.width(WIN[0]), "the window less 32, under the 680 preset");
                assert_eq!(card.rect[2], 448.0);
                assert_eq!(card.rect[1], SIZE.top(WIN[1]), "its top edge is where its full height puts it");
                assert_eq!(card.radius, CARD_RADIUS);
                assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("pal-scrim")) && has_key(rt, "pal-modal"));
            }
            assert!(info(&few, "pal").rect[3] < info(&many, "pal").rect[3], "a short list takes less");
            assert_eq!(info(&many, "pal").rect[3], SIZE.height(WIN[1]), "a long one takes the most");
        }
    }

    fn has_key(rt: &rune::Runtime<Layered>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
    }

    #[test]
    fn overlay_palette_a_long_list_builds_only_the_rows_near_sight() {
        let rt = mount_layered(both()[0], many);
        let rows = rt.elements().iter().filter(|e| e.role == "option").count();
        assert!(rows > 0 && rows < 40, "{rows}");
    }

    #[test]
    fn overlay_palette_sizes_are_tokens_and_sum_to_the_head() {
        assert_eq!(HEAD_H, 43.0);
        assert_eq!((HEADER_H, GAP, FOOT, INSET), (30.0, 2.0, 6.0, 6.0));
        assert_eq!(ROW_TEXT.line_px(), 16.0, "a row's title is a 16 line, not the kit's 20");
    }
}
