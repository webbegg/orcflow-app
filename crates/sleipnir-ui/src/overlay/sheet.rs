//! Sheet: a panel that slides in from an edge of the window over a scrim (opencode's drawer).
//!
//! A title row with a close cross, a scrolling body and an optional footer under a hairline, on
//! `layer1` at the overlay elevation, its inner corners rounded by [`RADIUS.xl`](RADIUS). It is
//! a `dialog` named by its title, and Rune's modal: focus is trapped inside, Escape and a press
//! on the scrim call `on_close`, and focus returns to what opened it. The close cross is a
//! button named "Close".
//!
//! It slides in from its edge over [`SLIDE_IN`] and back out over [`SLIDE_OUT`] on opencode's
//! curve, while the scrim fades on [`SCRIM_IN`] and [`SCRIM_OUT`]. Rune shortens every curve
//! under Reduce motion, so the sheet then simply appears.
//!
//! ```ignore
//! Sheet::new("inspector", "Inspector")
//!     .edge(SheetEdge::Trailing)
//!     .size(SheetSize::Medium)
//!     .child(body)
//!     .footer(buttons)
//!     .on_close(|s: &mut App, _| s.inspector = false)
//!     .build(t, layer)
//! ```
//!
//! Parts are keyed `{key}` (the panel), `{key}-scrim`, `{key}-header`, `{key}-title`,
//! `{key}-close`, `{key}-body`, `{key}-footer` and `{key}-footer-rule`. The app keeps whether it
//! is open: build it only while it is.

use rune::{Curve, Edge, El, Transition, Tx, col, el, row};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, popover::fit_scroll};

use super::modal::DEFAULT_WINDOW;
use super::popover::Dismiss;
use crate::focus::FocusExt;
use crate::foundations::{Elevation, METRICS, RADIUS, SPACE, TextRole, Theme, motion};
use crate::widgets::DIALOG_CLOSE;

/// The panel sliding in from its edge and out again, and the scrim fading: the motion tokens.
pub const SLIDE_IN: Curve = motion::SHEET_IN;
pub const SLIDE_OUT: Curve = motion::SHEET_OUT;
pub const SCRIM_IN: Curve = motion::SCRIM_IN;
pub const SCRIM_OUT: Curve = motion::SCRIM_OUT;

/// A side sheet's widths: a list column's, then wider ones for forms and detail.
pub const WIDTH_SMALL: f32 = METRICS.list_w;
pub const WIDTH_MEDIUM: f32 = 420.0;
pub const WIDTH_LARGE: f32 = 560.0;
/// A bottom sheet's heights.
pub const HEIGHT_SMALL: f32 = 240.0;
pub const HEIGHT_MEDIUM: f32 = 320.0;
pub const HEIGHT_LARGE: f32 = 480.0;

/// The room at the panel's sides (a detail card's padding), and the footer's above and below.
const PAD: f32 = METRICS.detail_pad;
const FOOTER_PY: f32 = SPACE.md;
/// Between the footer's controls.
const FOOTER_GAP: f32 = SPACE.sm;
/// The body's room under its last line.
const BODY_PB: f32 = SPACE.lg;

/// Where a sheet comes from. Trailing and Leading follow the reading direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SheetEdge {
    #[default]
    Trailing,
    Leading,
    Bottom,
}

impl SheetEdge {
    pub const ALL: [SheetEdge; 3] = [SheetEdge::Trailing, SheetEdge::Leading, SheetEdge::Bottom];

    pub const fn name(self) -> &'static str {
        match self {
            SheetEdge::Trailing => "Trailing",
            SheetEdge::Leading => "Leading",
            SheetEdge::Bottom => "Bottom",
        }
    }

    const fn motion_edge(self) -> Edge {
        match self {
            SheetEdge::Trailing => Edge::Trailing,
            SheetEdge::Leading => Edge::Leading,
            SheetEdge::Bottom => Edge::Bottom,
        }
    }

    /// The edges to pin to: `(left, top, right, bottom)`, where left is the start side.
    const fn pin(self) -> [Option<f32>; 4] {
        match self {
            SheetEdge::Trailing => [None, Some(0.0), Some(0.0), Some(0.0)],
            SheetEdge::Leading => [Some(0.0), Some(0.0), None, Some(0.0)],
            SheetEdge::Bottom => [Some(0.0), None, Some(0.0), Some(0.0)],
        }
    }

    /// Rounded on the sides that face into the window: top-left, top-right, bottom-right, bottom-left.
    const fn corners(self, r: f32) -> [f32; 4] {
        match self {
            SheetEdge::Trailing => [r, 0.0, 0.0, r],
            SheetEdge::Leading => [0.0, r, r, 0.0],
            SheetEdge::Bottom => [r, r, 0.0, 0.0],
        }
    }
}

/// How far a sheet reaches into the window: its width from a side, its height from the bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SheetSize {
    Small,
    #[default]
    Medium,
    Large,
    /// Its own extent in points, for a sheet that fits a smaller window or a preview.
    Custom(f32),
}

impl SheetSize {
    pub const ALL: [SheetSize; 3] = [SheetSize::Small, SheetSize::Medium, SheetSize::Large];

    /// The extent in points on the axis `edge` slides along.
    pub const fn extent(self, edge: SheetEdge) -> f32 {
        match (edge, self) {
            (SheetEdge::Bottom, SheetSize::Small) => HEIGHT_SMALL,
            (SheetEdge::Bottom, SheetSize::Medium) => HEIGHT_MEDIUM,
            (SheetEdge::Bottom, SheetSize::Large) => HEIGHT_LARGE,
            (_, SheetSize::Custom(extent)) => extent,
            (_, SheetSize::Small) => WIDTH_SMALL,
            (_, SheetSize::Medium) => WIDTH_MEDIUM,
            (_, SheetSize::Large) => WIDTH_LARGE,
        }
    }
}

/// `Sheet::new("inspector", "Inspector").edge(SheetEdge::Trailing).child(body).on_close(close).build(t, layer)`.
pub struct Sheet {
    key: String,
    title: String,
    edge: SheetEdge,
    size: SheetSize,
    body: Vec<El>,
    footer: Vec<El>,
    dismiss: Option<Dismiss>,
    window: [f32; 2],
}

impl Sheet {
    /// A sheet keyed `key` (its parts are keyed from it), named by `title`.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            edge: SheetEdge::Trailing,
            size: SheetSize::Medium,
            body: Vec::new(),
            footer: Vec::new(),
            dismiss: None,
            window: DEFAULT_WINDOW,
        }
    }

    /// The window it opens in (`widgets::dialog_window`): it never reaches further than the
    /// window does. A large window by default.
    pub fn window(mut self, window: [f32; 2]) -> Self {
        self.window = window;
        self
    }

    /// The edge it slides in from; the trailing one by default.
    pub fn edge(mut self, edge: SheetEdge) -> Self {
        self.edge = edge;
        self
    }

    /// How far it reaches in; medium by default.
    pub fn size(mut self, size: SheetSize) -> Self {
        self.size = size;
        self
    }

    /// Something in the scrolling body.
    pub fn child(mut self, c: El) -> Self {
        self.body.push(c);
        self
    }

    /// Something in the footer, which lines up at the end under a hairline: buttons, mostly.
    pub fn footer(mut self, c: El) -> Self {
        self.footer.push(c);
        self
    }

    /// Closing it: the cross, Escape, a press on the scrim. Without it the sheet has no cross
    /// and traps focus, and only the app can close it.
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.dismiss = Some(Dismiss::new(f));
        self
    }

    /// The panel, and the dismissal it was built with.
    fn panel(self, t: Theme) -> (El, Option<Dismiss>) {
        let c = &t.k.c;
        let dismiss = self.dismiss;
        let key = self.key;
        let part = |name: &str| format!("{key}-{name}");
        // A cross only where it closes something: without on_close only the app closes it.
        let close = dismiss.as_ref().map(|d| {
            let cross = IconButton::new(&DIALOG_CLOSE)
                .variant(IconButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .label(sleipnir_i18n::t!("overlay.close"))
                .build(t.k)
                .key(part("close"))
                .focus_default(t.p);
            d.press(cross)
        });
        let header = row()
            .key(part("header"))
            .w_full()
            .h(t.metrics().header_h)
            .px(PAD)
            .gap(SPACE.sm)
            .center_y()
            .child(t.typeset(TextRole::Title, self.title.clone()).key(part("title")).truncate().grow(1.0).shrink().a11y_hidden())
            .children(close);
        let body =
            col().key(part("body")).w_full().grow(1.0).shrink().min_h(0.0).child(fit_scroll(col().w_full().px(PAD).pb(BODY_PB).children(self.body)));
        let mut panel = col()
            .key(key.clone())
            .role("dialog")
            .label(self.title)
            .fill(c.layer_01)
            .corners(self.edge.corners(RADIUS.xl))
            .no_window_drag()
            .child(header)
            .child(body);
        if !self.footer.is_empty() {
            let rule = el().key(part("footer-rule")).w_full().h(t.hair).fill(t.border_muted()).a11y_hidden();
            let footer = row().key(part("footer")).w_full().px(PAD).py(FOOTER_PY).gap(FOOTER_GAP).center_y().justify_end().children(self.footer);
            panel = panel.child(rule).child(footer);
        }
        (t.elevate(panel, Elevation::Overlay), dismiss)
    }

    /// The scrim and the panel as they sit in a window (or in a framed preview of one): the
    /// scrim fills its parent, the panel is pinned to its edge at its size. Not modal. `build`
    /// is this, mounted onto the layer and made modal.
    pub fn draw(self, t: Theme) -> Vec<El> {
        let (scrim, panel, _) = self.parts(t);
        vec![scrim, panel]
    }

    fn parts(self, t: Theme) -> (El, El, Option<Dismiss>) {
        let scrim_key = format!("{}-scrim", self.key);
        let scrim = match &self.dismiss {
            Some(d) => d.scrim(scrim_key),
            None => el().key(scrim_key).role("none").absolute(0.0, 0.0).w_full().h_full(),
        };
        let scrim = scrim.fill(t.k.c.scrim).transition(Transition::opacity()).transition_motion(SCRIM_IN, SCRIM_OUT);
        let [win_w, win_h] = self.window;
        let room = if self.edge == SheetEdge::Bottom { win_h } else { win_w };
        let (edge, extent) = (self.edge, self.size.extent(self.edge).min(room.max(0.0)));
        let [left, top, right, bottom] = edge.pin();
        let (panel, dismiss) = self.panel(t);
        let panel = panel.pin(left, top, right, bottom);
        let panel = match edge {
            SheetEdge::Bottom => panel.h(extent),
            _ => panel.w(extent),
        };
        let panel = panel.transition(Transition::move_edge(edge.motion_edge())).transition_motion(SLIDE_IN, SLIDE_OUT);
        (scrim, panel, dismiss)
    }

    /// Mounts the scrim and the modal panel onto the view's overlay `layer`.
    pub fn build(self, t: Theme, layer: &mut Vec<El>) {
        let (scrim, panel, dismiss) = self.parts(t);
        let panel = match dismiss {
            Some(d) => d.modal(panel),
            None => panel.modal_trap(),
        };
        layer.push(scrim);
        layer.push(panel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Layered, a11y, both, info, mount_layered};
    use rune::{Key, KeyEvent, Mods, Runtime};

    fn sheet(s: &Layered, edge: SheetEdge) -> Sheet {
        Sheet::new("sheet", "Inspector")
            .edge(edge)
            .size(SheetSize::Small)
            .child(s.t.typeset(TextRole::Row, "Body").key("sheet-text"))
            .footer(el().key("save").size(60.0, 28.0).focusable(true).label("Save"))
            .on_close(|s: &mut Layered, _: &mut Tx| s.log.push("close"))
    }

    fn trailing(s: &Layered, layer: &mut Vec<El>) -> El {
        if s.open {
            sheet(s, SheetEdge::Trailing).build(s.t, layer);
        }
        el().key("opener").size(60.0, 28.0).focusable(true).label("Open")
    }

    fn leading(s: &Layered, layer: &mut Vec<El>) -> El {
        sheet(s, SheetEdge::Leading).build(s.t, layer);
        el().key("opener").size(10.0, 10.0)
    }

    fn bottom(s: &Layered, layer: &mut Vec<El>) -> El {
        sheet(s, SheetEdge::Bottom).build(s.t, layer);
        el().key("opener").size(10.0, 10.0)
    }

    fn escape(rt: &mut Runtime<Layered>) {
        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
        rt.frame(0.0);
    }

    #[test]
    fn overlay_sheet_is_a_dialog_named_by_its_title_with_a_named_close_cross() {
        for t in both() {
            let rt = mount_layered(t, trailing);
            let panel = info(&rt, "sheet");
            assert_eq!((panel.role, panel.label.as_deref()), ("dialog", Some("Inspector")));
            let close = info(&rt, "sheet-close");
            assert_eq!((close.role, close.label.as_deref(), close.focusable), ("button", Some("Close"), true));
            assert!(a11y(&rt, "sheet").is_some_and(|n| n["name"] == "Inspector"));
            assert!(a11y(&rt, "sheet-title").is_none(), "the title is the panel's name, said once");
            assert_eq!(info(&rt, "sheet-title").text.as_deref(), Some("Inspector"));
        }
    }

    #[test]
    fn overlay_sheet_sits_on_its_edge_at_its_size() {
        for t in both() {
            let rt = mount_layered(t, trailing);
            assert_eq!(info(&rt, "sheet").rect, [480.0 - WIDTH_SMALL, 0.0, WIDTH_SMALL, 360.0], "trailing: the window's right edge, its full height");
            assert_eq!(info(&rt, "sheet").fill, t.k.c.layer_01);
            let rt = mount_layered(t, leading);
            assert_eq!(info(&rt, "sheet").rect, [0.0, 0.0, WIDTH_SMALL, 360.0], "leading");
            let rt = mount_layered(t, bottom);
            assert_eq!(info(&rt, "sheet").rect, [0.0, 360.0 - HEIGHT_SMALL, 480.0, HEIGHT_SMALL], "bottom: the full width");
            assert_eq!(info(&rt, "sheet-scrim").rect, [0.0, 0.0, 480.0, 360.0], "the scrim covers the window");
            assert_eq!(info(&rt, "sheet-scrim").fill, t.k.c.scrim);
        }
    }

    #[test]
    fn overlay_sheet_sizes_are_wider_or_taller_in_steps() {
        for edge in SheetEdge::ALL {
            let [s, m, l] = SheetSize::ALL.map(|z| z.extent(edge));
            assert!(s < m && m < l, "{edge:?}");
        }
        assert_eq!(SheetSize::default().extent(SheetEdge::default()), WIDTH_MEDIUM);
        assert_eq!(SheetSize::Custom(180.0).extent(SheetEdge::Bottom), 180.0);
    }

    #[test]
    fn overlay_sheet_header_body_and_footer_stack_in_order() {
        let rt = mount_layered(both()[0], trailing);
        let rect = |k: &str| info(&rt, k).rect;
        let (panel, header, body, rule, footer) =
            (rect("sheet"), rect("sheet-header"), rect("sheet-body"), rect("sheet-footer-rule"), rect("sheet-footer"));
        assert_eq!(header[1], panel[1]);
        assert!(body[1] >= header[1] + header[3] && rule[1] >= body[1] + body[3] - 0.5 && footer[1] >= rule[1]);
        assert!((footer[1] + footer[3] - (panel[1] + panel[3])).abs() < 0.5, "the footer ends the panel");
        assert_eq!(header[2], WIDTH_SMALL);
        let (title, close, save) = (rect("sheet-title"), rect("sheet-close"), rect("save"));
        assert_eq!(title[0], panel[0] + PAD, "the title starts {PAD} in");
        assert!((close[0] + close[2] - (panel[0] + panel[2] - PAD)).abs() < 0.5, "the cross ends {PAD} in");
        assert!((save[0] + save[2] - (panel[0] + panel[2] - PAD)).abs() < 0.5, "the footer lines up at the end");
    }

    #[test]
    fn overlay_sheet_without_a_footer_has_neither_it_nor_its_rule() {
        fn view(s: &Layered, layer: &mut Vec<El>) -> El {
            Sheet::new("bare", "Bare").child(s.t.typeset(TextRole::Row, "Body")).build(s.t, layer);
            el().key("opener").size(10.0, 10.0)
        }
        let rt = mount_layered(both()[0], view);
        let keys: Vec<_> = rt.elements().into_iter().filter_map(|e| e.key).collect();
        assert!(keys.iter().all(|k| k != "bare-footer" && k != "bare-footer-rule"), "{keys:?}");
        assert!(keys.iter().all(|k| k != "bare-close"), "without on_close there is no cross that does nothing");
    }

    #[test]
    fn overlay_sheet_never_reaches_past_its_window() {
        fn wide(s: &Layered, layer: &mut Vec<El>) -> El {
            Sheet::new("wide", "Wide").size(SheetSize::Large).window([480.0, 360.0]).build(s.t, layer);
            el().key("opener").size(10.0, 10.0)
        }
        fn tall(s: &Layered, layer: &mut Vec<El>) -> El {
            Sheet::new("tall", "Tall").edge(SheetEdge::Bottom).size(SheetSize::Large).window([480.0, 360.0]).build(s.t, layer);
            el().key("opener").size(10.0, 10.0)
        }
        const { assert!(WIDTH_LARGE > 480.0 && HEIGHT_LARGE > 360.0, "both reach past this window") };
        assert_eq!(info(&mount_layered(both()[0], wide), "wide").rect[2], 480.0);
        assert_eq!(info(&mount_layered(both()[0], tall), "tall").rect[3], 360.0);
    }

    #[test]
    fn overlay_sheet_escape_calls_on_close() {
        let mut rt = mount_layered(both()[1], trailing);
        escape(&mut rt);
        assert_eq!(rt.state.log, ["close"]);
    }

    #[test]
    fn overlay_sheet_a_press_on_the_scrim_calls_on_close_once() {
        let mut rt = mount_layered(both()[0], trailing);
        // Left of the panel: the scrim is all there is.
        rt.pointer_down(20.0, 180.0);
        rt.pointer_up(20.0, 180.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["close"]);
        // A press inside the panel is not a press outside it.
        rt.pointer_down(400.0, 200.0);
        rt.pointer_up(400.0, 200.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["close"]);
    }

    #[test]
    fn overlay_sheet_the_close_cross_calls_on_close() {
        let mut rt = mount_layered(both()[0], trailing);
        crate::elements::testing::click(&mut rt, "sheet-close");
        assert_eq!(rt.state.log, ["close"]);
    }

    #[test]
    fn overlay_sheet_traps_focus_and_returns_it_to_the_opener() {
        fn view(s: &Layered, layer: &mut Vec<El>) -> El {
            if s.open {
                sheet(s, SheetEdge::Trailing).on_close(|s: &mut Layered, _: &mut Tx| s.open = false).build(s.t, layer);
            }
            el().key("opener").size(60.0, 28.0).focusable(true).label("Open")
        }
        let mut rt = mount_layered(both()[0], view);
        rt.update(|s, _| s.open = false);
        rt.frame(0.0);
        rt.update(|_, tx| tx.focus("opener", true));
        rt.frame(0.0);
        assert!(info(&rt, "opener").focused);
        rt.update(|s, _| s.open = true);
        rt.frame(0.0);
        rt.frame(0.0);
        let inside = ["sheet", "sheet-close", "save", "sheet-header", "sheet-body"];
        assert!(!info(&rt, "opener").focused && inside.iter().any(|k| info(&rt, k).focused), "focus moved into the sheet");
        escape(&mut rt);
        assert!(info(&rt, "opener").focused, "focus returned to the opener");
    }

    #[test]
    fn overlay_sheet_appears_at_once_under_reduce_motion() {
        fn view(s: &Layered, layer: &mut Vec<El>) -> El {
            if s.open {
                sheet(s, SheetEdge::Trailing).build(s.t, layer);
            }
            el().key("opener").size(60.0, 28.0).focusable(true).label("Open").on_press(|s: &mut Layered| s.open = true)
        }
        // Opened by a press, so the entrance plays (a commit nothing asked for lands at once).
        let frames_to_rest = |reduced: bool| {
            let mut rt = mount_layered(both()[0], view);
            rt.update(|s, _| s.open = false);
            rt.frame(0.0);
            rt.set_system_reduced_motion(reduced);
            crate::elements::testing::click(&mut rt, "opener");
            let n = (0..120).position(|_| !rt.frame(1.0 / 60.0)).expect("it comes to rest");
            assert_eq!(info(&rt, "sheet").rect[0], 480.0 - WIDTH_SMALL);
            n
        };
        let (moving, reduced) = (frames_to_rest(false), frames_to_rest(true));
        assert!(moving >= 3, "it slides: {moving} frames");
        assert!(reduced < moving, "and under Reduce motion it is quicker: {reduced} against {moving}");
    }

    #[test]
    fn overlay_sheet_slides_on_opencodes_curve() {
        assert_eq!((SLIDE_IN, SLIDE_OUT, SCRIM_IN, SCRIM_OUT), (motion::SHEET_IN, motion::SHEET_OUT, motion::SCRIM_IN, motion::SCRIM_OUT));
        assert!(SLIDE_OUT.logical_duration() < SLIDE_IN.logical_duration(), "out is quicker than in");
        assert_eq!(SCRIM_IN.logical_duration(), SLIDE_IN.logical_duration(), "the scrim keeps pace with the panel");
    }
}
