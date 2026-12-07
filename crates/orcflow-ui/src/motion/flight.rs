//! Flight: one element that flies between two places.
//!
//! A [`Flight`] is Rune's shared-element motion (`El::matched`) with the library's timing, so an
//! app names the id once and does not hand-wire `matched` and `matched_motion` at both ends.
//!
//! ```ignore
//! let fly = Flight::new("chip");
//! // In one place:
//! let chip = fly.apply(el().key("chip-tray").size(72.0, 32.0).fill(accent));
//! // In the other (a different branch of the view, or another layer):
//! let chip = fly.apply(el().key("chip-shelf").size(72.0, 32.0).fill(accent));
//! ```
//!
//! - **One id, two places, one at a time**: both ends carry the same id, and only one of them
//!   is in the tree at any moment. The commit that takes one away and mounts the other starts
//!   the new one exactly where the old one was seen, with its velocity, corner radius, fill and
//!   opacity, and it settles into its own place on [`FLY`] (0.42 s, no bounce). The old one
//!   leaves at once and plays no transition of its own. Ids are per window, so the two places
//!   may sit in different layouts, or one on the page and one on an overlay layer.
//! - **A commit nothing asked for lands at once**: a flight plays only in a commit a press, key
//!   or other event started (the same rule as every Rune entrance); a view that re-renders by
//!   itself puts the element in its new place without flying.
//! - **Reduce Motion**: Rune matches nothing. The element that leaves exits and the one that
//!   mounts enters by their own transitions, in place: give each one a
//!   [`presence`](super::presence) preset and they cross-fade where they stand; with none, the
//!   new one is there at once. Nothing travels.
//! - **What is drawn while it flies**: it draws above the whole window at its own opacity,
//!   inside its destination's clips, and its children keep their final layout, scaled to cover
//!   the moving frame (a picture that fills its box zooms without distorting; text moves with
//!   its box and keeps its size). [`Flight::crop`] keeps children at their own size from the
//!   leading edge instead, for a row whose width changes as it flies. [`Flight::in_place`] keeps
//!   it in its destination's paint order (a selection pill that stays behind its labels).
//! - **Two elements, not one that moves**: the ends are different nodes, one leaving as the
//!   other mounts (two keys, or two parents). One node that only changes its place is an
//!   ordinary layout move on the window's own spring, and never a flight.
//! - **Keys**: a flight adds none; key each end as usual.

use rune::{Anim, El};

use crate::foundations::motion::FLY;

/// `Flight::new("chip").crop(true).apply(el)`: what it takes for an element to fly between
/// places.
#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    id: String,
    crop: bool,
    in_place: bool,
    anim: Anim,
}

impl Flight {
    /// A flight named `id`, on [`FLY`], its children scaled to cover the moving frame, drawn
    /// above the window. Every element that is one end of it takes the same `id`.
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into(), crop: false, in_place: false, anim: FLY.into() }
    }

    /// While it flies, children keep their final size, from the frame's leading edge and
    /// cropped to it, instead of scaling to cover it: for a row (an avatar and a title) whose
    /// width changes as it flies.
    pub fn crop(mut self, on: bool) -> Self {
        self.crop = on;
        self
    }

    /// While it flies it stays in its destination's paint order and compositing layers (clips,
    /// opacity, blur) instead of lifting above the window: a pill behind the labels that
    /// follow it in the same container.
    pub fn in_place(mut self, on: bool) -> Self {
        self.in_place = on;
        self
    }

    /// The curve the flight runs on, for a flight that should not take [`FLY`] (a spring, a
    /// timed [`Curve::tween`](rune::Curve::tween)).
    ///
    /// A flight is a spring or a curve like any other: pass `Spring::new(0.6, 0.0)`.
    pub fn motion(mut self, anim: impl Into<Anim>) -> Self {
        self.anim = anim.into();
        self
    }

    /// The id both ends share.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// `e` as one end of this flight.
    pub fn apply(&self, e: El) -> El {
        let mut e = e.matched(self.id.clone()).matched_motion(self.anim);
        if self.crop {
            e = e.matched_crop();
        }
        if self.in_place {
            e = e.matched_in_place();
        }
        e
    }
}

#[cfg(test)]
mod tests {
    use rune::{Cx, ElementInfo, Env, Runtime, Spring, Transition, el};

    use super::*;
    use crate::elements::testing::{both, click, info};
    use crate::foundations::Theme;

    /// The chip's two places, left and right, as the window's x of each.
    const FROM: f32 = 20.0;
    const TO: f32 = 300.0;
    const SIZE: [f32; 2] = [60.0, 30.0];
    const FRAME: f64 = 1.0 / 60.0;
    /// What a 0.42 s spring takes to come within a point of its end, in frames, at least and at most.
    const FLY_FRAMES: [usize; 2] = [10, 45];
    /// More frames than a flight takes at rest.
    const FRAMES: usize = 150;

    struct Fl {
        t: Theme<'static>,
        right: bool,
        fly: Flight,
    }

    fn root(s: &Fl, _: &mut Cx<Fl>) -> El {
        // The two ends are different elements (a flight needs one to leave as the other mounts).
        let chip = s.fly.apply(el().key(chip_key(s)).size(SIZE[0], SIZE[1]).fill(s.t.p.accent).transition(Transition::opacity()));
        let x = if s.right { TO } else { FROM };
        el().key("window")
            .w_full()
            .h_full()
            .child(
                el().key("go")
                    .absolute(20.0, 200.0)
                    .size(60.0, 28.0)
                    .role("button")
                    .label("Go")
                    .focusable(true)
                    .on_press(|s: &mut Fl| s.right = !s.right),
            )
            .child(chip.absolute(x, 40.0))
    }

    fn chip_key(s: &Fl) -> &'static str {
        if s.right { "chip-right" } else { "chip-left" }
    }

    /// The end of the flight that is in the tree now.
    fn chip(rt: &Runtime<Fl>) -> ElementInfo {
        info(rt, chip_key(&rt.state))
    }

    fn mount_fl(t: Theme<'static>, fly: Flight, reduced: bool) -> Runtime<Fl> {
        let mut rt = Runtime::new(Fl { t, right: false, fly }, root, (480.0, 360.0), Env::new(t.dark(), 2.0));
        rt.set_system_reduced_motion(reduced);
        rt.frame(0.0);
        rt
    }

    /// The chip's x after each frame of the flight a press starts.
    fn xs(rt: &mut Runtime<Fl>) -> Vec<f32> {
        click(rt, "go");
        (0..FRAMES)
            .map(|_| {
                rt.frame(FRAME);
                chip(rt).rect[0]
            })
            .collect()
    }

    #[test]
    fn motion_flight_flies_between_its_places_and_rests_at_the_new_one() {
        for t in both() {
            let mut rt = mount_fl(t, Flight::new("chip"), false);
            assert_eq!(chip(&rt).rect[0], FROM);
            let xs = xs(&mut rt);
            assert!(xs.iter().any(|&x| x > FROM + 1.0 && x < TO - 1.0), "mid-flight it is between the two places: {xs:?}");
            assert!(xs.windows(2).all(|w| w[1] >= w[0] - 1e-3), "it only moves one way: {xs:?}");
            assert_eq!(xs.last().copied(), Some(TO), "at rest it is at the new place");
            assert_eq!(chip(&rt).rect[1], 40.0);
        }
    }

    #[test]
    fn motion_flight_comes_back_the_other_way() {
        let mut rt = mount_fl(both()[0], Flight::new("chip"), false);
        xs(&mut rt);
        let back = xs(&mut rt);
        assert!(back.iter().any(|&x| x > FROM + 1.0 && x < TO - 1.0), "{back:?}");
        assert_eq!(back.last().copied(), Some(FROM));
    }

    #[test]
    fn motion_flight_takes_the_fly_curve_unless_given_another() {
        // Frames until the chip is within a point of the new place.
        let arrives = |fly: Flight| {
            let xs = xs(&mut mount_fl(both()[0], fly, false));
            xs.iter().position(|&x| (x - TO).abs() < 1.0).unwrap_or(FRAMES)
        };
        let fly = arrives(Flight::new("chip"));
        assert!(fly >= FLY_FRAMES[0] && fly <= FLY_FRAMES[1], "FLY takes about 0.42 s: {fly} frames");
        let (quick, slow) = (arrives(Flight::new("chip").motion(Spring::new(0.1, 0.0))), arrives(Flight::new("chip").motion(Spring::new(1.2, 0.0))));
        assert!(quick < fly && fly < slow, "the curve given is the one it flies on: {quick}, {fly}, {slow} frames");
        assert_eq!(Flight::new("chip").id(), "chip");
    }

    #[test]
    fn motion_flight_crop_and_in_place_are_opt_in() {
        let plain = Flight::new("chip");
        assert_eq!(plain, Flight::new("chip").crop(false).in_place(false));
        assert_ne!(plain, plain.clone().crop(true));
        assert_ne!(plain, plain.clone().in_place(true));
        // Either still flies between its places and rests at the new one.
        for fly in [plain.clone().crop(true), plain.in_place(true)] {
            let mut rt = mount_fl(both()[1], fly, false);
            assert_eq!(xs(&mut rt).last().copied(), Some(TO));
        }
    }

    #[test]
    fn motion_flight_matches_nothing_under_reduce_motion() {
        for t in both() {
            let mut rt = mount_fl(t, Flight::new("chip"), true);
            let xs = xs(&mut rt);
            assert!(xs.iter().all(|&x| x == FROM || x == TO), "no rect between the two places: {xs:?}");
            assert_eq!(xs.last().copied(), Some(TO), "it still ends at the new place");
        }
    }
}
