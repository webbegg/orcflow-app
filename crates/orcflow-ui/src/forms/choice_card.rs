//! ChoiceCard: one choice of several, as a card with a picture and a name (opencode's `ModeCard`
//! in Settings › General; hex's choice list card for the selected treatment).
//!
//! A 120 pt card whose picture (any element: a mini sketch of what the choice does) fades into
//! the name under it. The chosen card has a 2 pt neutral border and a check badge outside its
//! top end corner, so it never reads as the blue keyboard ring. It reads as a `radio` named by
//! its title, `checked` when chosen, and is a Tab stop. [`ChoiceCards`] lays cards in a row and
//! reads as a named `radiogroup`.
//!
//! ```ignore
//! ChoiceCards::new("Layout")
//!     .card(ChoiceCard::new("Tabs").picture(sketch).chosen(true).on_press(pick_tabs).build(t).key("tabs"))
//!     .card(ChoiceCard::new("Sidebar").picture(other).on_press(pick_side).build(t).key("sidebar"))
//!     .build(t)
//! ```

use rune::{Color, Cursor, El, Shadow, Tx, col, el, icon, row};
use rune_kit::Acts;

use crate::focus::FocusExt;
use crate::foundations::{RADIUS, SPACE, TextRole, Theme, motion};
use crate::icons;

/// A card's width.
pub const CARD_W: f32 = 120.0;
/// The picture's height, and how far it sits in from the card's top and sides.
pub const PICTURE_H: f32 = 56.0;
const PICTURE_INSET: f32 = SPACE.md;
/// How far the name rises over the picture's foot: the picture has faded out by where the name's
/// text starts.
const NAME_OVERLAP: f32 = SPACE.md;
/// The picture of a card that is not chosen, dimmed so the chosen one leads.
const PICTURE_REST_OPACITY: f32 = 0.45;
/// How much of the picture's top stays clear before the fade begins.
const FADE_CLEAR: f32 = 0.45;
/// A card's border at rest and under the pointer, and when chosen.
const RING_REST: f32 = 1.0;
const RING_CHOSEN: f32 = 2.0;
/// The check badge's side, how far it sits outside the card's corner, and the ring that lifts it
/// off the card.
const BADGE: f32 = 16.0;
const BADGE_OUT: f32 = 6.0;
const BADGE_RING: f32 = 2.0;
const BADGE_ICON: f32 = 16.0;

const _: () = assert!(RADIUS.lg == 8.0 && BADGE / 2.0 == RADIUS.lg);

/// `ChoiceCard::new("Tabs").picture(el).chosen(true).on_press(..).build(t)`.
pub struct ChoiceCard {
    title: String,
    description: Option<String>,
    picture: Option<El>,
    chosen: bool,
    press: Acts,
}

impl ChoiceCard {
    /// A card named `title`: its accessible name too.
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), description: None, picture: None, chosen: false, press: Acts::new() }
    }

    /// A line under the name, and the card's accessible description.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// What the choice looks like: any element, `CARD_W - 2 * 12` points wide and
    /// [`PICTURE_H`] tall, drawn under a fade into the name.
    pub fn picture(mut self, picture: El) -> Self {
        self.picture = Some(picture);
        self
    }

    /// This is the group's one chosen card.
    pub fn chosen(mut self, on: bool) -> Self {
        self.chosen = on;
        self
    }

    /// Choosing it, by pointer or keyboard.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.press.press_tx(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let chosen = self.chosen;
        let name = t
            .typeset(TextRole::Label, self.title.clone())
            .key("name")
            .color(if chosen { t.text() } else { t.muted() })
            .group_color(t.text())
            .truncate()
            .a11y_hidden();
        let mut body = col()
            .key("body")
            .w_full()
            // The border takes its room, so the name does not shift under the ring that sits on it.
            .border(RING_REST, Color::TRANSPARENT)
            .border_layout()
            // Clipped here and not on the card, which would clip its own focus ring.
            .clip_rounded(RADIUS.lg);
        if let Some(picture) = self.picture {
            body = body.child(picture_box(t, picture, chosen));
        }
        let mut words = col().key("words").w_full().items_center().gap(SPACE.xxs).px(SPACE.md).pb(SPACE.sm).child(name);
        if let Some(d) = &self.description {
            words = words.child(t.typeset(TextRole::Meta, d.clone()).key("description").color(t.faint()).wrap().a11y_hidden());
        }
        body = body.child(words);

        let ring = |key: &'static str, color: Color, w: f32| {
            el().key(key).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(RADIUS.lg).border(w, color)
        };
        let mut card = el()
            .role("radio")
            .label(self.title.clone())
            .checked(chosen)
            .focusable(true)
            // Roving focus: the chosen card is where Tab lands in its group.
            .focus_selected(chosen)
            .focus_default(t.p)
            .w(CARD_W)
            .shrink()
            .min_w(0.0)
            .radius(RADIUS.lg)
            .fill(c.bg_base)
            .cursor(Cursor::Pointer)
            .hover_group()
            .hover_motion(motion::INSTANT, motion::INSTANT)
            .child(body)
            .child(ring("border", t.border_muted(), RING_REST).group_opacity(1.0, 0.0))
            .child(ring("hover-border", c.border_strong, RING_REST).group_opacity(0.0, 1.0))
            .child(ring("chosen-border", c.border_strong, RING_CHOSEN).opacity(if chosen { 1.0 } else { 0.0 }));
        if let Some(d) = self.description {
            card = card.description(d);
        }
        if chosen {
            card = card.child(check_badge(t));
        }
        self.press.apply(card, true)
    }
}

/// The picture over its card's ground, with the fade into the name laid over it: outside the
/// picture, whose opacity it must not share.
fn picture_box(t: Theme, picture: El, chosen: bool) -> El {
    let c = &t.k.c;
    let place = |e: El| e.pin(Some(PICTURE_INSET), Some(PICTURE_INSET), Some(PICTURE_INSET), None).h(PICTURE_H);
    let clear = c.bg_base.alpha(0.0);
    let fade = place(el().key("fade")).linear_gradient(
        std::f32::consts::PI,
        [(0.0, clear), (FADE_CLEAR, clear), ((PICTURE_H - NAME_OVERLAP) / PICTURE_H, c.bg_base), (1.0, c.bg_base)],
    );
    el().key("picture-box")
        .w_full()
        .h(PICTURE_INSET + PICTURE_H - NAME_OVERLAP)
        .a11y_hidden()
        .child(place(picture.key("picture")).opacity(if chosen { 1.0 } else { PICTURE_REST_OPACITY }))
        .child(fade)
}

/// The chosen card's check, outside its top end corner in the accent, in a ring of the page's
/// ground so it reads as lifted off the card.
fn check_badge(t: Theme) -> El {
    let c = &t.k.c;
    el().key("check")
        .pin(None, Some(-BADGE_OUT), Some(-BADGE_OUT), None)
        .size(BADGE, BADGE)
        .radius(BADGE / 2.0)
        .center()
        .fill(c.bg_accent)
        .box_shadow(Shadow { spread: BADGE_RING, color: c.layer_01, ..Shadow::default() })
        .a11y_hidden()
        .child(icon(&icons::CHECK_SMALL, BADGE_ICON).key("check-icon").color(c.text_contrast))
}

/// `ChoiceCards::new("Layout").card(..).card(..).build(t)`: the cards in a row, `SPACE.md`
/// apart, wrapping when narrow; a named `radiogroup`.
pub struct ChoiceCards {
    name: String,
    cards: Vec<El>,
}

impl ChoiceCards {
    /// A group named `name` ("Layout"): what the cards choose.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), cards: Vec::new() }
    }

    /// Adds a built, keyed [`ChoiceCard`].
    pub fn card(mut self, card: El) -> Self {
        self.cards.push(card);
        self
    }

    pub fn cards(mut self, cards: impl IntoIterator<Item = El>) -> Self {
        self.cards.extend(cards);
        self
    }

    pub fn build(self, _t: Theme) -> El {
        // Room above and beside the cards for the badge that sticks out of the first row's corners.
        // One Tab stop: Tab lands on the chosen card, and the arrows move between the cards.
        row()
            .key("choice-cards")
            .role("radiogroup")
            .focus_group()
            .label(self.name)
            .flex_wrap()
            .gap(SPACE.md)
            .pt(BADGE_OUT)
            .pr(BADGE_OUT)
            .children(self.cards)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, mount, states};

    fn sketch(t: Theme) -> El {
        el().w_full().h_full().fill(t.k.c.layer_02)
    }

    fn view(t: Theme<'static>) -> El {
        ChoiceCards::new("Layout")
            .card(
                ChoiceCard::new("Tabs")
                    .description("Across the top")
                    .picture(sketch(t))
                    .chosen(true)
                    .on_press(|s: &mut Mounted, _: &mut Tx| s.log.push("tabs"))
                    .build(t)
                    .key("tabs"),
            )
            .card(ChoiceCard::new("Sidebar").picture(sketch(t)).on_press(|s: &mut Mounted, _: &mut Tx| s.log.push("sidebar")).build(t).key("sidebar"))
            .build(t)
    }

    fn within(rt: &rune::Runtime<Mounted>, parent: &str, child: &str) -> bool {
        let p = info(rt, parent);
        rt.elements().iter().any(|e| e.key.as_deref() == Some(child) && e.path.starts_with(&p.path) && e.path != p.path)
    }

    #[test]
    fn forms_choice_card_is_a_named_radio_that_says_whether_it_is_chosen() {
        for t in both() {
            let rt = mount(t, view);
            let (tabs, side) = (info(&rt, "tabs"), info(&rt, "sidebar"));
            assert_eq!((tabs.role, side.role), ("radio", "radio"));
            assert_eq!((tabs.label.as_deref(), side.label.as_deref()), (Some("Tabs"), Some("Sidebar")));
            assert!(tabs.focusable && side.focusable);
            assert_eq!(tabs.rect[2], CARD_W);
            assert_eq!(states(&rt, "tabs"), r#"["checked"]"#);
            assert_eq!(states(&rt, "sidebar"), r#"["unchecked"]"#);
            let node = a11y(&rt, "tabs").map(|n| n.to_string()).unwrap_or_default();
            assert!(node.contains("Across the top"), "the description is read: {node}");
        }
    }

    #[test]
    fn forms_choice_card_check_badge_and_thick_border_only_when_chosen() {
        for t in both() {
            let rt = mount(t, view);
            assert!(within(&rt, "tabs", "check") && !within(&rt, "sidebar", "check"));
            let (card, badge) = (info(&rt, "tabs"), crate::elements::testing::inside(&rt, "tabs", "check"));
            assert_eq!((badge.rect[2], badge.rect[3], badge.radius), (BADGE, BADGE, BADGE / 2.0));
            // Outside the corner, so it can never be mistaken for the focus ring.
            assert_eq!(badge.rect[1], card.rect[1] - BADGE_OUT);
            assert_eq!(badge.rect[0] + badge.rect[2], card.rect[0] + card.rect[2] + BADGE_OUT);
            assert!(a11y(&rt, "check").is_none(), "the badge is decoration: the card says it is checked");
            let (on, off) =
                (crate::elements::testing::inside(&rt, "tabs", "chosen-border"), crate::elements::testing::inside(&rt, "sidebar", "chosen-border"));
            assert_eq!((on.opacity, off.opacity), (1.0, 0.0));
            assert_eq!(on.border_color, Some(t.k.c.border_strong));
            assert_ne!(on.border_color, Some(t.k.c.border_focus), "a choice is never drawn in the focus ink");
        }
    }

    #[test]
    fn forms_choice_card_dims_the_picture_of_the_cards_not_chosen() {
        let rt = mount(both()[0], view);
        let on = crate::elements::testing::inside(&rt, "tabs", "picture");
        let off = crate::elements::testing::inside(&rt, "sidebar", "picture");
        assert_eq!((on.opacity, off.opacity), (1.0, PICTURE_REST_OPACITY));
        assert!(on.rect[1] >= info(&rt, "tabs").rect[1] + PICTURE_INSET);
    }

    #[test]
    fn forms_choice_cards_are_one_tab_stop_landing_on_the_chosen_card() {
        use rune::{Key, KeyEvent, Mods};
        let mut rt = mount(both()[0], view);
        let focused = |rt: &rune::Runtime<Mounted>| rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
        let press = |rt: &mut rune::Runtime<Mounted>, key: Key| {
            rt.key(KeyEvent { key, mods: Mods::default() });
            rt.frame(0.0);
        };
        let chosen = ["tabs", "sidebar"].into_iter().find(|k| states(&rt, k).contains("\"checked\""));
        press(&mut rt, Key::Tab);
        assert_eq!(focused(&rt).as_deref(), chosen, "Tab lands on the chosen card");
        // The group is the window's only stop, so a second Tab wraps back to the chosen card,
        // never to the other one.
        press(&mut rt, Key::Tab);
        assert_eq!(focused(&rt).as_deref(), chosen, "the other card is no Tab stop of its own");
        press(&mut rt, Key::Right);
        assert_eq!(focused(&rt).as_deref(), Some("sidebar"), "the arrows move between the cards");
    }

    #[test]
    fn forms_choice_card_press_runs_its_own_handler() {
        let mut rt = mount(both()[1], view);
        click(&mut rt, "sidebar");
        click(&mut rt, "tabs");
        assert_eq!(rt.state.log, ["sidebar", "tabs"]);
    }

    #[test]
    fn forms_choice_card_group_is_a_named_radiogroup_with_a_gap() {
        for t in both() {
            let rt = mount(t, view);
            let group = info(&rt, "choice-cards");
            assert_eq!((group.role, group.label.as_deref()), ("radiogroup", Some("Layout")));
            let (a, b) = (info(&rt, "tabs").rect, info(&rt, "sidebar").rect);
            assert_eq!(b[0] - (a[0] + a[2]), SPACE.md);
            assert_eq!(a[1], b[1], "in a row");
        }
    }

    #[test]
    fn forms_choice_card_without_a_picture_is_its_name_alone() {
        fn bare(t: Theme<'static>) -> El {
            ChoiceCard::new("Plain").build(t).key("plain")
        }
        let rt = mount(both()[0], bare);
        assert!(!within(&rt, "plain", "picture-box"));
        assert_eq!(info(&rt, "plain").label.as_deref(), Some("Plain"));
    }
}
