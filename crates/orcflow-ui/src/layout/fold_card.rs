//! FoldCard: a card whose rows fold away under a header (hex's `folding` slot inside its
//! `card`), the folding sibling of [`FormSection`](crate::forms::section::FormSection).
//!
//! `FoldCard::new("captures", "Captures").open(s.open).count(12).accessory(add).rows(rows)
//! .on_toggle(|s: &mut App, open, _| s.open = open).build(t)` is a raised card on `RADIUS.lg`
//! (the surface a `FormSection` draws) with a header row over its rows, told apart by hairlines
//! inset to the text rail.
//!
//! - **Header**: one `row_h` tall. Its toggle is a `button` named by the title and reading as
//!   `expanded` or collapsed, holding the title, the optional **count** (a tabular, faint
//!   number, the button's description) and, at its end, a [`DisclosureArrow`]. Its hover fill
//!   is instant, and the focus ring is the library's. An **accessory** (an add button, a
//!   switch) sits after the toggle on the same line, outside it, so pressing it doesn't fold
//!   the card.
//! - **Rows**: what `.row(..)` and `.rows(..)` add, under the header while the card is `open`.
//!   Key the rows you pass: a keyed row folds in and out as itself.
//! - **Folding** is the app's: pass `.open(bool)` and flip it in `.on_toggle(..)`, which is
//!   handed the state the press asks for. The rows' slot stays in the card and clips them, so
//!   the card's height follows on [`motion::PANEL`] and the rows close under the card's foot
//!   instead of fading over what follows; they fade partway, and leave a little slower than
//!   the slot closes so no sliver pops away. Rune shortens both under Reduce motion, so the
//!   card then rests at once. Folded rows are not built: nothing in them takes focus or
//!   reaches assistive technology.
//!
//! Parts are keyed `<key>-header`, `-toggle`, `-title`, `-count`, `-arrow`, `-accessory`,
//! `-rows` (the slot) and `-rule0`, `-rule1`… (the hairline above row 0, row 1…; the first
//! one is the header's).

use rune::{El, Spring, SpringPair, Transition, Tx, col, el, row};
use rune_kit::Acts;

use crate::elements::DisclosureArrow;
use crate::focus::FocusExt;
use crate::foundations::radius::inner;
use crate::foundations::{Elevation, RADIUS, SPACE, TextRole, Theme, motion};

/// How far the toggle sits in from the card's edge and the header's line: it lights as one
/// target on its own rounded fill, not as a strip across the card.
const TOGGLE_INSET: f32 = SPACE.xs;
/// The toggle's corners: concentric with the card's, `TOGGLE_INSET` in from them.
const TOGGLE_RADIUS: f32 = inner(RADIUS.lg, TOGGLE_INSET);
/// Between the title, the count and the arrow, and between the toggle and the accessory.
const HEAD_GAP: f32 = SPACE.sm;
/// How far a row's opacity starts from as it folds in, and ends on as it folds out: the slot's
/// clip does most of the work.
const ROW_FADE: f32 = 0.4;
/// How long rows take to leave: slower than the card closes ([`motion::PANEL`]).
const ROWS_OUT: Spring = Spring::new(0.45, 0.0);

const _: () = assert!(TOGGLE_RADIUS == RADIUS.sm);

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// How the slot's rows come and go.
fn folds() -> Transition {
    let mut t = Transition::opacity().springs(SpringPair::new(motion::PANEL, ROWS_OUT));
    t.insertion.opacity = ROW_FADE;
    t.removal.opacity = ROW_FADE;
    t
}

/// `FoldCard::new("captures", "Captures").open(true).rows(rows).on_toggle(..).build(t)`.
pub struct FoldCard {
    key: String,
    title: String,
    open: bool,
    count: Option<usize>,
    accessory: Option<El>,
    rows: Vec<El>,
    /// The header's press, made at `build` from the card's `open` then, whatever order the
    /// builder was called in.
    toggle: Option<Box<dyn FnOnce(bool) -> Acts>>,
}

impl FoldCard {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), open: false, count: None, accessory: None, rows: Vec::new(), toggle: None }
    }

    /// Whether the rows show: the app's state, flipped in [`on_toggle`](Self::on_toggle).
    /// Folded unless set.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// How many rows the card holds, after the title (shown folded or open, so it says what
    /// is behind the fold).
    pub fn count(mut self, n: usize) -> Self {
        self.count = Some(n);
        self
    }

    /// A control after the toggle on the header's line. It keeps its own presses.
    pub fn accessory(mut self, e: El) -> Self {
        self.accessory = Some(e);
        self
    }

    /// The next row of the card.
    pub fn row(mut self, e: El) -> Self {
        self.rows.push(e);
        self
    }

    /// Several rows, in order.
    pub fn rows(mut self, rows: impl IntoIterator<Item = El>) -> Self {
        self.rows.extend(rows);
        self
    }

    /// The header pressed: `f` is handed the state it asks for (`true` to open), to store as
    /// the card's `.open(..)`.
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
        let m = t.metrics();
        let key = self.key;
        let pad = m.row_px - TOGGLE_INSET;

        // The button is named by the title, so the texts inside stay out of the tree; the
        // count is what it describes.
        let mut toggle = row()
            .key(part(&key, "toggle"))
            .role("button")
            .label(self.title.clone())
            .expanded(self.open)
            .focusable(true)
            .focus_default(t.p)
            .grow(1.0)
            .min_w(0.0)
            .h(m.row_h - 2.0 * TOGGLE_INSET)
            .px(pad)
            .gap(HEAD_GAP)
            .center_y()
            .radius(TOGGLE_RADIUS)
            .hover(c.hover)
            .press(c.pressed)
            .hover_motion(motion::INSTANT, motion::INSTANT)
            .child(t.typeset(TextRole::Row, self.title).key(part(&key, "title")).truncate().a11y_hidden());
        if let Some(n) = self.count {
            toggle = toggle
                .description(n.to_string())
                .child(t.typeset(TextRole::Clock, n.to_string()).key(part(&key, "count")).color(t.faint()).a11y_hidden());
        }
        let toggle = toggle.child(el().grow(1.0)).child(DisclosureArrow::new(self.open).build(t).key(part(&key, "arrow")));
        let acts = match self.toggle {
            Some(make) => make(self.open),
            None => Acts::new(),
        };
        let toggle = acts.apply(toggle, true);

        let mut header = row().key(part(&key, "header")).w_full().h(m.row_h).px(TOGGLE_INSET).gap(HEAD_GAP).center_y().child(toggle);
        if let Some(accessory) = self.accessory {
            header = header.child(row().key(part(&key, "accessory")).center_y().mr(pad).child(accessory));
        }

        // The slot stays and clips; its rows come and go inside it.
        let mut slot = col().key(part(&key, "rows")).w_full().clip_soft(0.0);
        if self.open {
            for (i, r) in self.rows.into_iter().enumerate() {
                slot = slot.child(rule(t, &key, i)).child(r.transition(folds()));
            }
        }

        let card = col().key(key).fill(c.bg_base).radius(RADIUS.lg).token_motion(motion::PANEL).child(header).child(slot);
        t.elevate(card, Elevation::Raised)
    }
}

/// The hairline above row `i`, inset to the text rail; it folds with the rows.
fn rule(t: Theme, key: &str, i: usize) -> El {
    el().key(part(key, &format!("rule{i}"))).h(t.hair).mx(t.metrics().row_px).fill(t.border_muted()).a11y_hidden().transition(folds())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Layered, a11y, both, click, info, inside, mount_layered};

    const ROW_H: f32 = 48.0;
    const ROWS: usize = 3;

    fn view(s: &Layered, _: &mut Vec<El>) -> El {
        FoldCard::new("f", "Captures")
            .open(s.open)
            .count(ROWS)
            .accessory(
                el().key("add")
                    .size(28.0, 28.0)
                    .role("button")
                    .label("Add")
                    .focusable(true)
                    .on_press_tx(|s: &mut Layered, _: &mut Tx| s.log.push("add")),
            )
            .rows((0..ROWS).map(|i| el().key(format!("r{i}")).w(360.0).h(ROW_H).focusable(true)))
            .on_toggle(|s: &mut Layered, open, _: &mut Tx| {
                s.open = open;
                s.log.push(if open { "open" } else { "fold" });
            })
            .build(s.t)
            .w(400.0)
    }

    fn bare(s: &Layered, _: &mut Vec<El>) -> El {
        FoldCard::new("b", "Empty").open(s.open).row(el().key("only").h(ROW_H).w(360.0)).build(s.t).w(400.0)
    }

    fn mounted(which: usize, open: bool) -> rune::Runtime<Layered> {
        let mut rt = mount_layered(both()[which], view);
        rt.update(|s, _| s.open = open);
        settle(&mut rt);
        rt
    }

    fn settle(rt: &mut rune::Runtime<Layered>) -> usize {
        (0..240).position(|_| !rt.frame(1.0 / 60.0)).expect("it comes to rest")
    }

    fn present(rt: &rune::Runtime<Layered>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
    }

    #[test]
    fn layout_fold_card_header_is_a_button_named_by_the_title_and_expanded() {
        for open in [true, false] {
            let rt = mounted(0, open);
            let h = info(&rt, "f-toggle");
            assert_eq!((h.role, h.label.as_deref(), h.expanded, h.focusable), ("button", Some("Captures"), Some(open), true));
            let node = a11y(&rt, "f-toggle").unwrap_or_default();
            assert_eq!((node["name"].clone(), node["description"].clone()), ("Captures".into(), "3".into()));
            assert_eq!(node.to_string().matches("Captures").count(), 1, "the title is the name once: {node}");
            for part in ["title", "count", "arrow"] {
                assert!(a11y(&rt, &format!("f-{part}")).is_none(), "{part} is out of the tree");
            }
        }
    }

    #[test]
    fn layout_fold_card_on_toggle_asks_for_the_other_state_whatever_the_builder_order() {
        fn late(s: &Layered, _: &mut Vec<El>) -> El {
            FoldCard::new("l", "Late")
                .on_toggle(|s: &mut Layered, open, _: &mut Tx| {
                    s.open = open;
                    s.log.push(if open { "open" } else { "fold" });
                })
                .open(s.open)
                .build(s.t)
                .w(400.0)
        }
        let mut rt = mount_layered(both()[0], late);
        settle(&mut rt);
        click(&mut rt, "l-toggle");
        assert_eq!((rt.state.log.clone(), rt.state.open), (vec!["fold"], false), "open, so a press folds it");
    }

    #[test]
    fn layout_fold_card_pressing_the_header_asks_for_the_other_state() {
        let mut rt = mounted(0, false);
        click(&mut rt, "f-toggle");
        assert_eq!((rt.state.log.clone(), rt.state.open), (vec!["open"], true));
        assert_eq!(info(&rt, "f-toggle").expanded, Some(true));
        click(&mut rt, "f-toggle");
        assert_eq!((rt.state.log.clone(), rt.state.open), (vec!["open", "fold"], false));
        assert_eq!(info(&rt, "f-toggle").expanded, Some(false));
    }

    #[test]
    fn layout_fold_card_the_accessory_keeps_its_own_press() {
        let mut rt = mounted(0, true);
        let (toggle, add) = (info(&rt, "f-toggle"), info(&rt, "add"));
        assert!(toggle.rect[0] + toggle.rect[2] <= add.rect[0], "the accessory follows the toggle, outside it");
        click(&mut rt, "add");
        assert_eq!(rt.state.log, ["add"], "pressing it doesn't fold the card");
        assert!(rt.state.open);
    }

    #[test]
    fn layout_fold_card_open_shows_rows_ruled_between_on_the_text_rail() {
        for (i, t) in both().into_iter().enumerate() {
            let rt = mounted(i, true);
            let card = info(&rt, "f");
            assert_eq!((card.radius, card.fill), (RADIUS.lg, t.k.c.bg_base));
            let (header, r0, r1) = (info(&rt, "f-header"), info(&rt, "r0"), info(&rt, "r1"));
            let (rule0, rule1) = (inside(&rt, "f", "f-rule0"), inside(&rt, "f", "f-rule1"));
            assert_eq!((rule0.rect[3], rule0.fill), (t.hair, t.border_muted()));
            assert_eq!(rule0.rect[1], header.rect[1] + header.rect[3], "the first hairline is under the header");
            assert_eq!(r0.rect[1], rule0.rect[1] + rule0.rect[3]);
            assert_eq!(r1.rect[1], rule1.rect[1] + rule1.rect[3]);
            assert_eq!(rule0.rect[0] - card.rect[0], t.metrics().row_px);
            assert!(!present(&rt, "f-rule3"), "one hairline above each row, none after the last");
            let title = info(&rt, "f-title");
            assert_eq!(title.rect[0] - card.rect[0], t.metrics().row_px, "the title starts on the text rail");
            assert_eq!((title.text_color, info(&rt, "f-count").text_color), (Some(t.text()), Some(t.faint())));
            assert_eq!(header.rect[3], ROW_H);
        }
    }

    #[test]
    fn layout_fold_card_folded_rows_are_inert_and_hidden_from_assistive_technology() {
        let mut rt = mounted(0, true);
        assert!(a11y(&rt, "r0").is_none() || present(&rt, "r0"));
        click(&mut rt, "f-toggle");
        // Mid-fold: whatever is still drawing is exiting, and inert.
        for e in rt.elements().into_iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with('r') && k != "f-rows")) {
            assert!(e.exiting || e.inert, "{:?} is leaving", e.key);
        }
        settle(&mut rt);
        for i in 0..ROWS {
            let key = format!("r{i}");
            assert!(!present(&rt, &key) && a11y(&rt, &key).is_none(), "{key} is gone once folded");
        }
        assert!(!present(&rt, "f-rule0"));
        assert_eq!(info(&rt, "f-rows").rect[3], 0.0, "the slot is empty");
        assert_eq!(info(&rt, "f").rect[3], info(&rt, "f-header").rect[3], "the card is its header");
        // Tab skips them: the press left focus on the toggle, so it visits the accessory and
        // comes back round.
        let mut stops = Vec::new();
        for _ in 0..3 {
            rt.key(rune::KeyEvent { key: rune::Key::Tab, mods: rune::Mods::default() });
            rt.frame(0.0);
            stops.push(rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key));
        }
        assert_eq!(stops[..2], [Some("add".to_owned()), Some("f-toggle".to_owned())]);
        assert!(stops.iter().flatten().all(|k| !k.starts_with('r')), "{stops:?}");
    }

    #[test]
    fn layout_fold_card_unfolding_grows_the_card_to_its_rows() {
        let mut rt = mounted(0, false);
        let folded = info(&rt, "f").rect[3];
        click(&mut rt, "f-toggle");
        settle(&mut rt);
        let open = info(&rt, "f").rect[3];
        let rows = ROWS as f32 * ROW_H + ROWS as f32 * rt.state.t.hair;
        assert_eq!(open, folded + rows);
        for i in 0..ROWS {
            assert!(present(&rt, &format!("r{i}")) && a11y(&rt, &format!("r{i}")).is_none_or(|n| n["hidden"] != true));
        }
    }

    /// The card's height, a frame at a time, until it rests: how it moves, and how long it takes.
    fn heights(reduced: bool, open: bool) -> Vec<f32> {
        let mut rt = mounted(0, open);
        rt.set_system_reduced_motion(reduced);
        rt.frame(0.0);
        click(&mut rt, "f-toggle");
        let mut seen = vec![info(&rt, "f").rect[3]];
        for _ in 0..240 {
            let moving = rt.frame(1.0 / 60.0);
            seen.push(info(&rt, "f").rect[3]);
            if !moving {
                break;
            }
        }
        seen
    }

    #[test]
    fn layout_fold_card_folding_moves_the_height_and_rests_at_once_under_reduce_motion() {
        let (moving, reduced) = (heights(false, true), heights(false, false));
        assert!(moving.len() >= 4 && reduced.len() >= 4, "the card eases: {} and {} frames", moving.len(), reduced.len());
        assert!(moving.windows(2).all(|w| w[1] <= w[0] + 0.01), "folding only shrinks it: {moving:?}");
        assert!(reduced.windows(2).all(|w| w[1] + 0.01 >= w[0]), "unfolding only grows it: {reduced:?}");
        assert!(moving[0] > moving[moving.len() - 1] && reduced[0] < reduced[reduced.len() - 1]);
        for open in [true, false] {
            let at_once = heights(true, open);
            let eased = heights(false, open);
            assert!(at_once.len() < eased.len(), "open {open}: {} frames against {}", at_once.len(), eased.len());
        }
    }

    #[test]
    fn layout_fold_card_both_themes_ink_the_header_from_the_tokens() {
        for (i, t) in both().into_iter().enumerate() {
            for open in [true, false] {
                let rt = mounted(i, open);
                let (toggle, arrow) = (info(&rt, "f-toggle"), info(&rt, "f-arrow"));
                assert_eq!(toggle.radius, RADIUS.sm);
                assert_eq!(arrow.rect[2], crate::elements::disclosure::ARROW);
                assert_eq!(inside(&rt, "f", "f-title").text_color, Some(t.text()));
            }
        }
    }

    #[test]
    fn layout_fold_card_without_a_count_or_accessory_has_neither() {
        let mut rt = mount_layered(both()[0], bare);
        rt.update(|s, _| s.open = true);
        rt.frame(0.0);
        assert!(!present(&rt, "b-count") && !present(&rt, "b-accessory"));
        let node = a11y(&rt, "b-toggle").unwrap_or_default();
        assert!(node.get("description").is_none_or(|d| d.is_null() || d == ""), "{node}");
        assert!(present(&rt, "only"));
    }
}
