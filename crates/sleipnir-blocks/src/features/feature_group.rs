//! FeatureGroup: feature cards folded under a header (hex's collapsible store groups).
//!
//! ```ignore
//! FeatureGroup::new("writing", "Writing").count(4).open(s.writing_open)
//!     .on_toggle(|s: &mut App, open, _| s.writing_open = open).cards(cards).build(t)
//! ```
//!
//! - **Header**: a button as wide as its words (with its hover fill just past them) holding the
//!   title ([`TextRole::Label`]), the optional **count** (faint, tabular, after the title) and a
//!   [`DisclosureArrow`]. It reads as a `button` named by the title and `expanded` or collapsed;
//!   when there is a count it is the button's description, as `t!("blocks.features.count")`
//!   ("4 features"). Press, Enter and Space toggle; the focus ring is the library's.
//! - **Cards**: under the header while the group is open, in equal columns on a [`CARD_GAP`]:
//!   **two** columns once the width holds two columns of [`COLUMN_MIN_W`] and the gap
//!   ([`TWO_COLUMNS_W`], the breakpoint), **one** below it. The grid is rune's
//!   `auto_fill_columns`, so it follows the width it is laid out in with no measuring of ours; a
//!   lone card keeps one column's share rather than stretching, and cards in a row are as tall as
//!   the tallest. Each card gets the column's width: build cards that truncate (see
//!   [`FeatureCard`](super::feature_card::FeatureCard)).
//! - **Folding** is the app's: pass `.open(bool)` and flip it in `.on_toggle(..)`, which is handed
//!   the state the press asks for. The slot stays and clips, so the group's height follows
//!   [`motion::PANEL`] and the cards fade partway (as [`FoldCard`](sleipnir_ui::layout::fold_card)'s
//!   rows do); Rune shortens both under Reduce motion. **Folded builds no cards**: `.cards(..)`
//!   takes cards already built, which a folded group drops, and `.cards_with(f)` calls `f` only
//!   while open; nothing in a folded group takes focus or reaches assistive technology.
//!
//! Keys: `<key>-header` (the button), `-title`, `-count`, `-arrow`, `-slot` (the clipping slot)
//! and `-cards` (the grid); key the cards you pass.

use rune::{El, Spring, SpringPair, Transition, Tx, col, el, row};
use rune_kit::Acts;

use sleipnir_ui::elements::DisclosureArrow;
use sleipnir_ui::focus::FocusExt;
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme, motion};

/// The narrowest a card's column gets: below two of these and the gap, the cards stack.
pub const COLUMN_MIN_W: f32 = 280.0;
/// Between cards, across and down.
pub const CARD_GAP: f32 = SPACE.md;
/// The width at which the cards go from one column to two: the breakpoint.
pub const TWO_COLUMNS_W: f32 = 2.0 * COLUMN_MIN_W + CARD_GAP;
/// The header's room either side of its words, and between them and the arrow.
const HEADER_PX: f32 = SPACE.xs;
const HEADER_GAP: f32 = SPACE.sm;
/// The header to the cards under it.
const HEADER_TO_CARDS: f32 = SPACE.sm;
/// How far a card's opacity starts from as it folds in and ends on as it folds out.
const CARD_FADE: f32 = 0.4;
/// How long cards take to leave: slower than the group closes ([`motion::PANEL`]).
const CARDS_OUT: Spring = Spring::new(0.45, 0.0);

const _: () = assert!(TWO_COLUMNS_W > COLUMN_MIN_W + CARD_GAP);

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// How the slot's cards come and go.
fn folds() -> Transition {
    let mut t = Transition::opacity().springs(SpringPair::new(motion::PANEL, CARDS_OUT));
    t.insertion.opacity = CARD_FADE;
    t.removal.opacity = CARD_FADE;
    t
}

/// The cards, built now or only if the group is open.
enum Cards<'a> {
    Built(Vec<El>),
    Lazy(Box<dyn FnOnce() -> Vec<El> + 'a>),
}

/// `FeatureGroup::new("writing", "Writing").count(4).open(true).cards(cards).on_toggle(..)
/// .build(t)`.
pub struct FeatureGroup<'a> {
    key: String,
    title: String,
    count: Option<usize>,
    open: bool,
    cards: Cards<'a>,
    /// The header's press, made at `build` from the group's `open` then, whatever order the
    /// builder was called in.
    toggle: Option<Box<dyn FnOnce(bool) -> Acts>>,
}

impl<'a> FeatureGroup<'a> {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), count: None, open: false, cards: Cards::Built(Vec::new()), toggle: None }
    }

    /// How many features the group holds, faint after the title (shown folded or open).
    pub fn count(mut self, n: usize) -> Self {
        self.count = Some(n);
        self
    }

    /// Whether the cards show: the app's state, flipped in [`on_toggle`](Self::on_toggle).
    /// Folded unless set.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// The group's cards, in order, already built (a folded group drops them).
    pub fn cards(mut self, cards: Vec<El>) -> Self {
        self.cards = Cards::Built(cards);
        self
    }

    /// The group's cards, built by `f` only while the group is open (it may borrow the app's
    /// state, for as long as the builder lives).
    pub fn cards_with(mut self, f: impl FnOnce() -> Vec<El> + 'a) -> Self {
        self.cards = Cards::Lazy(Box::new(f));
        self
    }

    /// The header pressed: `f` is handed the state it asks for (`true` to open), to store as
    /// the group's [`open`](Self::open).
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.toggle = Some(Box::new(move |open: bool| {
            let mut acts = Acts::new();
            acts.press_tx(move |s: &mut S, tx: &mut Tx| f(s, !open, tx));
            acts
        }));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let key = self.key;

        // The button is named by the title, so the texts inside stay out of the tree; the count
        // is what it describes.
        let mut header = row()
            .key(part(&key, "header"))
            .role("button")
            .label(self.title.clone())
            .expanded(self.open)
            .self_start()
            .h(t.metrics().control_h)
            .px(HEADER_PX)
            .gap(HEADER_GAP)
            .center_y()
            .radius(RADIUS.sm)
            .focusable(true)
            .focus_default(t.p)
            .press_on_return()
            .hover(c.hover)
            .press(c.pressed)
            .child(t.typeset(TextRole::Label, self.title).key(part(&key, "title")).color(t.text()).truncate().a11y_hidden());
        if let Some(n) = self.count {
            header = header
                .description(sleipnir_i18n::t!("blocks.features.count", count = n))
                .child(t.typeset(TextRole::Meta, n.to_string()).key(part(&key, "count")).font(t.tabular(t.font(TextRole::Meta))).a11y_hidden());
        }
        header = header.child(DisclosureArrow::new(self.open).color(c.icon_faint).build(t).key(part(&key, "arrow")));
        let acts = match self.toggle {
            Some(make) => make(self.open),
            None => Acts::new(),
        };
        let header = acts.apply(header, true);

        // The slot stays and clips; the grid comes and goes inside it.
        let mut slot = col().key(part(&key, "slot")).w_full().clip_soft(0.0);
        if self.open {
            let cards = match self.cards {
                Cards::Built(cards) => cards,
                Cards::Lazy(f) => f(),
            };
            let grid = el()
                .key(part(&key, "cards"))
                .w_full()
                .mt(HEADER_TO_CARDS)
                .auto_fill_columns(COLUMN_MIN_W)
                .gap(CARD_GAP)
                .items_stretch()
                .children(cards.into_iter().map(|card| card.min_w(0.0)));
            slot = slot.child(grid.transition(folds()));
        }
        col().key(key).w_full().token_motion(motion::PANEL).child(header).child(slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Key, KeyEvent, Mods, Runtime};
    use sleipnir_ui::elements::testing::{Layered, a11y, both, click, info, mount_layered, states};

    const CARDS: usize = 3;
    const CARD_H: f32 = 56.0;

    fn view(s: &Layered, _: &mut Vec<El>) -> El {
        FeatureGroup::new("g", "Writing")
            .count(CARDS)
            .open(s.open)
            .cards((0..CARDS).map(|i| el().key(format!("g{i}")).min_h(CARD_H + 10.0 * i as f32).role("group").label(format!("Card {i}"))).collect())
            .on_toggle(|s: &mut Layered, open, _: &mut Tx| {
                s.open = open;
                s.log.push(if open { "open" } else { "fold" });
            })
            .build(s.t)
    }

    /// The group drawn `w` points wide.
    fn mounted(which: usize, open: bool, w: f32) -> Runtime<Layered> {
        fn wide(s: &Layered, layer: &mut Vec<El>) -> El {
            view(s, layer).w(WIDTH.with(|w| w.get()))
        }
        thread_local! { static WIDTH: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) }; }
        WIDTH.with(|x| x.set(w));
        let mut rt = mount_layered(both()[which], wide);
        rt.update(|s, _| s.open = open);
        settle(&mut rt);
        rt
    }

    fn settle(rt: &mut Runtime<Layered>) {
        assert!((0..240).any(|_| !rt.frame(1.0 / 60.0)), "it comes to rest");
    }

    fn present(rt: &Runtime<Layered>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
    }

    #[test]
    fn blocks_feature_group_header_is_a_button_named_by_the_title_and_expanded() {
        for open in [true, false] {
            let rt = mounted(0, open, 600.0);
            let h = info(&rt, "g-header");
            assert_eq!((h.role, h.label.as_deref(), h.expanded, h.focusable), ("button", Some("Writing"), Some(open), true));
            let node = a11y(&rt, "g-header").unwrap_or_default();
            assert_eq!(node["name"], "Writing", "{node}");
            assert_eq!(node["description"], "3 features", "{node}");
            assert_eq!(node.to_string().matches("Writing").count(), 1, "the title is the name once: {node}");
            for part in ["title", "count", "arrow"] {
                assert!(a11y(&rt, &format!("g-{part}")).is_none(), "{part} is out of the tree");
            }
            assert_eq!(info(&rt, "g-count").text.as_deref(), Some("3"));
            assert_eq!(info(&rt, "g-count").text_color, Some(both()[0].faint()));
        }
    }

    #[test]
    fn blocks_feature_group_header_is_as_wide_as_its_words_and_arrow_follows_the_state() {
        let (open, shut) = (mounted(0, true, 600.0), mounted(0, false, 600.0));
        assert!(info(&open, "g-header").rect[2] < 200.0, "it hugs its words");
        assert_ne!(info(&open, "g-arrow").rect, [0.0; 4]);
        let (a, b) = (states(&open, "g-header"), states(&shut, "g-header"));
        assert!(a.contains("expanded") && !b.contains("expanded") && b.contains("collapsed"), "{a} / {b}");
    }

    #[test]
    fn blocks_feature_group_press_enter_and_space_ask_for_the_other_state() {
        let mut rt = mounted(0, false, 600.0);
        click(&mut rt, "g-header");
        assert_eq!(rt.state.log, ["open"]);
        settle(&mut rt);
        assert!(present(&rt, "g0"));
        click(&mut rt, "g-header");
        assert_eq!(rt.state.log, ["open", "fold"]);
        for (key, log) in [(Key::Enter, "open"), (Key::Text(" ".into()), "fold")] {
            rt.update(|_, tx| tx.focus("g-header".to_owned(), true));
            rt.frame(0.0);
            rt.key(KeyEvent { key, mods: Mods::default() });
            rt.frame(0.0);
            assert_eq!(rt.state.log.last().copied(), Some(log), "{:?}", rt.state.log);
            settle(&mut rt);
        }
    }

    #[test]
    fn blocks_feature_group_folded_builds_no_cards() {
        let rt = mounted(0, false, 600.0);
        assert!(!present(&rt, "g-cards") && !present(&rt, "g0"));
        assert!(a11y(&rt, "g0").is_none(), "nothing of a folded group reaches assistive technology");
        let rt = mounted(1, true, 600.0);
        assert!(present(&rt, "g-cards") && present(&rt, "g0") && present(&rt, "g2"));
    }

    #[test]
    fn blocks_feature_group_lazy_cards_are_built_only_while_open() {
        use std::cell::Cell;
        use std::rc::Rc;
        let built = Rc::new(Cell::new(0));
        let t = both()[0];
        for open in [false, true] {
            let n = Rc::clone(&built);
            let g = FeatureGroup::new("l", "Lazy").open(open).cards_with(move || {
                n.set(n.get() + 1);
                vec![el().key("only")]
            });
            let _ = g.build(t);
        }
        assert_eq!(built.get(), 1, "built once, for the open group");
    }

    #[test]
    fn blocks_feature_group_two_equal_columns_from_the_breakpoint_and_one_below() {
        for which in 0..2 {
            let two = mounted(which, true, TWO_COLUMNS_W);
            let (a, b, c) = (info(&two, "g0"), info(&two, "g1"), info(&two, "g2"));
            assert_eq!(a.rect[1], b.rect[1], "the first two share a row");
            assert!(b.rect[0] > a.rect[0] && c.rect[1] > a.rect[1] && c.rect[0] == a.rect[0], "{:?}", [a.rect, b.rect, c.rect]);
            assert_eq!(a.rect[2], b.rect[2], "equal columns");
            assert_eq!(b.rect[0] - (a.rect[0] + a.rect[2]), CARD_GAP);
            assert!(a.rect[2] >= COLUMN_MIN_W);
            assert_eq!(a.rect[3], b.rect[3], "a row is as tall as its tallest");
            assert_eq!(a.rect[3], CARD_H + 10.0, "the row takes the taller card's height");

            let one = mounted(which, true, TWO_COLUMNS_W - 1.0);
            let (a, b) = (info(&one, "g0"), info(&one, "g1"));
            assert_eq!(a.rect[0], b.rect[0], "one column");
            assert!(b.rect[1] > a.rect[1]);
            assert_eq!(a.rect[2], info(&one, "g-cards").rect[2], "a card takes the whole width");
        }
    }

    #[test]
    fn blocks_feature_group_a_lone_card_keeps_one_columns_share() {
        fn lone(s: &Layered, _: &mut Vec<El>) -> El {
            FeatureGroup::new("g", "One").open(true).cards(vec![el().key("g0").min_h(CARD_H)]).build(s.t).w(TWO_COLUMNS_W)
        }
        let mut rt = mount_layered(both()[0], lone);
        settle(&mut rt);
        let w = info(&rt, "g0").rect[2];
        assert!((COLUMN_MIN_W..TWO_COLUMNS_W / 2.0 + 1.0).contains(&w), "{w}");
    }

    #[test]
    fn blocks_feature_group_without_on_toggle_or_count_still_reads_as_a_button() {
        fn bare(s: &Layered, _: &mut Vec<El>) -> El {
            FeatureGroup::new("b", "Bare").open(s.open).build(s.t)
        }
        let rt = mount_layered(both()[1], bare);
        let node = a11y(&rt, "b-header").unwrap_or_default();
        assert_eq!(node["name"], "Bare", "{node}");
        assert!(node.get("description").is_none_or(|d| d.is_null() || d == ""), "{node}");
    }
}
