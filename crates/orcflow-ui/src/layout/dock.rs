//! BottomDock: a pane across the bottom of the main panel (opencode's bottom dock: a terminal,
//! a log, a review).
//!
//! A hairline across its top edge and then its content, at the height the app gives it. It
//! grows from, and folds back to, nothing on [`motion::PANEL`] as `open` changes; its content
//! keeps its height while it moves, clipped, so nothing reflows mid-slide. Rune shortens the
//! move under Reduce motion, so it then settles almost at once. While closed it is inert
//! (nothing in it takes focus or a press) and hidden from assistive technology, yet stays
//! mounted, so what is in it (a terminal's screen) is kept.
//!
//! It is stateless: the app keeps whether it is open and how tall. To make it resizable put a
//! row [`ResizeHandle`](super::resize::ResizeHandle) on its top edge:
//! `ResizeHandle::new("dock-resize", y).axis(HandleAxis::Row).side(Side::Leading)`.
//!
//! ```ignore
//! BottomDock::new("terminal", terminal).height(s.dock_h).open(s.dock_open).label("Terminal").build(t)
//! ```
//!
//! Parts are keyed `{key}` (the clipping frame), `{key}-rule` and `{key}-content`.

use rune::{El, col, el};

use crate::foundations::{SPACE, Theme, motion};

/// The height of a dock when none is given.
pub const DEFAULT_HEIGHT: f32 = SPACE.xxxl * 5.0;

/// `BottomDock::new("terminal", content).height(240.0).open(true).build(t)`.
pub struct BottomDock {
    key: String,
    content: El,
    height: f32,
    open: bool,
    label: Option<String>,
}

impl BottomDock {
    /// A dock keyed `key` (its parts are keyed from it) holding `content`, open.
    pub fn new(key: impl Into<String>, content: El) -> Self {
        Self { key: key.into(), content, height: DEFAULT_HEIGHT, open: true, label: None }
    }

    /// How tall it stands when open, under its hairline; [`DEFAULT_HEIGHT`] by default.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(0.0);
        self
    }

    /// Whether it is open; open by default.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Names the dock as a region for assistive technology. Without it the dock is just a
    /// container, and its content speaks for itself.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.label = (!label.trim().is_empty()).then_some(label);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let part = |name: &str| format!("{}-{name}", self.key);
        let rule = el().key(part("rule")).w_full().h(t.hair).fill(t.p.border_muted).a11y_hidden();
        let content = col().key(part("content")).w_full().h(self.height).clip_soft(0.0).child(self.content.w_full().grow(1.0).min_h(0.0));
        let frame = col()
            .key(self.key.clone())
            .w_full()
            .h(if self.open { self.height + t.hair } else { 0.0 })
            .clip_soft(0.0)
            .motion(motion::PANEL)
            .child(rule)
            .child(content);
        let frame = match self.label {
            Some(label) => frame.role("region").label(label),
            None => frame.role("none"),
        };
        if self.open { frame } else { frame.inert().a11y_hidden() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Layered, a11y, both, click, info, mount_layered};
    use crate::foundations::TextRole;

    const H: f32 = 120.0;

    fn dock(s: &Layered) -> El {
        let body = el().key("body").focusable(true).label("Output").size(40.0, 20.0);
        BottomDock::new("dock", body).height(H).open(s.open).label("Terminal").build(s.t)
    }

    /// A page with a pane above and the dock below it, filling the window's height.
    fn view(s: &Layered, _: &mut Vec<El>) -> El {
        let above = el().key("above").w_full().grow(1.0).min_h(0.0);
        col().key("pane").w(480.0).h(360.0).child(above).child(dock(s))
    }

    #[test]
    fn layout_dock_open_stands_under_a_hairline_at_the_foot_of_its_parent() {
        for t in both() {
            let rt = mount_layered(t, view);
            let (frame, rule, content) = (info(&rt, "dock"), info(&rt, "dock-rule"), info(&rt, "dock-content"));
            assert_eq!(frame.rect, [0.0, 360.0 - H - t.hair, 480.0, H + t.hair], "{}", t.dark());
            assert_eq!(rule.rect, [0.0, frame.rect[1], 480.0, t.hair], "the hairline is its top edge");
            assert_eq!(rule.fill, t.p.border_muted);
            assert_eq!(content.rect, [0.0, frame.rect[1] + t.hair, 480.0, H]);
            assert_eq!(info(&rt, "above").rect[3], 360.0 - H - t.hair, "the pane above gives it room");
        }
    }

    #[test]
    fn layout_dock_open_is_a_named_region_its_content_reachable() {
        let rt = mount_layered(both()[0], view);
        assert_eq!((info(&rt, "dock").role, info(&rt, "dock").label.as_deref()), ("region", Some("Terminal")));
        assert!(a11y(&rt, "dock").is_some_and(|n| n["name"] == "Terminal"));
        assert!(!info(&rt, "dock").inert && info(&rt, "body").focusable);
        assert!(a11y(&rt, "dock-rule").is_none(), "the hairline is no one's to read");
    }

    #[test]
    fn layout_dock_closed_is_flat_inert_and_hidden_from_assistive_technology() {
        let mut rt = mount_layered(both()[1], view);
        rt.update(|s, _| s.open = false);
        rt.frame(0.0);
        for _ in 0..120 {
            rt.frame(1.0 / 60.0);
        }
        let frame = info(&rt, "dock");
        assert_eq!(frame.rect[3], 0.0, "no room at rest");
        assert!(frame.inert, "nothing in it takes focus or a press");
        assert!(a11y(&rt, "dock").is_none() && a11y(&rt, "body").is_none(), "hidden from assistive technology");
        assert_eq!(info(&rt, "above").rect[3], 360.0, "the pane above has the whole height");
        // Still mounted, so what it holds is kept.
        assert_eq!(info(&rt, "dock-content").rect[3], H);
    }

    #[test]
    fn layout_dock_without_a_label_is_a_plain_container() {
        fn bare(s: &Layered, _: &mut Vec<El>) -> El {
            BottomDock::new("bare", s.t.typeset(TextRole::Row, "Log")).build(s.t)
        }
        let rt = mount_layered(both()[0], bare);
        assert_eq!(info(&rt, "bare").role, "none");
        assert_eq!(info(&rt, "bare-content").rect[3], DEFAULT_HEIGHT, "the default height");
        // A blank label is none.
        let dock = BottomDock::new("blank", el()).label("  ");
        assert!(dock.label.is_none());
    }

    /// Opened and closed by a press, so the move plays (a commit nothing asked for lands at once).
    fn toggled(s: &Layered, layer: &mut Vec<El>) -> El {
        let opener = el().key("toggle").size(60.0, 28.0).focusable(true).label("Toggle").on_press(|s: &mut Layered| s.open = !s.open);
        col().w(480.0).h(360.0).child(opener).child(view(s, layer))
    }

    fn frames_to_rest(reduced: bool) -> usize {
        let mut rt = mount_layered(both()[0], toggled);
        rt.update(|s, _| s.open = false);
        for _ in 0..120 {
            rt.frame(1.0 / 60.0);
        }
        rt.set_system_reduced_motion(reduced);
        click(&mut rt, "toggle");
        let n = (0..120).position(|_| !rt.frame(1.0 / 60.0)).expect("it comes to rest");
        assert_eq!(info(&rt, "dock").rect[3], H + rt.state.t.hair, "open at rest");
        n
    }

    #[test]
    fn layout_dock_slides_on_panel_and_rests_quickly_under_reduce_motion() {
        let (moving, reduced) = (frames_to_rest(false), frames_to_rest(true));
        assert!(moving >= 3, "it slides: {moving} frames");
        assert!(reduced < moving, "and under Reduce motion it settles sooner: {reduced} against {moving}");
    }

    #[test]
    fn layout_dock_keeps_its_content_height_while_it_moves() {
        let mut rt = mount_layered(both()[0], toggled);
        rt.update(|s, _| s.open = false);
        for _ in 0..120 {
            rt.frame(1.0 / 60.0);
        }
        click(&mut rt, "toggle");
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let mid = info(&rt, "dock").rect[3];
        assert!(mid > 0.0 && mid < H, "part way: {mid}");
        assert_eq!(info(&rt, "dock-content").rect[3], H, "nothing reflows mid-slide");
    }
}
