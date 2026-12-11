//! Flights.
//!
//! An element that flies between two places ([`Flight`]), and the enter and exit presets
//! ([`presence`]), each live: a button moves the chip from the tray to the shelf and back, and
//! another shows and hides two cards. The chip is two elements, one leaving as the other
//! mounts, that share a flight id; the cards are one element each, entering and leaving on
//! their preset (exits quicker than enters). Under Reduce motion nothing flies or grows: the
//! chip leaves one box and appears in the other, and the cards cross-fade. A still of the page
//! (its golden) shows the chip on the tray and both cards present.
//!
//! The page's state sits in a kernel slot ([`FLIGHTS`]) that the first press fills: until then
//! the page draws its first places, so the page needs no feature in `lib.rs`.

use rune::{Cx, El, Transition, Tx, col, el, row};
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant, Tag};
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme, Tone};
use sleipnir_ui::motion::flight::Flight;
use sleipnir_ui::motion::presence;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section, tiles};

/// The flight id both ends of the chip carry.
const CHIP: &str = "flights-chip";
/// The size of a box the chip rests in, and of a presence card.
const BOX_W: f32 = 168.0;
const BOX_H: f32 = 88.0;
const CARD_W: f32 = 216.0;
const CARD_H: f32 = 76.0;

/// Where the chip is, and whether the cards are shown.
#[derive(Default)]
struct FlightsState {
    on_shelf: bool,
    hidden: bool,
}

/// The page's state, put in the kernel's slots by the first press.
static FLIGHTS: Slot<FlightsState> = Slot::new();

/// The page's state now: the first places until a press.
fn current(s: &App) -> (bool, bool) {
    s.kernel.slots.try_get(&FLIGHTS).map_or((false, false), |f| (f.on_shelf, f.hidden))
}

/// A button that changes the page's state.
fn control(t: Theme, key: &str, label: &str, step: fn(&mut FlightsState)) -> El {
    Button::new(label)
        .variant(ButtonVariant::Neutral)
        .on_press(move |s: &mut App, _: &mut Tx| step(s.kernel.slots.get_or_default(&FLIGHTS)))
        .build(t.k)
        .key(key.to_owned())
}

fn move_chip(f: &mut FlightsState) {
    f.on_shelf = !f.on_shelf;
}

fn show_or_hide(f: &mut FlightsState) {
    f.hidden = !f.hidden;
}

/// A raised panel under its caption.
fn panel(t: Theme, key: &str, caption: &str, w: f32, h: f32, body: Option<El>) -> El {
    let inner = el()
        .key(format!("{key}-box"))
        .w(w)
        .h(h)
        .padding(SPACE.sm)
        .radius(RADIUS.md)
        .fill(t.k.c.bg_base)
        .border(t.hair, t.border_muted())
        .children(body);
    col().key(key.to_owned()).gap(SPACE.xs).child(t.typeset(TextRole::Description, caption).key(format!("{key}-caption"))).child(inner)
}

/// The chip, as the end of its flight that is in the box named `place`.
fn chip(t: Theme, place: &str) -> El {
    Flight::new(CHIP).apply(Tag::new("Draft").tone(Tone::Accent).build(t).key(format!("flights-chip-{place}")))
}

fn places(t: Theme, on_shelf: bool) -> El {
    let (tray, shelf) = if on_shelf { (None, Some(chip(t, "shelf"))) } else { (Some(chip(t, "tray")), None) };
    let boxes =
        tiles("flights-places", vec![panel(t, "flights-tray", "Tray", BOX_W, BOX_H, tray), panel(t, "flights-shelf", "Shelf", BOX_W, BOX_H, shelf)]);
    let label = if on_shelf { "Move to tray" } else { "Move to shelf" };
    let controls = row().key("flights-place-controls").child(control(t, "flights-move", label, move_chip));
    col().key("flights-place-demo").gap(SPACE.lg).child(boxes).child(controls)
}

/// A card that comes and goes on `preset`.
fn card(t: Theme, key: &str, title: &str, line: &str, preset: Transition) -> El {
    el().key(key.to_owned())
        .w(CARD_W)
        .h(CARD_H)
        .padding(SPACE.sm)
        .radius(RADIUS.md)
        .fill(t.k.c.layer_01)
        .border(t.hair, t.border_muted())
        .transition(preset)
        .child(
            col()
                .w_full()
                .gap(SPACE.xxs)
                .child(t.typeset(TextRole::Row, title).key(format!("{key}-title")))
                .child(t.typeset(TextRole::Description, line).wrap().w_full().key(format!("{key}-line"))),
        )
}

fn presences(t: Theme, hidden: bool) -> El {
    let mut cards = row().key("flights-cards").h(CARD_H).gap(SPACE.lg);
    if !hidden {
        cards = cards.child(card(t, "flights-fade", "Fade", "Opacity alone: for a row or a line of text.", presence::fade())).child(card(
            t,
            "flights-soft",
            "Soft",
            "Opacity and a slight grow: for a card or a toast.",
            presence::soft(),
        ));
    }
    let label = if hidden { "Show the cards" } else { "Hide the cards" };
    let controls = row().key("flights-presence-controls").child(control(t, "flights-toggle", label, show_or_hide));
    col().key("flights-presence-demo").gap(SPACE.lg).child(cards).child(controls)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let (on_shelf, hidden) = current(s);
    page(
        t,
        "flights",
        "Flights",
        "One element, two places: it flies between them instead of vanishing and reappearing.",
        vec![
            section(t, "section-flight", "Flight: the chip leaves one box as it mounts in the other", places(t, on_shelf)),
            section(t, "section-presence", "Presence: how an element arrives and leaves; exits are quicker", presences(t, hidden)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Runtime;
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    const FRAME: f64 = 1.0 / 60.0;
    /// Frames for the page's rows to lay out, and for a flight or a presence to rest.
    const SETTLE: usize = 120;

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&crate::DEF), true);
        rt.update(|s, _| views::open(s, "flights"));
        settle(&mut rt);
        rt
    }

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(FRAME);
        }
    }

    /// The rect of the element keyed `key`, unless it is gone or leaving.
    fn rect_of(rt: &Runtime<App>, key: &str) -> Option<[f32; 4]> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).map(|e| e.rect)
    }

    /// The chip's x after each frame it is on the page, once `go` has been pressed.
    fn chip_xs(rt: &mut Runtime<App>, key: &str) -> Vec<f32> {
        click(rt, "flights-move");
        (0..SETTLE)
            .filter_map(|_| {
                rt.frame(FRAME);
                rect_of(rt, key).map(|r| r[0])
            })
            .collect()
    }

    #[test]
    fn gallery_flights_page_shows_the_chip_on_the_tray_and_both_cards_with_named_buttons() {
        let rt = opened();
        for key in ["flights-chip-tray", "flights-fade", "flights-soft", "flights-move", "flights-toggle"] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        assert!(!shown(&rt, "flights-chip-shelf"));
        for (key, name) in [("flights-move", "Move to shelf"), ("flights-toggle", "Hide the cards")] {
            let label = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.label);
            assert_eq!(label.as_deref(), Some(name));
        }
    }

    #[test]
    fn gallery_flights_a_press_flies_the_chip_to_the_shelf_and_back() {
        let mut rt = opened();
        let from = rect_of(&rt, "flights-chip-tray").unwrap_or_default();
        let xs = chip_xs(&mut rt, "flights-chip-shelf");
        let to = rect_of(&rt, "flights-chip-shelf").unwrap_or_default();
        assert!(to[0] > from[0] + BOX_W / 2.0, "the shelf is beside the tray: {from:?} {to:?}");
        assert!(xs.iter().any(|&x| x > from[0] + 1.0 && x < to[0] - 1.0), "mid-flight it is between the boxes: {xs:?}");
        assert_eq!(xs.last().copied(), Some(to[0]), "it rests in the shelf");
        assert!(!shown(&rt, "flights-chip-tray"));
        let back = chip_xs(&mut rt, "flights-chip-tray");
        assert!(back.iter().any(|&x| x > from[0] + 1.0 && x < to[0] - 1.0), "{back:?}");
        assert_eq!(rect_of(&rt, "flights-chip-tray"), Some(from), "and back to the tray");
    }

    #[test]
    fn gallery_flights_the_cards_leave_and_return_on_their_presets() {
        let mut rt = opened();
        click(&mut rt, "flights-toggle");
        settle(&mut rt);
        assert!(!shown(&rt, "flights-fade") && !shown(&rt, "flights-soft"), "hidden");
        click(&mut rt, "flights-toggle");
        settle(&mut rt);
        for key in ["flights-fade", "flights-soft"] {
            let e = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key));
            assert!(e.is_some_and(|e| e.opacity == 1.0 && e.scale == 1.0), "{key} is whole at rest");
        }
    }
}
