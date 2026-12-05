//! ScrollArea: a scroller whose content fades softly at the edges it runs on past (hex's
//! faded scroll bodies).
//!
//! `ScrollArea::new("recent", rows).fade(false, true).build::<App>(t, viewport)` scrolls `rows`
//! in `viewport` (sized and styled by the caller: its height, its fill, a `grow`). The scroll is
//! keyed `<key>`.
//!
//! - **Fades** are Rune's scroll-edge fades ([`ScrollFade::strength`]): [`FADE`] points long,
//!   and their strength follows the content hidden under the edge, full once 15 points are
//!   hidden. So a viewport at its top shows its top edge hard, one at its bottom shows its
//!   bottom hard, and **a body that does not overflow has no fade at all**, with nothing to
//!   reserve for it: the content needs no padding for the fade. [`fade`](ScrollArea::fade) picks
//!   the edges (both by default); `fade(false, false)` is a plain scroller.
//! - **Rows brought into view** (`Tx::scroll_into_view`) stop [`FADE`] clear of a fading edge.
//! - **The bar** is [`Bar::ScrollView`]'s overlay thumb unless [`bar`](ScrollArea::bar) says
//!   otherwise: a native bar's gutter would narrow the content for a fade that wants it wide.

use rune::{El, ScrollFade};

use crate::foundations::{SPACE, Theme};
use crate::scroller::{Bar, scroller};

/// How far an edge's fade reaches into the content.
pub const FADE: f32 = SPACE.xl;

/// `ScrollArea::new("recent", rows).fade(true, true).bar(Bar::ScrollView)`.
pub struct ScrollArea {
    key: String,
    content: El,
    top: bool,
    bottom: bool,
    bar: Bar,
}

impl ScrollArea {
    pub fn new(key: impl Into<String>, content: El) -> Self {
        Self { key: key.into(), content, top: true, bottom: true, bar: Bar::ScrollView }
    }

    /// Which edges fade while content runs on past them: the top, the bottom.
    pub fn fade(mut self, top: bool, bottom: bool) -> Self {
        self.top = top;
        self.bottom = bottom;
        self
    }

    /// The scroll's bar.
    pub fn bar(mut self, bar: Bar) -> Self {
        self.bar = bar;
        self
    }

    /// `viewport` scrolling the content. `S` is the app state the scroller's measuring runs
    /// against.
    pub fn build<S: 'static>(self, t: Theme, viewport: El) -> El {
        let viewport = match edges(self.top, self.bottom) {
            Some(fade) => viewport.scroll_fade(fade).scroll_margin(FADE),
            None => viewport,
        };
        scroller(self.key).bar(self.bar).build::<S>(t.p, viewport, self.content)
    }
}

/// The fade for the edges that have one, or none.
fn edges(top: bool, bottom: bool) -> Option<ScrollFade> {
    let edge = ScrollFade::strength(FADE);
    match (top, bottom) {
        (true, true) => Some(edge),
        // The start keeps the viewport's own (no) clip.
        (false, true) => Some(edge.end_only()),
        (true, false) => Some(edge.with_end(ScrollFade::strength(0.0))),
        (false, false) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, both, info, mount};
    use rune::{col, el};

    fn rows(n: usize) -> El {
        col().children((0..n).map(|i| el().key(format!("row{i}")).w_full().h(40.0)))
    }

    fn viewport() -> El {
        col().w(200.0).h(120.0)
    }

    fn overflowing(t: Theme<'static>) -> El {
        ScrollArea::new("area", rows(10)).build::<Mounted>(t, viewport())
    }

    fn fitting(t: Theme<'static>) -> El {
        ScrollArea::new("area", rows(2)).build::<Mounted>(t, viewport())
    }

    #[test]
    fn layout_scroll_area_is_one_keyed_scroll_of_its_content() {
        for t in both() {
            let rt = mount(t, overflowing);
            let area = info(&rt, "area");
            assert_eq!(area.scroll_axes, [false, true]);
            assert_eq!((area.rect[2], area.rect[3]), (200.0, 120.0), "the caller's viewport sizes it");
            assert_eq!(info(&rt, "row0").rect[1], area.rect[1], "the content starts at the top, no padding for the fade");
            assert!(info(&rt, "row9").visible[3] < 1.0, "the rest is scrolled away");
        }
    }

    #[test]
    fn layout_scroll_area_fades_the_edges_it_is_told_to() {
        let edge = ScrollFade::strength(FADE);
        assert_eq!(edges(true, true), Some(edge));
        assert_eq!(edges(false, true), Some(edge.end_only()));
        assert_eq!(edges(true, false), Some(edge.with_end(ScrollFade::strength(0.0))));
        assert_eq!(edges(false, false), None);
        assert_eq!(FADE, SPACE.xl, "the fade length is a spacing token");
    }

    #[test]
    fn layout_scroll_area_rests_without_a_fade_when_it_fits() {
        // Rune's edge fade follows the content hidden under the edge: with none hidden the
        // viewport has nothing to scroll, so no fade is drawn and no room is kept for one.
        let rt = mount(both()[0], fitting);
        let area = info(&rt, "area");
        let (first, last) = (info(&rt, "row0"), info(&rt, "row1"));
        assert_eq!(first.rect[1], area.rect[1]);
        assert!(last.rect[1] + last.rect[3] <= area.rect[1] + area.rect[3], "all of it shows");
        assert!(first.visible[3] >= first.rect[3] && last.visible[3] >= last.rect[3], "none of it is cut");
    }

    #[test]
    fn layout_scroll_area_wheel_moves_the_content_under_both_themes() {
        for t in both() {
            let mut rt = mount(t, overflowing);
            let r = info(&rt, "area").rect;
            rt.wheel(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, -120.0);
            rt.frame(0.0);
            let moved = info(&rt, "row0");
            assert!(moved.rect[1] < r[1], "the rows moved up under the wheel: {:?}", moved.rect);
        }
    }

    #[test]
    fn layout_scroll_area_with_no_fade_is_a_plain_scroller() {
        fn plain(t: Theme<'static>) -> El {
            ScrollArea::new("area", rows(10)).fade(false, false).bar(Bar::Hidden).build::<Mounted>(t, viewport())
        }
        let rt = mount(both()[1], plain);
        assert_eq!(info(&rt, "area").scroll_axes, [false, true]);
    }
}
