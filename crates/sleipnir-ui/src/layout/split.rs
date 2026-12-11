//! SplitPane in the library's style: the kit's two panes and their draggable divider (its
//! behaviour untouched: ratio, minimum sizes, keyboard, shielding), with a hairline divider,
//! an 8 pt grab strip and minimum pane sizes from the tokens.
//!
//! [`split_pane`] returns the kit's [`SplitPane`] so the caller finishes it as it would any:
//! key it (give every split its own key; nested ones too), say what a change does, and build
//! it with the theme's kit:
//!
//! ```ignore
//! split_pane(t, SplitAxis::Horizontal, s.ratio, list, detail)
//!     .key("library-split")
//!     .on_change(|s: &mut App, r| s.ratio = r)
//!     .on_double_press(|s: &mut App| s.ratio = 0.5)
//!     .build(t.k)
//! ```
//!
//! The panes take the parent's full size. The divider is `t.hair` thick in the theme's muted
//! border colour and, while dragged, in the focus colour; the strip the pointer grabs is
//! [`HANDLE_SIZE`] across, centred on it. The handle is named "Resize" (override it with
//! `.label(..)` where several splits share a window), and is not a tab stop unless the caller
//! says `.tab_stop(true)`.
//!
//! The kit's parts keep its keys: `{key}`, `{key}-handle`, `split-first`, `split-second` and
//! `split-divider` inside it.

use rune::El;
use rune_kit::shell::{SplitAxis, SplitPane};

use crate::focus;
use crate::foundations::{SPACE, Theme};

/// The strip the pointer grabs the divider by, centred on its hairline.
pub const HANDLE_SIZE: f32 = SPACE.sm;
/// The least either pane keeps when the divider is dragged: two rows of a comfortable list.
pub const MIN_PANE: f32 = SPACE.xxxl * 2.0;

/// The kit's [`SplitPane`] along `axis` with `first` taking `ratio` (`0.0..=1.0`) and `second`
/// the rest, in the library's style. Key it and build it with `t.k`.
pub fn split_pane(t: Theme, axis: SplitAxis, ratio: f32, first: El, second: El) -> SplitPane {
    SplitPane::new(axis, ratio, first, second)
        .divider_width(t.hair)
        .divider_color(t.p.border_muted)
        .active_color(focus::color(t.p))
        .handle_size(HANDLE_SIZE)
        .min_sizes(MIN_PANE, MIN_PANE)
        .label(sleipnir_i18n::t!("layout.resize"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, info, inside, mount};
    use rune::{Cursor, Cx, Env, Runtime, el};

    const W: f32 = 480.0;
    const H: f32 = 360.0;

    fn pane(key: &'static str) -> El {
        el().key(key)
    }

    fn horizontal(t: Theme<'static>) -> El {
        // With a change handler, as the pointer needs one to grab the divider.
        let split = split_pane(t, SplitAxis::Horizontal, 0.5, pane("a"), pane("b")).key("split").on_change(|_: &mut Mounted, _| {});
        el().w(W).h(H).child(split.build(t.k))
    }

    fn vertical(t: Theme<'static>) -> El {
        el().w(W).h(H).child(split_pane(t, SplitAxis::Vertical, 0.4, pane("a"), pane("b")).key("split").build(t.k))
    }

    #[test]
    fn layout_split_pane_divider_is_a_hairline_in_the_muted_border_in_both_themes() {
        for t in both() {
            let rt = mount(t, horizontal);
            let divider = inside(&rt, "split", "split-divider");
            assert_eq!(divider.fill, t.p.border_muted, "dark: {}", t.dark());
            assert_eq!(divider.rect[2], t.hair, "one device pixel wide");
            assert_eq!(divider.rect[3], H, "the full height");
            let rt = mount(t, vertical);
            let divider = inside(&rt, "split", "split-divider");
            assert_eq!((divider.rect[2], divider.rect[3]), (W, t.hair), "a vertical split's divider runs across");
        }
        assert_ne!(both()[0].p.border_muted, both()[1].p.border_muted, "the theme's colour, not one of ours");
    }

    #[test]
    fn layout_split_pane_panes_split_by_ratio_either_side_of_the_divider() {
        let rt = mount(both()[0], horizontal);
        let (a, b) = (inside(&rt, "split", "a").rect, inside(&rt, "split", "b").rect);
        assert!((a[2] - (W - 0.5) / 2.0).abs() < 1.0 && (b[0] - a[2]).abs() < 1.5, "{a:?} {b:?}");
        let rt = mount(both()[0], vertical);
        let (a, b) = (inside(&rt, "split", "a").rect, inside(&rt, "split", "b").rect);
        assert!((a[3] - (H - 0.5) * 0.4).abs() < 1.0 && b[1] > a[1] + a[3] - 1.5, "{a:?} {b:?}");
    }

    #[test]
    fn layout_split_pane_handle_is_an_8_pt_named_separator_with_the_axis_cursor() {
        let mut rt = mount(both()[1], horizontal);
        let handle = info(&rt, "split-handle");
        assert_eq!(handle.rect[2], HANDLE_SIZE, "8 pt across, centred on the hairline");
        assert_eq!(handle.rect[3], H);
        assert_eq!((handle.role, handle.label.as_deref(), handle.focusable), ("separator", Some("Resize"), false));
        assert!(a11y(&rt, "split-handle").is_some_and(|n| n["name"] == "Resize"));
        let x = handle.rect[0] + handle.rect[2] / 2.0;
        rt.pointer_move(x, H / 2.0);
        rt.frame(0.0);
        assert_eq!(rt.cursor(), Cursor::ResizeEw);
        let rt = mount(both()[1], vertical);
        let handle = info(&rt, "split-handle");
        assert_eq!((handle.rect[2], handle.rect[3]), (W, HANDLE_SIZE));
    }

    #[test]
    fn layout_split_pane_keeps_each_pane_its_minimum_when_dragged_to_an_end() {
        struct Demo {
            t: Theme<'static>,
            ratio: f32,
        }
        fn root(s: &Demo, _: &mut Cx<Demo>) -> El {
            let split = split_pane(s.t, SplitAxis::Horizontal, s.ratio, pane("a"), pane("b")).key("split").on_change(|s: &mut Demo, r| s.ratio = r);
            el().key("frame").w(W).h(H).child(split.build(s.t.k))
        }
        let t = both()[0];
        let mut rt = Runtime::new(Demo { t, ratio: 0.5 }, root, (W, H), Env::new(false, 2.0));
        rt.frame(0.0);
        rt.frame(0.0);
        let x = info(&rt, "split-handle").rect[0] + HANDLE_SIZE / 2.0;
        rt.pointer_down(x, H / 2.0);
        rt.pointer_move(0.0, H / 2.0);
        rt.frame(0.0);
        rt.pointer_up(0.0, H / 2.0);
        rt.frame(0.0);
        let floor = MIN_PANE / (W - t.hair);
        assert!((rt.state.ratio - floor).abs() < 0.01, "ratio {} against its floor {floor}", rt.state.ratio);
        assert!(inside(&rt, "split", "a").rect[2] >= MIN_PANE - 0.5);
    }
}
