//! Modal: a card over a scrim, centred at one of Desktop's [`DialogSize`]s.
//!
//! `Modal::new("rename", card).size(DialogSize::Large).fit(Fit::Content).on_close(..).build(t,
//! layer)` pushes two elements onto the view's overlay `layer`, keyed from the key the caller
//! gives:
//!
//! - `<key>-scrim`: the window filled with the theme's scrim, fading in on [`motion::OVERLAY`];
//! - `<key>-modal`: the layer that centres the card (or, for a large or anchored one that fits
//!   its content, keeps its top edge where the full height would put it, so only its bottom
//!   edge moves as the content changes). It grows in from [`motion::DIALOG_FROM`] with a fade
//!   on [`motion::OVERLAY`], text and all, so the card moves as one surface, and leaves on the
//!   same spring shortened by [`EXIT_RATIO`]. It scales about the window's centre, which is the
//!   card's own for a centred one and 4 % off for one that keeps its top edge.
//!
//! The card is whatever the caller builds, usually a
//! [`DialogPanel`](crate::overlay::dialog::DialogPanel); the modal sizes it (its width, and its
//! height or the most it grows to) with [`crate::widgets::sized`]; at the default `Fit::Fixed`
//! give a `DialogPanel` `.stretch(true)` so its footer sits at the foot. It is Rune's modal: focus is
//! trapped in the card, the page behind is inert, and focus returns to the opener when it goes.
//! With `.on_close(..)`, Escape and a press outside the card call it; without, the modal is
//! trapped and only its own controls close it. `.click_outside(false)` keeps Escape and drops
//! the outside press.
//!
//! The window the card clamps to is [`DEFAULT_WINDOW`] unless `.window([w, h])` says otherwise:
//! a view that knows its window passes `crate::widgets::dialog_window(cx, zoom)`.
//! Whether the modal is open is the app's: build it only while it is.

use std::rc::Rc;

use rune::{El, SpringPair, Transition, Tx};

use crate::foundations::{Theme, motion};
use crate::widgets::{DialogSize, Fit, sized_modal};

/// The window a modal clamps to when the caller gives none: `crate::widgets::dialog_window`'s
/// own fallback at zoom 1.
pub const DEFAULT_WINDOW: [f32; 2] = [1280.0, 820.0];

/// How much of the entrance's time a modal takes to leave: exits run shorter than entrances.
pub const EXIT_RATIO: f32 = 0.75;

/// A callback of the caller's, kept so it can answer a press and a dismissal both (the cross or
/// Cancel, and Escape or a press outside), whatever the app's state type is.
#[derive(Clone)]
pub(crate) struct Callback {
    press: Rc<dyn Fn(El) -> El>,
    dismiss: Rc<dyn Fn(El, bool) -> El>,
}

impl Callback {
    pub(crate) fn new<S: 'static>(f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        let on_press = f.clone();
        Self {
            press: Rc::new(move |e| {
                let f = on_press.clone();
                e.on_press_tx(move |s: &mut S, tx: &mut Tx| f(s, tx))
            }),
            dismiss: Rc::new(move |e, outside| {
                let f = f.clone();
                e.modal_tx(outside, move |s: &mut S, tx: &mut Tx| f(s, tx))
            }),
        }
    }

    /// `e` runs the callback when pressed.
    pub(crate) fn on_press(&self, e: El) -> El {
        (self.press)(e)
    }

    /// `e` is a modal that runs the callback on Escape, and on a press outside it when `outside`.
    pub(crate) fn dismiss(&self, e: El, outside: bool) -> El {
        (self.dismiss)(e, outside)
    }
}

/// `Modal::new("rename", card).size(DialogSize::Large).on_close(|s: &mut App, _| s.rename = None)
/// .build(t, layer)`.
pub struct Modal {
    key: String,
    card: El,
    size: DialogSize,
    fit: Fit,
    window: [f32; 2],
    outside: bool,
    close: Option<Callback>,
}

impl Modal {
    pub fn new(key: impl Into<String>, card: El) -> Self {
        Self { key: key.into(), card, size: DialogSize::Normal, fit: Fit::Fixed, window: DEFAULT_WINDOW, outside: true, close: None }
    }

    /// The card's preset width and height (default [`DialogSize::Normal`]).
    pub fn size(mut self, size: DialogSize) -> Self {
        self.size = size;
        self
    }

    /// How its height follows the content (default [`Fit::Fixed`], the size's height).
    pub fn fit(mut self, fit: Fit) -> Self {
        self.fit = fit;
        self
    }

    /// The window the card clamps to, in points (default [`DEFAULT_WINDOW`]).
    pub fn window(mut self, window: [f32; 2]) -> Self {
        self.window = window;
        self
    }

    /// Whether a press outside the card closes it (default yes, with [`Modal::on_close`]).
    pub fn click_outside(mut self, on: bool) -> Self {
        self.outside = on;
        self
    }

    /// Escape and a press outside the card ask to close: the app closes it.
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.close = Some(Callback::new(f));
        self
    }

    /// [`Modal::on_close`] for a callback a component already holds.
    pub(crate) fn on_close_with(mut self, close: Option<Callback>) -> Self {
        self.close = close;
        self
    }

    pub fn build(self, t: Theme, layer: &mut Vec<El>) {
        let card = match &self.close {
            Some(close) => close.dismiss(self.card, self.outside),
            None => self.card.modal_trap(),
        };
        let springs = SpringPair::with_exit_ratio(motion::OVERLAY, EXIT_RATIO);
        let mut parts = sized_modal(&self.key, t.p, self.size, self.fit, self.window, card).into_iter();
        if let Some(scrim) = parts.next() {
            layer.push(scrim.a11y_hidden().transition(Transition::opacity().springs(springs)));
        }
        if let Some(centre) = parts.next() {
            layer.push(centre.transition(Transition::scale(motion::DIALOG_FROM).springs(springs)));
        }
    }
}

#[cfg(test)]
mod tests {
    use rune::{Key, KeyEvent, Mods, el};

    use super::*;
    use crate::elements::testing::{Layered, a11y, both, click, info, mount_layered};
    use crate::foundations::{RADIUS, SPACE};
    use crate::overlay::dialog::DialogPanel;

    const WIN: [f32; 2] = [480.0, 360.0];

    fn card(t: Theme) -> El {
        DialogPanel::new("m-card", "Rename").child(el().key("m-field").h(40.0).w_full()).footer(vec![]).build(t)
    }

    fn view(s: &Layered, layer: &mut Vec<El>) -> El {
        if s.open {
            Modal::new("m", card(s.t)).window(WIN).on_close(|s: &mut Layered, _: &mut Tx| s.log.push("close")).build(s.t, layer);
        }
        opener()
    }

    fn opener() -> El {
        el().key("opener").size(80.0, 28.0).role("button").label("Open").focusable(true).on_press(|s: &mut Layered| s.open = true)
    }

    fn escape(rt: &mut rune::Runtime<Layered>) {
        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
        rt.frame(0.0);
    }

    fn key_of(rt: &rune::Runtime<Layered>, key: &str) -> Option<rune::ElementInfo> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key))
    }

    #[test]
    fn overlay_modal_pushes_a_scrim_and_a_centring_layer() {
        for t in both() {
            let rt = mount_layered(t, view);
            let (scrim, layer) = (info(&rt, "m-scrim"), info(&rt, "m-modal"));
            assert_eq!(scrim.fill, t.p.scrim, "the scrim is the theme's");
            assert_eq!((scrim.rect, layer.rect), ([0.0, 0.0, WIN[0], WIN[1]], [0.0, 0.0, WIN[0], WIN[1]]), "both fill the window");
            assert!(a11y(&rt, "m-scrim").is_none(), "the scrim is out of the tree");
            let dialog = a11y(&rt, "m-card").map(|n| (n["role"].clone(), n["name"].clone()));
            assert_eq!(dialog, Some(("dialog".into(), "Rename".into())));
        }
    }

    #[test]
    fn overlay_modal_centres_a_fixed_card_at_its_size_clamped_to_the_window() {
        let rt = mount_layered(both()[0], view);
        let c = info(&rt, "m-card");
        let size = DialogSize::Normal;
        assert_eq!((c.rect[2], c.rect[3]), (size.width(WIN[0]), size.height(WIN[1])));
        assert_eq!(c.rect[2], WIN[0] - 2.0 * SPACE.lg, "the window less 16 a side");
        assert_eq!((c.rect[0], c.rect[1]), ((WIN[0] - c.rect[2]) / 2.0, (WIN[1] - c.rect[3]) / 2.0), "centred");
        assert_eq!(c.radius, RADIUS.xl);
    }

    fn large(s: &Layered, layer: &mut Vec<El>) -> El {
        Modal::new("m", card(s.t)).size(DialogSize::Large).fit(Fit::Content).window(WIN).build(s.t, layer);
        opener()
    }

    fn normal_fit(s: &Layered, layer: &mut Vec<El>) -> El {
        Modal::new("m", card(s.t)).fit(Fit::Content).window(WIN).build(s.t, layer);
        opener()
    }

    #[test]
    fn overlay_modal_large_fitting_card_keeps_its_top_edge() {
        let rt = mount_layered(both()[0], large);
        let c = info(&rt, "m-card");
        let size = DialogSize::Large;
        assert_eq!(c.rect[1], size.top(WIN[1]), "the top edge is where the full height puts it");
        assert!(c.rect[3] < size.height(WIN[1]), "it fits its content, so only its foot moves");
        assert_eq!(c.rect[2], size.width(WIN[0]).min(WIN[0] - 2.0 * SPACE.lg), "clamped to the window");
    }

    #[test]
    fn overlay_modal_normal_fitting_card_stays_centred() {
        let rt = mount_layered(both()[0], normal_fit);
        let c = info(&rt, "m-card");
        assert!(c.rect[3] < DialogSize::Normal.height(WIN[1]));
        assert_eq!(c.rect[1], (WIN[1] - c.rect[3]) / 2.0);
    }

    #[test]
    fn overlay_modal_escape_asks_to_close() {
        let mut rt = mount_layered(both()[0], view);
        escape(&mut rt);
        assert_eq!(rt.state.log, ["close"]);
    }

    #[test]
    fn overlay_modal_a_press_outside_asks_to_close_and_one_inside_does_not() {
        let mut rt = mount_layered(both()[0], view);
        click(&mut rt, "m-field");
        assert!(rt.state.log.is_empty(), "inside the card");
        rt.pointer_down(2.0, 2.0);
        rt.pointer_up(2.0, 2.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["close"], "on the scrim");
    }

    fn no_close(s: &Layered, layer: &mut Vec<El>) -> El {
        Modal::new("m", card(s.t)).window(WIN).build(s.t, layer);
        opener()
    }

    fn no_outside(s: &Layered, layer: &mut Vec<El>) -> El {
        Modal::new("m", card(s.t)).window(WIN).click_outside(false).on_close(|s: &mut Layered, _: &mut Tx| s.log.push("close")).build(s.t, layer);
        opener()
    }

    #[test]
    fn overlay_modal_without_on_close_is_trapped_and_keeps_the_outside_press_from_closing() {
        let mut rt = mount_layered(both()[0], no_close);
        escape(&mut rt);
        rt.pointer_down(2.0, 2.0);
        rt.pointer_up(2.0, 2.0);
        rt.frame(0.0);
        assert!(key_of(&rt, "m-card").is_some_and(|e| !e.exiting), "still open");
        let mut rt = mount_layered(both()[0], no_outside);
        rt.pointer_down(2.0, 2.0);
        rt.pointer_up(2.0, 2.0);
        rt.frame(0.0);
        assert!(rt.state.log.is_empty(), "click_outside(false) leaves the press out");
        escape(&mut rt);
        assert_eq!(rt.state.log, ["close"], "Escape still asks");
    }

    #[test]
    fn overlay_modal_grows_in_from_the_dialog_scale_and_leaves_on_a_shorter_spring() {
        let mut rt = mount_layered(both()[0], view);
        rt.update(|s, _| s.open = false);
        rt.frame(1.0);
        rt.update(|s, _| s.open = true);
        rt.frame(0.0);
        let start = info(&rt, "m-modal").scale;
        assert!((motion::DIALOG_FROM - 0.001..1.0).contains(&start), "starts at {start}");
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(info(&rt, "m-modal").scale, 1.0, "settled");
        rt.update(|s, _| s.open = false);
        rt.frame(1.0 / 60.0);
        let leaving = key_of(&rt, "m-modal");
        assert!(leaving.is_some_and(|e| e.exiting), "it leaves rather than vanishing");
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
        }
        assert!(key_of(&rt, "m-modal").is_none() && key_of(&rt, "m-scrim").is_none(), "gone once it has left");
    }

    #[test]
    fn overlay_modal_traps_focus_and_hands_it_back_to_the_opener() {
        let mut rt = mount_layered(both()[0], view);
        rt.update(|s, _| s.open = false);
        rt.frame(1.0);
        click(&mut rt, "opener");
        assert!(rt.state.open, "the opener opened it");
        let inside_card =
            |rt: &rune::Runtime<Layered>| rt.elements().into_iter().find(|e| e.focused).map(|e| e.path.starts_with(&info(rt, "m-card").path));
        assert_eq!(inside_card(&rt), Some(true), "focus opens inside the card");
        for _ in 0..3 {
            rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
            rt.frame(0.0);
            assert_eq!(inside_card(&rt), Some(true), "Tab stays in the card");
        }
        escape(&mut rt);
        rt.update(|s, _| s.open = false);
        rt.frame(1.0);
        let focused = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
        assert_eq!(focused.as_deref(), Some("opener"), "focus returns to the opener");
    }

    #[test]
    fn overlay_modal_scrim_is_the_themes_in_both() {
        for t in both() {
            let rt = mount_layered(t, view);
            assert_eq!(info(&rt, "m-scrim").fill, t.p.scrim);
        }
    }
}
