//! TabStrip preset: rune-kit's [`TabStrip`] on the library's tokens, as opencode's pane strip
//! draws it.
//!
//! The kit's strip already is the behaviour (keyed tabs on springs, shrinking then scrolling,
//! reorder by drag, tear-out, middle-click close, status marks, a busy ring) and most of the
//! look (a tab's selected pill, its hover wash, its separators, the close button), so this is
//! thin. [`tab_strip`] returns the kit's builder with what the library sets:
//!
//! - **Tabs** are [`tab_height`] tall (a control's height at the theme's density), [`TAB_GAP`] apart
//!   (the kit's default is 6).
//! - **Overflow**: tabs share the strip from [`TAB_MAX_W`] down to [`TAB_MIN_W`] and then it
//!   scrolls, with [`FADE_W`] fades at the edges and [`PINNED_W`] for a pinned tab (opencode's
//!   pane strip: min 72). The kit sizes them from the width its caller gives it, so pass
//!   `.viewport_width(Some(w))` (`cx.layout_size(key)`'s width, less [`EDGE_INSET`] either side
//!   if the strip is inset).
//! - **Ground**: the colour under the strip is the raised panel's, `bg_base` (the kit's default is
//!   the window's deeper ground), which the selected pill, a dragged tab and the close slot
//!   paint over. Set `.fill(..)` after if the strip sits on something else.
//! - **Name**: the tab list reads "Tabs".
//!
//! The strip draws edge to edge; a pane keeps it [`EDGE_INSET`] in from its sides, which is the
//! pane's padding to add (`row().px(EDGE_INSET).child(strip)`), not the strip's.
//!
//! The caller adds what is its own (`.active(..)`, `.on_select(..)`, `.on_close(..)`,
//! `.drag_state(..)`, `.trailing_action(..)`) and builds with the theme's kit. Give it
//! `.drag_state(..)`: with it a press selects as the button goes down (and dragging reorders);
//! without it, a tab selects on the release, and doesn't drag.
//!
//!
//! ```ignore
//! tab_strip(t, "panes", s.tabs.iter().map(|d| TabItem::new(&d.id, &d.title).status(d.status)))
//!     .active(Some(&s.active))
//!     .viewport_width(Some(width))
//!     .on_select(|s: &mut App, id, _| s.active = id.to_owned())
//!     .build(t.k)
//! ```
//!
//! Each tab is keyed `t-<id>` by the kit and the strip's parts `<key>-list` and `<key>-scroll`.

use rune_kit::shell::{TabItem, TabOrientation, TabOverflow, TabStrip};

use crate::foundations::{SPACE, Theme};

/// A tab's height: a control's, 28.
pub fn tab_height(t: Theme) -> f32 {
    t.metrics().control_h
}
/// Between tabs (opencode's pane strip: 8).
pub const TAB_GAP: f32 = SPACE.sm;
/// The narrowest a tab gets before the strip scrolls.
pub const TAB_MIN_W: f32 = 72.0;
/// The widest a tab grows when the strip has room (the kit's, 224).
pub const TAB_MAX_W: f32 = 224.0;
/// A pinned tab's width: an icon.
pub const PINNED_W: f32 = 36.0;
/// The fade at the edges while tabs scroll past them.
pub const FADE_W: f32 = SPACE.xl;
/// How far in from the pane's edges the strip stands, for the pane to pad it by.
pub const EDGE_INSET: f32 = SPACE.md;

/// The overflow policy the preset sets.
pub const OVERFLOW: TabOverflow =
    TabOverflow::ShrinkThenScroll { min_width: TAB_MIN_W, max_width: TAB_MAX_W, pinned_width: PINNED_W, fade_width: FADE_W };

/// A horizontal strip keyed `key` of `tabs`, on the library's tokens (see the module).
pub fn tab_strip<'a, S: 'static>(t: Theme, key: impl Into<String>, tabs: impl IntoIterator<Item = TabItem<'a, S>>) -> TabStrip<'a, S> {
    TabStrip::new(key, TabOrientation::Horizontal)
        .tabs(tabs)
        .row_height(tab_height(t))
        .gap(TAB_GAP)
        .overflow(OVERFLOW)
        .fill(t.k.c.bg_base)
        .label(sleipnir_i18n::t!("navigation.tabs"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info};
    use crate::foundations::Density;
    use rune::{Cx, El, Env, Runtime, Tx, col};
    use rune_kit::shell::{TabDragState, TabItemStatus};

    /// The room the strip has in the tests.
    const ROOM: f32 = 480.0;

    struct Demo {
        t: Theme<'static>,
        tabs: usize,
        active: String,
        log: Vec<String>,
        drag: TabDragState,
    }

    fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
        let tabs = (0..s.tabs).map(|i| {
            let tab = TabItem::new(format!("tab{i}"), format!("Tab {i}"));
            match i {
                1 => tab.status(Some(TabItemStatus::Unread)),
                2 => tab.status(Some(TabItemStatus::Busy)),
                _ => tab,
            }
        });
        let strip = tab_strip(s.t, "strip", tabs)
            .active(Some(s.active.as_str()))
            .viewport_width(Some(ROOM))
            .drag_state(&s.drag, |s: &mut Demo| &mut s.drag)
            .on_select(|s: &mut Demo, id, _: &mut Tx| {
                s.active = id.to_owned();
                s.log.push(format!("select {id}"));
            })
            .on_close(|s: &mut Demo, id, _: &mut Tx| s.log.push(format!("close {id}")))
            .build(s.t.k);
        col().size(ROOM, 200.0).child(strip)
    }

    fn mounted(t: Theme<'static>, tabs: usize) -> Runtime<Demo> {
        let mut rt = Runtime::new(
            Demo { t, tabs, active: "tab0".into(), log: Vec::new(), drag: TabDragState::default() },
            view,
            (ROOM, 200.0),
            Env::new(t.dark(), 2.0),
        );
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    #[test]
    fn navigation_tab_strip_tabs_are_28_tall_and_8_apart() {
        for t in both() {
            let rt = mounted(t, 3);
            let tabs: Vec<_> = (0..3).map(|i| info(&rt, &format!("t-tab{i}")).rect).collect();
            for r in &tabs {
                assert_eq!(r[3], 28.0, "{r:?}");
                assert_eq!(r[3], tab_height(t));
            }
            for w in tabs.windows(2) {
                assert!((w[1][0] - (w[0][0] + w[0][2]) - TAB_GAP).abs() < 0.05, "{w:?}");
            }
            assert_eq!(TAB_GAP, 8.0);
        }
    }

    #[test]
    fn navigation_tab_strip_tab_height_follows_the_density_of_the_theme() {
        let t = both()[0];
        assert_eq!((tab_height(t), tab_height(t.density(Density::Compact))), (28.0, 28.0));
    }

    #[test]
    fn navigation_tab_strip_tabs_share_the_room_up_to_their_widest() {
        let rt = mounted(both()[0], 2);
        let widths: Vec<f32> = (0..2).map(|i| info(&rt, &format!("t-tab{i}")).rect[2]).collect();
        assert_eq!(widths, [TAB_MAX_W; 2], "plenty of room: each at the widest");
    }

    #[test]
    fn navigation_tab_strip_tabs_stop_shrinking_at_72_and_the_strip_scrolls() {
        let rt = mounted(both()[0], 12);
        let first = info(&rt, "t-tab0").rect;
        assert_eq!(first[2], TAB_MIN_W, "{first:?}");
        let last = info(&rt, "t-tab11").rect;
        assert!(last[0] + last[2] > ROOM, "the last tab is past the strip's end: it scrolls");
        let scroll = info(&rt, "strip-scroll");
        assert!(scroll.scroll_axes[0] && !scroll.scroll_axes[1], "sideways only");
    }

    #[test]
    fn navigation_tab_strip_overflow_is_the_pane_strips() {
        assert_eq!(OVERFLOW, TabOverflow::ShrinkThenScroll { min_width: 72.0, max_width: 224.0, pinned_width: 36.0, fade_width: 24.0 });
        assert_eq!(EDGE_INSET, 12.0);
        // The tab density follows the width the kit gives a tab: full at the widest, less at 72.
        assert_eq!(TabOverflow::density_for(TAB_MAX_W), rune_kit::shell::TabDensity::Full);
        assert_eq!(TabOverflow::density_for(TAB_MIN_W), rune_kit::shell::TabDensity::Full);
    }

    #[test]
    fn navigation_tab_strip_names_its_list_and_its_tabs() {
        let rt = mounted(both()[0], 3);
        let list = info(&rt, "strip-list");
        assert_eq!((list.role, list.label.as_deref()), ("tablist", Some("Tabs")));
        for i in 0..3 {
            let tab = a11y(&rt, &format!("t-tab{i}")).unwrap_or_default();
            assert!(tab.to_string().contains(&format!("Tab {i}")), "{tab}");
        }
    }

    #[test]
    fn navigation_tab_strip_with_its_drag_state_a_press_selects_as_the_button_goes_down() {
        let mut rt = mounted(both()[0], 3);
        let r = info(&rt, "t-tab1").rect;
        rt.pointer_move(r[0] + r[2] / 3.0, r[1] + r[3] / 2.0);
        rt.pointer_down(r[0] + r[2] / 3.0, r[1] + r[3] / 2.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["select tab1"], "selected before the release");
        assert_eq!(rt.state.active, "tab1");
    }

    #[test]
    fn navigation_tab_strip_returns_the_kits_builder_for_the_caller_to_go_on_with() {
        // A caller overrides what the preset set, as it would on the kit's own builder.
        fn overridden(t: &Theme<'static>, _: &mut Cx<Theme<'static>>) -> El {
            let strip: TabStrip<'_, Theme<'static>> = tab_strip(*t, "s", [TabItem::new("a", "A")]);
            col().size(ROOM, 100.0).child(strip.active(Some("a")).row_height(36.0).label("Files").build(t.k))
        }
        let t = both()[1];
        let mut rt = Runtime::new(t, overridden, (ROOM, 100.0), Env::new(true, 2.0));
        rt.frame(0.0);
        assert_eq!(info(&rt, "t-a").rect[3], 36.0);
        assert_eq!(info(&rt, "s-list").label.as_deref(), Some("Files"));
    }
}
