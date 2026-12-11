//! PreviewPalette: a picker of rows beside a preview of the lit one (hex's paste picker), a
//! card that floats over the window.
//!
//! ```ignore
//! PreviewPalette::new("clips", "Clipboard")
//!     .rows(clips.iter().map(|c| PreviewRow::new(&c.id, &c.text).kind("Text").age("2m").icon(&icons::OUTLINE_TEXT)))
//!     .highlighted(s.lit.as_deref())
//!     .preview(show(&clips[at]))
//!     .action("Paste", |s: &mut App, id: &str, _| s.paste(id))
//!     .action("Copy", |s: &mut App, id: &str, _| s.copy(id))
//!     .trailing(Link::new("Show all history").on_press(|s: &mut App, _| s.history()).build(t))
//!     .on_highlight(|s: &mut App, id: &str, _| s.lit = Some(id.to_owned()))
//!     .on_close(|s: &mut App, _| s.clips_open = false)
//!     .window(dialog_window(cx, s.zoom()))
//!     .build(t, layer)
//! ```
//!
//! Whether it is open, which row is lit and what the preview shows are the app's: build it only
//! while it is open, and give it the preview of the row it lit (an element, or none).
//!
//! - **Card**: [`CARD_W`] (720 pt) wide, less [`EDGE`] each side of a narrower window, centred on
//!   the window over the library's scrim. It grows in and leaves on the overlay motion tokens, as
//!   [`Modal`](sleipnir_ui::overlay::Modal) does, and is a modal: focus is trapped, a press outside
//!   and Escape ask the app to close ([`on_close`](PreviewPalette::on_close)). Without it the card
//!   is trapped and only the app's own controls close it.
//! - **Rail**: [`RAIL_W`] (300 pt) of [`PreviewRow`]s, [`ROWS`] tall and scrolling when there are
//!   more. A row is a lead (an icon on a tile, or the app's thumbnail held to [`LEAD_W`] ×
//!   [`LEAD_H`]), the first words of its title on one line, and under it `kind · age`. The lit
//!   row is on `layer_02`; a press on a row asks the app to light it. The rows are Rune's
//!   growth stack, windowed and revealing its selected row (as the sidebar's `reveal`): the lit
//!   row is scrolled into view when the card opens and whenever the app changes it, from a key,
//!   a press or its own state, and only rows more than eight viewports away go unbuilt. The app
//!   still hands over every row each build, so give it a recent few, not a whole history.
//! - **Preview**: after a hairline, the element the app gives, then up to three actions, each
//!   called with the lit row's id. The first is the primary, a contrast button that
//!   draws last, at the trailing edge; the others are neutral. A fourth
//!   is ignored.
//! - **Footer**: key hints as the library's [`Kbd`] chips, ↑↓ Move, ↵ the primary's label (none
//!   without actions) and esc Close, then, at the trailing edge, whatever the app passes to
//!   [`trailing`](PreviewPalette::trailing) (a ghost link, which the card makes press on Return).
//! - **Keys**: Up and Down move the light by one, clamped at the ends ([`step`]), through
//!   [`on_highlight`](PreviewPalette::on_highlight), (the rail then reveals the new row); Enter runs
//!   the primary for the lit row, unless focus is on another action or the trailing link, which
//!   take their own Return. They work wherever focus is inside the card. A key with any modifier
//!   (Shift included) is left alone.
//! - **Focus**: the card opens with focus on the rail's list (the rows are not Tab stops), so the
//!   lit row is its active descendant and a screen reader hears the light move; the list draws
//!   no focus ring of its own, the lit row being the mark. Tab goes on to the other actions, the
//!   primary (last) and the trailing element, and round.
//! - **Empty**: with no rows the rail says `blocks.palette.empty` ("Nothing here yet"), the actions
//!   and the ↵ hint are not drawn, and the keys have nothing to do but Escape.
//! - **Accessibility**: the card is a `dialog` named by the title given to `new`; the rail's list a
//!   `listbox` of the same name, focused, whose active descendant is the lit row; a row an `option` named by
//!   its words, described by its `kind · age`, in its place in the set, selected when lit. The
//!   texts and the lead inside a row, and the key hints, are out of the tree.
//!
//! Keys: `<key>` is the card, `<key>-scrim` and `<key>-modal` the layer; `-content`, `-body`,
//! `-rail` (the scroll), `-list`, `-empty`, `-divider` (between rail and preview), `-preview`,
//! `-detail` (the app's element), `-actions` with `-action-0` (the primary), `-action-1` and
//! `-action-2`, `-rule` (over the footer), `-footer`, `-hints` with `-hint-move`, `-hint-primary`
//! and `-hint-close` (each with `-label`) and `-trailing`. A row is `<key>-row-<id>`, with `-lead`,
//! `-title` and `-meta` after it, so no id can take a part's key; a repeated id keeps its first
//! row. As with every keyed part, an id that ends in a part's name can meet another row's part:
//! keep ids plain.

use std::rc::Rc;

use rune::{Color, El, GROWTH, GrowthSpec, Icon, Key, KeyEvent, Spring, SpringPair, Transition, Tx, col, edge, el, row};
use sleipnir_ui::elements::icon_tile::{IconTile, TILE_MD, TILE_SM};
use sleipnir_ui::elements::{Button, ButtonVariant, Kbd};
use sleipnir_ui::foundations::radius::inner;
use sleipnir_ui::foundations::{Elevation, METRICS, RADIUS, SPACE, TextRole, Theme, motion};
use sleipnir_ui::icons;
use sleipnir_ui::layout::ScrollArea;
use sleipnir_ui::overlay::modal::{DEFAULT_WINDOW, EXIT_RATIO};
use sleipnir_ui::widgets::modal;

/// The card's width, and the rail's within it (hex's 720 and 300).
pub const CARD_W: f32 = 720.0;
pub const RAIL_W: f32 = 300.0;
/// How many rows the rail shows at once; the card is this tall whatever it holds, so the
/// preview does not move as the light does.
pub const ROWS: usize = 8;
/// What a card leaves clear of its window's edge, each side.
pub const EDGE: f32 = SPACE.lg;
/// A row's lead: a display's shape, as hex draws it (an icon's tile is as tall, centred).
pub const LEAD_W: f32 = TILE_MD;
pub const LEAD_H: f32 = TILE_SM;
/// The most actions a card draws.
pub const MAX_ACTIONS: usize = 3;

/// The card's corners, and what it keeps between its edge and the rows: the rows' corners are
/// what is left of the card's, inside the inset.
const CARD_RADIUS: f32 = 12.0;
const INSET: f32 = SPACE.xs + SPACE.xxs;
const _: () = assert!(inner(CARD_RADIUS, INSET) == RADIUS.md);
/// A row: its height, its sides, the gap to its lead, and the gap between rows.
const ROW_H: f32 = METRICS.item_h;
const ROW_PX: f32 = SPACE.md;
const ROW_GAP: f32 = SPACE.xxs;
/// A row's title to its kind and age.
const COPY_GAP: f32 = SPACE.xxs;
/// The footer's height, and the gaps between its hints and inside one.
const FOOTER_H: f32 = SPACE.xxl + SPACE.xs;
const HINTS_GAP: f32 = SPACE.md;
const HINT_GAP: f32 = SPACE.xs;
/// The rail's rows all show, so the rail is as tall as this many rows and their gaps.
const BODY_H: f32 = 2.0 * INSET + ROWS as f32 * ROW_H + (ROWS as f32 - 1.0) * ROW_GAP;
/// How far past the rail's viewport, in viewports, and past its edge, the rows stay built.
const OVERSCAN: (f32, f32) = (8.0, 4.0);
/// Between a kind and an age.
const SEPARATOR: &str = " · ";
/// The keys of the hints: Up and Down, Return, Escape.
const MOVE_KEYS: [&str; 2] = ["↑", "↓"];
const ENTER_KEY: &str = "↵";
const ESCAPE_KEY: &str = "esc";
/// The primary action's look, and the others'.
const PRIMARY: ButtonVariant = ButtonVariant::Contrast;
const OTHER: ButtonVariant = ButtonVariant::Neutral;

/// The row `delta` rows from `at` among `len`, held to the first and the last: the light's move
/// for Up (`-1`) and Down (`1`). An `at` past the end counts as the last; no rows give 0. Pure.
pub fn step(at: usize, delta: isize, len: usize) -> usize {
    match len {
        0 => 0,
        _ => at.min(len - 1).saturating_add_signed(delta).min(len - 1),
    }
}

/// A title as the rail reads it: its words on one line, or `kind` when it has none.
fn one_line(title: &str, kind: &str) -> String {
    let words = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.is_empty() { kind.to_owned() } else { words }
}

/// `kind · age`, or whichever of the two there is.
fn meta_line(kind: &str, age: &str) -> String {
    [kind, age].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(SEPARATOR)
}

/// The card's width and the rail's height in a window `win`: the card's own, or what the window
/// holds less [`EDGE`] each side, and the rows' height, or what is left under the footer.
fn card_size(win: [f32; 2]) -> (f32, f32) {
    let w = (win[0] - 2.0 * EDGE).clamp(0.0, CARD_W);
    let body = (win[1] - 2.0 * EDGE - FOOTER_H).clamp(0.0, BODY_H);
    (w, body)
}

/// What leads a row.
enum Lead {
    Icon(&'static Icon),
    Thumbnail(El),
}

/// One row of the rail: `PreviewRow::new("clip-4", "Meeting notes").kind("Text").age("2m")
/// .icon(&icons::OUTLINE_TEXT)`. (Not `PaletteRow`: that is the command palette's.)
pub struct PreviewRow {
    id: String,
    title: String,
    kind: String,
    age: String,
    lead: Lead,
}

impl PreviewRow {
    /// `id` keys the row and is what the callbacks are given; `title` is its words, however long
    /// and on however many lines (the rail shows the first, on one line).
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self { id: id.into(), title: title.into(), kind: String::new(), age: String::new(), lead: Lead::Icon(&icons::FILE_DOCUMENT) }
    }

    /// What it is ("Text", "Link"), the first part of its second line. The app's words.
    pub fn kind(mut self, kind: impl Into<String>) -> Self {
        self.kind = kind.into();
        self
    }

    /// How old it is ("2m"), the last part of its second line. The app's words.
    pub fn age(mut self, age: impl Into<String>) -> Self {
        self.age = age.into();
        self
    }

    /// An icon on a tile leads the row (the default is a document).
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.lead = Lead::Icon(icon);
        self
    }

    /// A picture leads the row, held to [`LEAD_W`] × [`LEAD_H`] with a hairline edge.
    pub fn thumbnail(mut self, thumbnail: El) -> Self {
        self.lead = Lead::Thumbnail(thumbnail);
        self
    }
}

/// Makes an element run the app's callback with a row's id.
type Wire = Rc<dyn Fn(El, &str) -> El>;
/// Makes the card take Return as the primary: the id, and the keys of what has a Return of its own.
type EnterWire = Rc<dyn Fn(El, &str, Rc<[String]>) -> El>;

/// A labelled action, once the app's state type is closed over.
struct Action {
    label: String,
    press: Wire,
    enter: EnterWire,
}

/// What the arrow keys need to know of the rail.
struct Nav {
    ids: Vec<String>,
    at: usize,
}

/// How the app hears of the light moving, by a press or a key.
struct Light {
    press: Wire,
    keys: Box<dyn Fn(El, Nav) -> El>,
}

/// A key with no modifier: a modified one is left alone.
fn plain(ev: &KeyEvent) -> bool {
    !(ev.mods.shift || ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.logo)
}

/// `PreviewPalette::new("clips", "Clipboard").rows(..).highlighted(..).preview(..).action(..)
/// .build(t, layer)`.
pub struct PreviewPalette {
    key: String,
    title: String,
    rows: Vec<PreviewRow>,
    highlighted: Option<String>,
    preview: Option<El>,
    actions: Vec<Action>,
    trailing: Option<El>,
    window: [f32; 2],
    light: Option<Light>,
    close: Option<Rc<dyn Fn(El) -> El>>,
}

impl PreviewPalette {
    /// The card keyed `key` (its parts are keyed from it), a dialog named `title`.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            rows: Vec::new(),
            highlighted: None,
            preview: None,
            actions: Vec::new(),
            trailing: None,
            window: DEFAULT_WINDOW,
            light: None,
            close: None,
        }
    }

    /// The next row, unless one with its id is already in.
    pub fn row(mut self, row: PreviewRow) -> Self {
        if self.rows.iter().all(|r| r.id != row.id) {
            self.rows.push(row);
        }
        self
    }

    pub fn rows(self, rows: impl IntoIterator<Item = PreviewRow>) -> Self {
        rows.into_iter().fold(self, Self::row)
    }

    /// The id of the row lit: the app's state. The first row is lit when this is `None` or names
    /// no row.
    pub fn highlighted(mut self, id: Option<&str>) -> Self {
        self.highlighted = id.map(str::to_owned);
        self
    }

    /// The lit row's preview, drawn after the hairline over the actions.
    pub fn preview(mut self, preview: El) -> Self {
        self.preview = Some(preview);
        self
    }

    /// The next action, a button named `label` that runs `f` with the lit row's id. The first is
    /// the primary (Enter runs it); after [`MAX_ACTIONS`] they are ignored.
    pub fn action<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        if self.actions.len() == MAX_ACTIONS {
            return self;
        }
        let f = Rc::new(f);
        let on_press = Rc::clone(&f);
        self.actions.push(Action {
            label: label.into(),
            press: Rc::new(move |button: El, id: &str| {
                let (f, id) = (Rc::clone(&on_press), id.to_owned());
                button.on_press(move |s: &mut S, tx: &mut Tx| f(s, &id, tx))
            }),
            enter: Rc::new(move |card: El, id: &str, own: Rc<[String]>| {
                let (f, id) = (Rc::clone(&f), id.to_owned());
                card.on_key_preview(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                    if ev.key != Key::Enter || !plain(ev) || own.iter().any(|k| tx.focus_within(k)) {
                        return false;
                    }
                    if !tx.key_repeat() {
                        tx.instant();
                        f(s, &id, tx);
                    }
                    true
                })
            }),
        });
        self
    }

    /// An element at the footer's trailing edge: a ghost link ("Show all history"), say. It has
    /// its own Return (the card makes it press on Return, and leaves Return to it).
    pub fn trailing(mut self, trailing: El) -> Self {
        self.trailing = Some(trailing.press_on_return());
        self
    }

    /// The window the card is laid out for, in points (`sleipnir_ui::widgets::dialog_window`):
    /// default [`DEFAULT_WINDOW`].
    pub fn window(mut self, window: [f32; 2]) -> Self {
        self.window = window;
        self
    }

    /// A row pressed, or Up or Down moved the light: `f` is handed the id of the row to light, to
    /// store as [`highlighted`](Self::highlighted). It is not called for the row already lit.
    pub fn on_highlight<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        let on_press = Rc::clone(&f);
        self.light = Some(Light {
            press: Rc::new(move |row: El, id: &str| {
                let (f, id) = (Rc::clone(&on_press), id.to_owned());
                row.on_press(move |s: &mut S, tx: &mut Tx| {
                    tx.instant();
                    f(s, &id, tx);
                })
            }),
            keys: Box::new(move |card: El, nav: Nav| {
                let f = Rc::clone(&f);
                card.on_key_preview(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                    let delta = match ev.key {
                        Key::Up => -1,
                        Key::Down => 1,
                        _ => return false,
                    };
                    if !plain(ev) || nav.ids.is_empty() {
                        return false;
                    }
                    let to = step(nav.at, delta, nav.ids.len());
                    if to != nav.at {
                        tx.instant();
                        // The rows' stack scrolls the new row into view when the app lights it.
                        f(s, &nav.ids[to], tx);
                    }
                    true
                })
            }),
        });
        self
    }

    /// Escape or a press outside the card: the app closes it.
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        self.close = Some(Rc::new(move |card: El| {
            let f = Rc::clone(&f);
            card.modal_tx(true, move |s: &mut S, tx: &mut Tx| f(s, tx))
        }));
        self
    }

    /// The card over its scrim, pushed onto the view's `layer`.
    pub fn build(self, t: Theme, layer: &mut Vec<El>) {
        let key = self.key.clone();
        let close = self.close.clone();
        let card = t.elevate(self.card(t), Elevation::Overlay);
        let card = match close {
            Some(close) => close(card),
            None => card.modal_trap(),
        };
        let springs = SpringPair::with_exit_ratio(motion::OVERLAY, EXIT_RATIO);
        let mut parts = modal(&key, t.p, card, None).into_iter();
        if let Some(scrim) = parts.next() {
            layer.push(scrim.a11y_hidden().transition(Transition::opacity().springs(springs)));
        }
        if let Some(centre) = parts.next() {
            layer.push(centre.transition(Transition::scale(motion::DIALOG_FROM).springs(springs)));
        }
    }

    fn card(self, t: Theme) -> El {
        let Self { key, title, rows, highlighted, preview, actions, trailing, window, light, close: _ } = self;
        let (w, body_h) = card_size(window);
        let at = highlighted.as_deref().and_then(|id| rows.iter().position(|r| r.id == id)).unwrap_or(0);
        let lit = rows.get(at).map(|r| r.id.clone());
        let ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();

        let rail = rail(t, &key, &title, rows, at, light.as_ref().map(|l| &l.press));
        let divider = el().key(format!("{key}-divider")).w(t.hair).h_full().fill(t.border_muted());
        let pane = pane(t, &key, preview, &actions, lit.as_deref());
        let body = row().key(format!("{key}-body")).w_full().h(body_h).child(rail).child(divider).child(pane);
        let rule = el().key(format!("{key}-rule")).w_full().h(t.hair).fill(t.border_muted());
        let primary = actions.first().filter(|_| lit.is_some()).map(|a| a.label.as_str());
        let footer = footer(t, &key, primary, trailing);
        let mut content = col().key(format!("{key}-content")).w_full().child(body).child(rule).child(footer);

        if let (Some(first), Some(id)) = (actions.first(), lit.as_deref()) {
            let own: Rc<[String]> = (1..actions.len()).map(|i| format!("{key}-action-{i}")).chain([format!("{key}-trailing")]).collect();
            content = (first.enter)(content, id, own);
        }
        let mut card = col()
            .key(key)
            .role("dialog")
            .label(title)
            .w(w)
            .radius(CARD_RADIUS)
            .fill(t.p.bg_base)
            .clip_soft(0.0)
            .transition(Transition::none())
            .motion(Spring::NONE)
            .child(content);
        if let Some(light) = light {
            card = (light.keys)(card, Nav { ids, at });
        }
        card
    }
}

/// The rail: the rows in a scroll, or the line that says there are none.
fn rail(t: Theme, key: &str, title: &str, rows: Vec<PreviewRow>, at: usize, press: Option<&Wire>) -> El {
    let viewport = col().w(RAIL_W).h_full().min_h(0.0);
    if rows.is_empty() {
        let line = t.typeset(TextRole::Description, sleipnir_i18n::t!("blocks.palette.empty").to_owned()).key(format!("{key}-empty")).role("status");
        return viewport.key(format!("{key}-rail")).center().child(line);
    }
    let size = rows.len();
    let mut list = col()
        .key(format!("{key}-list"))
        .role("listbox")
        .label(title)
        .w_full()
        .px(INSET)
        .py(INSET)
        .gap(ROW_GAP)
        // The list holds the card's focus and the lit row is its active descendant, so a screen
        // reader hears the light move; the list's own ring would only outline the rail.
        .focusable(true)
        .autofocus()
        .no_focus_ring()
        .active_descendant(format!("{key}-row-{}", rows[at].id))
        // Rune scrolls the lit row (`focus_selected`) into view on the first build and whenever it
        // changes, wherever the change came from; the layout is as without it.
        .growth(GrowthSpec { spring: GROWTH, edge: edge::NO_MASK })
        .virtualize(ROW_H)
        .virtual_overscan(OVERSCAN.0, OVERSCAN.1)
        .reveal_selected(true);
    for (n, r) in rows.into_iter().enumerate() {
        list = list.child(row_el(t, key, r, n == at, (n + 1, size), press));
    }
    ScrollArea::new(format!("{key}-rail"), list).build::<()>(t, viewport)
}

/// One row: its lead, its first words, and its kind and age under them.
fn row_el(t: Theme, key: &str, r: PreviewRow, lit: bool, place: (usize, usize), press: Option<&Wire>) -> El {
    let c = &t.k.c;
    let name = format!("{key}-row-{}", r.id);
    let title = one_line(&r.title, &r.kind);
    let meta = meta_line(&r.kind, &r.age);
    let mut copy = col().grow(1.0).shrink().min_w(0.0).gap(COPY_GAP);
    copy = copy.child(t.typeset(TextRole::Row, title.clone()).key(format!("{name}-title")).truncate().a11y_hidden());
    if !meta.is_empty() {
        copy = copy.child(t.typeset(TextRole::Description, meta.clone()).key(format!("{name}-meta")).truncate().a11y_hidden());
    }
    let mut line = row()
        .key(name.clone())
        .role("option")
        .label(title)
        .focus_selected(lit)
        .position_in_set(place.0, place.1)
        .w_full()
        .h(ROW_H)
        .px(ROW_PX)
        .gap(SPACE.md)
        .center_y()
        .radius(RADIUS.md)
        .fill(if lit { c.layer_02 } else { Color::TRANSPARENT })
        .hover(c.hover)
        .focusable(false)
        .child(lead(t, r.lead).key(format!("{name}-lead")))
        .child(copy);
    if !meta.is_empty() {
        line = line.description(meta);
    }
    match press {
        Some(press) if !lit => press(line, &r.id),
        _ => line,
    }
}

/// A row's lead: an icon on its tile, or the thumbnail held to the slot, in the same box.
fn lead(t: Theme, lead: Lead) -> El {
    let slot = el().size(LEAD_W, LEAD_H).center().a11y_hidden();
    match lead {
        Lead::Icon(icon) => slot.child(IconTile::new(icon).size(LEAD_H).build(t)),
        Lead::Thumbnail(picture) => {
            let rim = el().absolute(0.0, 0.0).size(LEAD_W, LEAD_H).radius(RADIUS.sm).border(t.hair, t.border_muted());
            slot.radius(RADIUS.sm).fill(t.k.c.layer_01).clip_soft(0.0).child(picture).child(rim)
        }
    }
}

/// The preview: the app's element over the actions, the primary last.
fn pane(t: Theme, key: &str, preview: Option<El>, actions: &[Action], lit: Option<&str>) -> El {
    let detail = col().key(format!("{key}-detail")).w_full().grow(1.0).shrink().min_h(0.0).clip_soft(0.0).children(preview);
    let pane =
        col().key(format!("{key}-preview")).grow(1.0).shrink().min_w(0.0).h_full().px(METRICS.row_px).py(METRICS.row_px).gap(SPACE.md).child(detail);
    let Some(id) = lit.filter(|_| !actions.is_empty()) else { return pane };
    // Tab order is draw order: the others, then the primary last, at the trailing edge.
    let order = (1..actions.len()).chain([0]);
    let buttons = order.map(|i| {
        let a = &actions[i];
        let button = Button::new(a.label.clone()).variant(if i == 0 { PRIMARY } else { OTHER }).build(t.k).key(format!("{key}-action-{i}"));
        // A button presses on Space; the others take Return when they have it (the card leaves
        // it to them).
        let button = if i == 0 { button } else { button.press_on_return() };
        (a.press)(button, id)
    });
    // The row wraps in a narrow window, the primary still last.
    pane.child(row().key(format!("{key}-actions")).w_full().gap(SPACE.sm).center_y().flex_wrap().justify_end().children(buttons))
}

/// The footer: the keys, then the app's trailing element.
fn footer(t: Theme, key: &str, primary: Option<&str>, trailing: Option<El>) -> El {
    let hint = |name: &str, keys: &[&str], label: String| {
        let part = format!("{key}-hint-{name}");
        row()
            .key(part.clone())
            .gap(HINT_GAP)
            .center_y()
            .child(Kbd::new(keys).build(t))
            .child(t.typeset(TextRole::Meta, label).key(format!("{part}-label")))
    };
    let mut hints = row().key(format!("{key}-hints")).gap(HINTS_GAP).center_y().a11y_hidden();
    hints = hints.child(hint("move", &MOVE_KEYS, sleipnir_i18n::t!("blocks.palette.move").to_owned()));
    if let Some(label) = primary {
        hints = hints.child(hint("primary", &[ENTER_KEY], label.to_owned()));
    }
    hints = hints.child(hint("close", &[ESCAPE_KEY], sleipnir_i18n::t!("blocks.palette.close").to_owned()));
    let trailing = trailing.map(|e| row().key(format!("{key}-trailing")).center_y().child(e));
    row().key(format!("{key}-footer")).w_full().h(FOOTER_H).px(METRICS.row_px).center_y().child(hints).child(el().grow(1.0)).children(trailing)
}

#[cfg(test)]
mod tests;
