//! Suggestions: the list that opens over the composer as `@` or `/` is typed.
//!
//! Rune-kit's `PopupList` on our tokens, anchored above the composer's box: its width, 8 pt over
//! it ([`SUGGEST_GAP`]), at most [`SUGGEST_MAX_H`] tall (whole rows and a peek of the next, so
//! a longer list shows it scrolls). Rows are an optional icon, the label, the muted detail
//! (a file's folder, a command's description) and the keys that run it as [`Kbd`] chips. The
//! popup takes no focus: typing stays in the field, whose `Composer::on_key` steers the list
//! with [`route`](super::route).
//!
//! Stateless: the app holds which list is open, the highlight and the results (D22). It
//! builds the list only while one is open:
//!
//! ```ignore
//! let trigger = Trigger::of(&s.draft);                       // the @ or / at the caret
//! if let Some(open) = trigger.filter(|_| !s.dismissed) {
//!     let kept = filter(&s.items(open.kind), &open.query);
//!     Suggestions::new("suggest", "chat-composer")
//!         .kind(open.kind)
//!         .items(kept)
//!         .active(Some(s.active))
//!         .searching(s.searching)
//!         .on_pick(|s: &mut App, id, tx| s.pick(id, tx))
//!         .on_active(|s: &mut App, i| s.active = i)
//!         .on_close(|s: &mut App| s.dismissed = true)
//!         .build(t, layer);
//! }
//! ```
//!
//! - **Anchor**: the composer's box, keyed `<composer>-box`; the width is that box's, read when
//!   the list is built (a view re-runs as the box resizes), [`SUGGEST_W`] until it has laid out
//!   or with [`width`](Suggestions::width).
//! - **Heading**: `Mentions` or `Commands` ([`Kind`]) names the list (a `listbox`); each row is
//!   an `option` named by its label (a command's with its `/`) and described by its detail.
//! - **Empty**: `No matches` when nothing is left. While the app [`searching`](Suggestions::searching)
//!   (a file search it started has not answered) a last, dimmed row says `Searching`; the rows
//!   listed meanwhile stay, so the list keeps its height. It is never highlighted or picked.
//! - **Pointer**: a press on a row picks it, hovering one highlights it, a press outside closes
//!   (on_close): the kit's scrim over the window.
//! - **Reduce Motion**: the kit's list opens and closes on the overlay's motion token, which
//!   rests under Reduce motion.
//!
//! Keyed from `key` by the kit: `<key>-scrim`, `<key>-content`, `<key>-option-<id>` for each
//! row. Called with `.build(t, layer)`, which pushes onto the page's overlay layer.
//!
//! Ported from opencode-rune's `features/composer-input/src/suggestions/popover.rs` (MIT, see
//! `NOTICE`) as behaviour only: the shape (rows of icon, label, muted detail and keys, whole rows
//! and a peek) over the kit's `PopupList`. Not ported: its search field pinned in the popover, its
//! popover chrome and its height held while the timeline above shrinks.

use std::any::Any;
use std::rc::Rc;

use rune::{El, Tx, col, icon};
use rune_kit::{Placement, PopupItem, PopupList, popover, scrim};
use sleipnir_i18n::t;
use sleipnir_ui::elements::Kbd;
use sleipnir_ui::foundations::{METRICS, SPACE, Theme};

use super::filter::Item;
use super::trigger::Kind;
use crate::card::plain::{LINE_MAX, one_line_max};

/// A row's height: the kit's popup row.
pub const SUGGEST_ROW_H: f32 = 28.0;
/// The rows that show whole before the list scrolls.
pub const SUGGEST_ROWS: usize = 8;
/// How much of the next row shows under the last whole one: half, enough to say there is more.
const PEEK: f32 = SUGGEST_ROW_H / 2.0;
/// The list's tallest viewport: [`SUGGEST_ROWS`] whole rows and a peek.
pub const SUGGEST_MAX_H: f32 = SUGGEST_ROWS as f32 * SUGGEST_ROW_H + PEEK;
/// Between the list and the composer's box.
pub const SUGGEST_GAP: f32 = SPACE.sm;
/// The list's width until the composer's box has laid out and said its own.
pub const SUGGEST_W: f32 = 480.0;
/// Between the list's edge and its rows.
const PAD: f32 = SPACE.xs;
/// The id of the `Searching` row: no item of the app's has it.
const SEARCHING_ID: &str = "\u{1}searching";

type PickFn<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;
type ActiveFn<S> = Rc<dyn Fn(&mut S, usize)>;
type CloseFn<S> = Rc<dyn Fn(&mut S)>;
/// Builds the list for one state type: the first callback set picks it.
type Assemble = for<'a, 'b> fn(Suggestions, Theme<'a>, &'b mut Vec<El>);

/// `Suggestions::new("suggest", "chat-composer").kind(Kind::Mention).items(kept).build(t, layer)`.
pub struct Suggestions {
    key: String,
    anchor: String,
    kind: Kind,
    items: Vec<Item>,
    active: Option<usize>,
    searching: bool,
    open: bool,
    width: Option<f32>,
    pick: Option<Rc<dyn Any>>,
    point: Option<Rc<dyn Any>>,
    close: Option<Rc<dyn Any>>,
    assemble: Option<Assemble>,
}

impl Suggestions {
    /// A list keyed `key` over the composer keyed `composer` (its box, `<composer>-box`, is the
    /// anchor).
    pub fn new(key: impl Into<String>, composer: &str) -> Self {
        Self {
            key: key.into(),
            anchor: format!("{composer}-box"),
            kind: Kind::Command,
            items: Vec::new(),
            active: None,
            searching: false,
            open: true,
            width: None,
            pick: None,
            point: None,
            close: None,
            assemble: None,
        }
    }

    /// Which list this is: its heading, and a command's rows read `/name`.
    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    /// The rows, in order: what [`filter`](super::filter) kept.
    pub fn items<'a>(mut self, items: impl IntoIterator<Item = &'a Item>) -> Self {
        self.items = items.into_iter().cloned().collect();
        self
    }

    /// The highlighted row (an index into the items), none for no highlight.
    pub fn active(mut self, active: Option<usize>) -> Self {
        self.active = active;
        self
    }

    /// Whether the app's search for these rows is still running: a `Searching` line ends the list.
    pub fn searching(mut self, on: bool) -> Self {
        self.searching = on;
        self
    }

    /// Whether the list shows (default yes): closed, `build` pushes nothing.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// The list's width, when it is not the composer box's.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    /// A row picked by a press: its item's id. A key pick is the app's, through `on_key`.
    pub fn on_pick<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        let f: PickFn<S> = Rc::new(f);
        self.pick = Some(Rc::new(f));
        self.assemble = Some(assemble::<S>);
        self
    }

    /// The pointer is over row `i`: the app moves its highlight there.
    pub fn on_active<S: 'static>(mut self, f: impl Fn(&mut S, usize) + 'static) -> Self {
        let f: ActiveFn<S> = Rc::new(f);
        self.point = Some(Rc::new(f));
        self.assemble = Some(assemble::<S>);
        self
    }

    /// A press outside the list: the app closes it.
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        let f: CloseFn<S> = Rc::new(f);
        self.close = Some(Rc::new(f));
        self.assemble = Some(assemble::<S>);
        self
    }

    /// Pushes the list onto the page's overlay `layer` (nothing when not [`open`](Self::open)).
    pub fn build(self, t: Theme, layer: &mut Vec<El>) {
        let run = self.assemble.unwrap_or(assemble::<()>);
        run(self, t, layer);
    }
}

/// The text a row draws and is named by: a command's name reads with its `/`.
pub fn row_label(kind: Kind, label: &str) -> String {
    match kind {
        Kind::Command => format!("{}{label}", Kind::Command.sign()),
        Kind::Mention => label.to_owned(),
    }
}

/// The width of the list for a composer box of `measured` (if it has laid out): the box's, else
/// [`SUGGEST_W`].
pub fn list_width(measured: Option<f32>) -> f32 {
    measured.filter(|w| w.is_finite() && *w > 0.0).unwrap_or(SUGGEST_W)
}

/// One row of the list. Its label and detail are the app's (a file's path can be anything), so
/// each is held to one line of at most [`LINE_MAX`] characters before it reaches the shaper or
/// a reader.
fn row(t: Theme, kind: Kind, item: &Item) -> PopupItem {
    let mut row = PopupItem::new(&item.id, one_line_max(&row_label(kind, &item.label), LINE_MAX));
    if let Some(detail) = &item.detail {
        row = row.description(one_line_max(detail, LINE_MAX));
    }
    if let Some(glyph) = item.icon {
        row = row.leading(icon(glyph, METRICS.icon).key("icon").color(t.muted()));
    }
    if !item.keys.is_empty() {
        row = row.trailing(Kbd::new(item.keys.as_slice()).build(t).key("keys"));
    }
    row
}

fn assemble<S: 'static>(sg: Suggestions, t: Theme, layer: &mut Vec<El>) {
    let heading = match sg.kind {
        Kind::Mention => t!("chat.suggest.mentions"),
        Kind::Command => t!("chat.suggest.commands"),
    };
    let width = sg.width.unwrap_or_else(|| list_width(rune::memo::layout_size(&sg.anchor).map(|[w, _]| w)));
    let mut rows: Vec<PopupItem> = sg.items.iter().map(|item| row(t, sg.kind, item)).collect();
    if sg.searching {
        rows.push(PopupItem::new(SEARCHING_ID, t!("chat.suggest.searching")).disabled(true));
    }
    if !sg.open {
        return;
    }
    let mut list = PopupList::<S>::new(&sg.key, "")
        .max_height(SUGGEST_MAX_H)
        .items(rows)
        .active(sg.active)
        .empty_message(t!("chat.suggest.empty"))
        .label(heading);
    if let Some(f) = sg.pick.and_then(|f| f.downcast::<PickFn<S>>().ok()) {
        list = list.on_choose(move |s: &mut S, id: &str, tx: &mut Tx| f(s, id, tx));
    }
    if let Some(f) = sg.point.and_then(|f| f.downcast::<ActiveFn<S>>().ok()) {
        list = list.on_active(move |s: &mut S, i: usize| f(s, i));
    }
    // The kit's anchored list names its surface as a press-swallowing button; this one is the
    // same surface (a panel that eats presses so the scrim does not close it) with no role.
    if let Some(f) = sg.close.and_then(|f| f.downcast::<CloseFn<S>>().ok()) {
        layer.push(scrim(format!("{}-scrim", sg.key), move |s: &mut S| f(s)));
    }
    let content = col()
        .key(format!("{}-content", sg.key))
        .preserve_focus_on_press(true)
        .w(width)
        .padding(PAD)
        .on_press(|_: &mut S| {})
        .role("none")
        .child(list.build_list(t.k))
        .instant_changes();
    let surface = popover::raised(t.k, content, t.k.radius.md);
    layer.push(popover::anchored(t.k, surface, &sg.anchor, Placement::TopStart, SUGGEST_GAP));
}

#[cfg(test)]
mod tests;
