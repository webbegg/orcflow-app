//! Presence: how an element arrives when it is added to a view and leaves when it is removed.
//!
//! Two presets, both a [`Transition`] for `El::transition`:
//!
//! ```ignore
//! el().key("note").transition(presence::fade())   // opacity alone
//! el().key("card").transition(presence::soft())   // opacity and a slight scale
//! ```
//!
//! - **[`fade`]**: opacity alone, for anything that must not move or change size (a row in a
//!   list, a line of text, a badge).
//! - **[`soft`]**: opacity with a scale from [`DIALOG_FROM`] about the element's centre, the
//!   dialog's own grow: for a card, a toast or a popup panel that appears on its own.
//! - **Exits are quicker**: both arrive on [`ENTER`] and leave on [`EXIT`], so a thing that is
//!   dismissed gets out of the way sooner than it came.
//! - **Reduce Motion**: Rune does it, so neither preset has a variant. Under it a scale (like
//!   any travel, rotation or blur) jumps instead of easing, and opacity takes a short linear
//!   crossfade in place: [`soft`] then arrives and leaves as [`fade`] does, without growing.
//! - **Not for a flight**: an element that [`Flight`](super::flight::Flight)s between two
//!   places plays neither (it is matched); under Reduce Motion nothing is matched and the two
//!   ends enter and leave by these.

use rune::{Spring, SpringPair, Transition};

use crate::foundations::motion::{self, DIALOG_FROM};

/// What arrives: the library's swap-in spring.
pub const ENTER: Spring = motion::SWAP_IN;
/// What leaves, quicker than it came.
pub const EXIT: Spring = motion::SWAP_OUT;

const _: () = assert!(EXIT.duration < ENTER.duration);

/// The enter and exit springs both presets run on.
pub const SPRINGS: SpringPair = SpringPair::new(ENTER, EXIT);

/// Opacity alone, in on [`ENTER`] and out on [`EXIT`].
pub fn fade() -> Transition {
    Transition::opacity().springs(SPRINGS)
}

/// Opacity with a scale from [`DIALOG_FROM`] about the centre, in on [`ENTER`] and out on
/// [`EXIT`]. Under Reduce Motion Rune drops the scale and crossfades in place.
pub fn soft() -> Transition {
    Transition::scale(DIALOG_FROM).springs(SPRINGS)
}

#[cfg(test)]
mod tests {
    use rune::{Cx, El, Env, Runtime, el};

    use super::*;
    use crate::elements::testing::{both, click, info};
    use crate::foundations::Theme;

    const FRAME: f64 = 1.0 / 60.0;
    /// More frames than either spring takes.
    const FRAMES: usize = 60;

    struct Pr {
        t: Theme<'static>,
        on: bool,
        soft: bool,
    }

    fn root(s: &Pr, _: &mut Cx<Pr>) -> El {
        let toggle = el()
            .key("toggle")
            .absolute(10.0, 200.0)
            .size(60.0, 28.0)
            .role("button")
            .label("Toggle")
            .focusable(true)
            .on_press(|s: &mut Pr| s.on = !s.on);
        let mut window = el().key("window").w_full().h_full().child(toggle);
        if s.on {
            let preset = if s.soft { soft() } else { fade() };
            window = window.child(el().key("card").absolute(100.0, 40.0).size(120.0, 60.0).fill(s.t.p.accent).transition(preset));
        }
        window
    }

    fn mount_pr(soft: bool, reduced: bool) -> Runtime<Pr> {
        let t = both()[0];
        let mut rt = Runtime::new(Pr { t, on: false, soft }, root, (480.0, 360.0), Env::new(t.dark(), 2.0));
        rt.set_system_reduced_motion(reduced);
        rt.frame(0.0);
        rt
    }

    /// The card's (opacity, scale) after each frame, once a press has toggled it; `None` when it
    /// is gone from the tree.
    fn run(rt: &mut Runtime<Pr>) -> Vec<Option<(f32, f32)>> {
        click(rt, "toggle");
        (0..FRAMES)
            .map(|_| {
                rt.frame(FRAME);
                rt.elements().into_iter().find(|e| e.key.as_deref() == Some("card")).map(|e| (e.opacity, e.scale))
            })
            .collect()
    }

    /// Frames until the card is where it rests (or gone).
    fn frames(run: &[Option<(f32, f32)>], rest: Option<(f32, f32)>) -> usize {
        run.iter().position(|f| f.map(|(o, s)| (o, s)) == rest || (rest.is_none() && f.is_none())).unwrap_or(FRAMES)
    }

    #[test]
    fn motion_presence_fade_arrives_at_full_opacity_and_leaves() {
        let mut rt = mount_pr(false, false);
        let arrive = run(&mut rt);
        assert!(arrive.iter().flatten().any(|&(o, _)| o > 0.0 && o < 1.0), "it fades in: {arrive:?}");
        assert!(arrive.iter().flatten().all(|&(_, s)| s == 1.0), "and does not scale: {arrive:?}");
        assert_eq!(arrive.last().copied().flatten(), Some((1.0, 1.0)), "at rest it is whole");
        let leave = run(&mut rt);
        assert!(leave.iter().flatten().any(|&(o, _)| o > 0.0 && o < 1.0), "it fades out: {leave:?}");
        assert_eq!(leave.last().copied().flatten(), None, "and is gone");
    }

    #[test]
    fn motion_presence_soft_grows_from_a_slight_scale_to_full() {
        let mut rt = mount_pr(true, false);
        let arrive = run(&mut rt);
        let scales: Vec<f32> = arrive.iter().flatten().map(|&(_, s)| s).collect();
        assert!(scales.iter().any(|&s| (DIALOG_FROM..1.0).contains(&s)), "it starts small, no smaller than DIALOG_FROM: {scales:?}");
        assert_eq!(arrive.last().copied().flatten(), Some((1.0, 1.0)), "at rest it is at full opacity and size");
        let leave = run(&mut rt);
        assert!(leave.iter().flatten().any(|&(_, s)| (DIALOG_FROM..1.0).contains(&s)), "it shrinks as it goes: {leave:?}");
        assert_eq!(leave.last().copied().flatten(), None);
        assert_eq!(info(&rt, "toggle").rect[0], 10.0, "nothing else moved");
    }

    #[test]
    fn motion_presence_exits_are_quicker_than_enters() {
        assert_eq!((SPRINGS.enter, SPRINGS.exit), (ENTER, EXIT));
        for soft in [false, true] {
            let mut rt = mount_pr(soft, false);
            let (arrive, leave) = (run(&mut rt), run(&mut rt));
            let (coming, going) = (frames(&arrive, Some((1.0, 1.0))), frames(&leave, None));
            assert!(going < coming, "soft {soft}: left in {going} frames, arrived in {coming}");
        }
    }

    #[test]
    fn motion_presence_soft_is_fade_alone_under_reduce_motion() {
        // Rune itself drops the scale (it jumps) and crossfades opacity, so `soft` needs no variant.
        let mut rt = mount_pr(true, true);
        let arrive = run(&mut rt);
        assert!(arrive.iter().flatten().all(|&(_, s)| s == 1.0), "no scale: {arrive:?}");
        assert!(arrive.iter().flatten().any(|&(o, _)| o > 0.0 && o < 1.0), "it still fades in: {arrive:?}");
        assert_eq!(arrive.last().copied().flatten(), Some((1.0, 1.0)));
        let leave = run(&mut rt);
        assert!(leave.iter().flatten().all(|&(_, s)| s == 1.0), "none going out either: {leave:?}");
        assert!(leave.iter().flatten().any(|&(o, _)| o > 0.0 && o < 1.0), "it still fades out: {leave:?}");
        assert_eq!(leave.last().copied().flatten(), None);
    }
}
