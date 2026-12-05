//! ResizeHandle: the invisible edge a pane is dragged wider or narrower by, and [`Resize`], the
//! gesture's pure machine.
//!
//! The handle is a strip [`HANDLE`] (8 pt) thick, centred on the edge it sits on and drawn
//! with nothing: the cursor turns to a resize cursor over it and that is all the hint there is
//! (put a hairline under it, as the panel's edge is, to show where it is). A press, a drag and
//! a release move the pane's width; Escape (or anything that takes the pointer away) puts the
//! width back; a double-click resets it to the default width, when one is given.
//!
//! The pieces follow the library's rule of state beside the component: the gesture is
//! [`Resize`] (`Idle`, `Pressed`, `Dragging`) stepped by [`ResizeEvent`]s, and the app keeps
//! both it and the width. [`ResizeHandle::state`] takes one function that finds the two in the
//! app's state, which is the whole wiring:
//!
//! ```ignore
//! // The shell's sidebar edge: `sidebar_drag: Resize`, `sidebar_w: Tracked<f32>`.
//! ResizeHandle::new("sidebar-resize", w)
//!     .range(SIDEBAR_MIN, SIDEBAR_MAX)
//!     .default_width(SIDEBAR_W)
//!     .state(|s: &mut App| (&mut s.sidebar_drag, &mut *s.sidebar_w))
//!     .build(t)
//! ```
//!
//! [`Resize::step`] is also usable on its own, from any event source. A drag on the handle
//! sends `Press(width)` as it starts, `Move(dx)` as the pointer travels (`dx` is how far the
//! pane grows: mirrored under RTL, and for a pane on the far side of its edge, see [`Side`]),
//! then `Release`, or `Cancel` when the gesture was taken away.
//!
//! The handle is not a tab stop unless asked ([`ResizeHandle::tab_stop`]), as the kit's
//! dividers are not. As one it is a `separator` that the arrow keys along its axis move
//! [`KEY_STEP`] points (Shift: [`KEY_STEP_COARSE`]), toward where they point, mirrored under
//! RTL; Up and Down, as a slider's, make the pane larger and smaller; Home and End take it to
//! the ends of the range; and assistive technology can adjust.
//!
//! Parts: the handle is keyed `{key}`.

use std::ops::RangeInclusive;
use std::rc::Rc;

use rune::{Cursor, Drag, El, Key, KeyEvent, Orientation, Phase, Tx, el};

use crate::focus::FocusExt;
use crate::foundations::{SPACE, Theme};

/// The strip's thickness across its edge, centred on it: the width of a pane's grab room.
pub const HANDLE: f32 = SPACE.sm;
/// How far an arrow key moves the edge, and with Shift.
pub const KEY_STEP: f32 = SPACE.sm;
pub const KEY_STEP_COARSE: f32 = SPACE.xxl;

/// The resize gesture: idle, pressed at a width, or dragging from that width.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Resize {
    #[default]
    Idle,
    /// Pressed at this width; nothing has moved yet, so nothing has changed.
    Pressed(f32),
    /// Dragging from this width.
    Dragging(f32),
}

/// What happens to a [`Resize`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ResizeEvent {
    /// The pointer went down on the edge, with the pane this wide.
    Press(f32),
    /// The pointer is this far from where it went down, along the direction the pane grows.
    Move(f32),
    /// The pointer went up: the width stays where the drag left it.
    Release,
    /// The gesture was taken away (Escape, the window lost focus): the width goes back.
    Cancel,
}

impl Resize {
    /// Whether the pane is being dragged: a press that has moved.
    pub fn is_dragging(self) -> bool {
        matches!(self, Resize::Dragging(_))
    }

    /// One step of the gesture; returns the new width when it changes. Widths clamp to
    /// `range`; a cancel while dragging restores the width the drag started from; a press and
    /// release without a move changes nothing; a `Press` while a gesture is under way is
    /// ignored.
    pub fn step(&mut self, event: ResizeEvent, range: RangeInclusive<f32>) -> Option<f32> {
        let (min, max) = (*range.start(), *range.end());
        match (*self, event) {
            (Resize::Idle, ResizeEvent::Press(w)) => *self = Resize::Pressed(w),
            (Resize::Pressed(from) | Resize::Dragging(from), ResizeEvent::Move(dx)) if dx != 0.0 || self.is_dragging() => {
                *self = Resize::Dragging(from);
                // `max.max(min)`: a reversed range pins to its minimum rather than panic.
                return Some((from + dx).max(min).min(max.max(min)));
            }
            (Resize::Dragging(from), ResizeEvent::Cancel) => {
                *self = Resize::Idle;
                return Some(from);
            }
            (_, ResizeEvent::Cancel | ResizeEvent::Release) => *self = Resize::Idle,
            _ => {}
        }
        None
    }
}

/// Which side of its edge the pane being resized is on. Both follow the reading direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    /// The pane is before the edge, so the edge is its trailing one: dragging toward the end
    /// of the line (right, in LTR; down, on a row edge) grows it. A sidebar's edge.
    #[default]
    Trailing,
    /// The pane is after the edge, so the edge is its leading one: dragging toward the start
    /// grows it. A side region's edge, or a dock's top.
    Leading,
}

/// Which way the edge runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HandleAxis {
    /// A vertical edge between columns: sets a width, drags along x, `Cursor::ResizeColumn`.
    #[default]
    Column,
    /// A horizontal edge between rows: sets a height, drags along y, `Cursor::ResizeRow`.
    Row,
}

impl HandleAxis {
    const fn cursor(self) -> Cursor {
        match self {
            HandleAxis::Column => Cursor::ResizeColumn,
            HandleAxis::Row => Cursor::ResizeRow,
        }
    }

    const fn orientation(self) -> Orientation {
        match self {
            HandleAxis::Column => Orientation::Vertical,
            HandleAxis::Row => Orientation::Horizontal,
        }
    }
}

/// How far the pane grows when the pointer travels `travel` points along the axis (x or y,
/// from the press): its sign follows the pane's `side`, and `rtl` mirrors a column edge.
pub fn growth(travel: f32, side: Side, rtl: bool) -> f32 {
    let toward_end = if rtl { -travel } else { travel };
    match side {
        Side::Trailing => toward_end,
        Side::Leading => -toward_end,
    }
}

/// What the handle was built with, copied into its handlers.
#[derive(Clone, Copy)]
struct Cfg {
    axis: HandleAxis,
    side: Side,
    min: f32,
    max: f32,
    /// Whether the caller gave a range: without one there are no ends to jump or report.
    bounded: bool,
    default: Option<f32>,
    tab_stop: bool,
}

impl Cfg {
    fn rtl(self) -> bool {
        self.axis == HandleAxis::Column && orcflow_i18n::direction() == orcflow_i18n::Direction::Rtl
    }

    fn range(self) -> RangeInclusive<f32> {
        self.min..=self.max
    }
}

type Bind = Box<dyn FnOnce(El, Cfg) -> El>;

/// An invisible edge that resizes a pane.
///
/// `ResizeHandle::new("sidebar-resize", w).range(136.0, 640.0).state(access).build(t)`. Place
/// it in the element the pane lives in (an absolute strip over it): `edge` is where the edge
/// is, in that parent's points from its top-left, along x for a [`HandleAxis::Column`] edge
/// and along y for a row edge. The strip runs the parent's full length unless
/// [`inset_start`](Self::inset_start) clears room at its start.
pub struct ResizeHandle {
    key: String,
    edge: f32,
    axis: HandleAxis,
    side: Side,
    range: Option<(f32, f32)>,
    default: Option<f32>,
    inset: f32,
    width: Option<f32>,
    label: Option<String>,
    tab_stop: bool,
    bind: Option<Bind>,
}

impl ResizeHandle {
    /// A handle keyed `key` on the edge `edge` points in from the parent's start.
    pub fn new(key: impl Into<String>, edge: f32) -> Self {
        Self {
            key: key.into(),
            edge,
            axis: HandleAxis::Column,
            side: Side::Trailing,
            range: None,
            default: None,
            inset: 0.0,
            width: None,
            label: None,
            tab_stop: false,
            bind: None,
        }
    }

    /// The widths a drag stays within, inclusive; anything from 0 goes by default, and then
    /// Home and End do nothing and no range is told to assistive technology.
    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.range = Some((min, max));
        self
    }

    /// Which side of the edge the pane is on; before it (its trailing edge) by default.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// A row edge between a pane above and one below (a dock's top) instead of a column edge.
    pub fn axis(mut self, axis: HandleAxis) -> Self {
        self.axis = axis;
        self
    }

    /// The size a double-click returns the pane to. Without it a double-click does nothing.
    pub fn default_width(mut self, width: f32) -> Self {
        self.default = Some(width);
        self
    }

    /// Points to leave clear at the strip's start (a titlebar row the edge does not reach).
    pub fn inset_start(mut self, points: f32) -> Self {
        self.inset = points;
        self
    }

    /// The pane's current size, told to assistive technology as the separator's value (with
    /// the range). Optional: nothing else reads it.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Its accessible name; "Resize" by default. A blank one keeps the default.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.label = (!label.trim().is_empty()).then_some(label);
        self
    }

    /// Makes it a keyboard stop with a visible ring: the arrows along its axis move the edge
    /// ([`KEY_STEP`], Shift [`KEY_STEP_COARSE`]), Home and End go to the ends of the range.
    /// Off by default, as an invisible edge is for the pointer.
    pub fn tab_stop(mut self, on: bool) -> Self {
        self.tab_stop = on;
        self
    }

    /// Where the gesture and the width live in the app's state, as one function: the
    /// [`Resize`] and the size it sets. The handle steps the machine itself and writes the
    /// width it returns (the commits are instant, so a pane that animates its size follows
    /// the pointer). The size is also read when a press starts. Wire it last.
    pub fn state<S: 'static>(mut self, access: impl for<'a> Fn(&'a mut S) -> (&'a mut Resize, &'a mut f32) + 'static) -> Self {
        let access = Rc::new(access);
        self.bind = Some(Box::new(move |handle, cfg| bind(handle, cfg, access)));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let (min, max) = self.range.map_or((0.0, f32::MAX), |(min, max)| (min, max.max(min)));
        let cfg = Cfg {
            axis: self.axis,
            side: self.side,
            min,
            max,
            bounded: self.range.is_some(),
            // A default the range can't hold resets to its nearest end.
            default: self.default.map(|d| d.clamp(min, max)),
            tab_stop: self.tab_stop,
        };
        let half = HANDLE / 2.0;
        let handle = el()
            .key(self.key)
            .role("separator")
            .orientation(cfg.axis.orientation())
            .label(self.label.unwrap_or_else(|| orcflow_i18n::t!("layout.resize").to_owned()))
            .cursor(cfg.axis.cursor());
        // Pinned to the parent's start and far edge, so it spans the parent whatever it holds.
        let handle = match cfg.axis {
            HandleAxis::Column => handle.pin(Some(self.edge - half), Some(self.inset), None, Some(0.0)).w(HANDLE),
            HandleAxis::Row => handle.pin(Some(self.inset), Some(self.edge - half), Some(0.0), None).h(HANDLE),
        };
        let handle = match self.width.filter(|_| cfg.bounded) {
            Some(w) => handle.range_value(f64::from(w), f64::from(cfg.min), f64::from(cfg.max)).range_step(f64::from(KEY_STEP)),
            None => handle,
        };
        let handle = if cfg.tab_stop { handle.focusable(true).focus_inset(t.p) } else { handle.focusable(false) };
        match self.bind {
            Some(bind) => bind(handle, cfg),
            None => handle,
        }
    }
}

type Access<S> = Rc<dyn for<'a> Fn(&'a mut S) -> (&'a mut Resize, &'a mut f32)>;

/// Gives `handle` its handlers over the state `access` finds.
fn bind<S: 'static>(handle: El, cfg: Cfg, access: Access<S>) -> El {
    let drag = Rc::clone(&access);
    let mut handle = handle.on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| {
        tx.instant();
        let (state, width) = drag(s);
        let event = match d.phase {
            Phase::Down => ResizeEvent::Press(*width),
            Phase::Move => ResizeEvent::Move(growth(if cfg.axis == HandleAxis::Column { d.dx } else { d.dy }, cfg.side, cfg.rtl())),
            Phase::Up if d.cancelled() => ResizeEvent::Cancel,
            Phase::Up => ResizeEvent::Release,
        };
        if let Some(next) = state.step(event, cfg.range()) {
            *width = next;
        }
    });
    if let Some(default) = cfg.default {
        let reset = Rc::clone(&access);
        handle = handle.on_double_press_tx(move |s: &mut S, tx: &mut Tx| {
            tx.instant();
            let (state, width) = reset(s);
            *state = Resize::Idle;
            *width = default;
        });
    }
    if !cfg.tab_stop {
        return handle;
    }
    // A key or an assistive adjustment is a gesture of one step: press, move, release.
    let nudge = move |access: &Access<S>, s: &mut S, delta: f32| {
        let (state, width) = access(s);
        *state = Resize::Idle;
        let from = *width;
        for event in [ResizeEvent::Press(from), ResizeEvent::Move(delta), ResizeEvent::Release] {
            if let Some(next) = state.step(event, cfg.range()) {
                *width = next;
            }
        }
    };
    let key_access = Rc::clone(&access);
    handle = handle.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
        if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.logo {
            return false;
        }
        // Where the arrow sends the edge, then what that does to the pane.
        let toward_end = match (cfg.axis, &ev.key) {
            (HandleAxis::Column, Key::Right) | (HandleAxis::Row, Key::Down) => 1.0,
            (HandleAxis::Column, Key::Left) | (HandleAxis::Row, Key::Up) => -1.0,
            _ => return false,
        };
        tx.instant();
        let step = if ev.mods.shift { KEY_STEP_COARSE } else { KEY_STEP };
        nudge(&key_access, s, growth(toward_end * step, cfg.side, cfg.rtl()));
        true
    });
    // Assistive technology adjusts by what the pane is: more is wider.
    let step_access = Rc::clone(&access);
    handle = handle.on_step(move |s: &mut S, steps: i32, tx: &mut Tx| {
        tx.instant();
        nudge(&step_access, s, steps as f32 * KEY_STEP);
    });
    if !cfg.bounded {
        return handle;
    }
    handle.on_step_limit(move |s: &mut S, to_max: bool, tx: &mut Tx| {
        tx.instant();
        let (state, width) = access(s);
        *state = Resize::Idle;
        *width = if to_max { cfg.max } else { cfg.min };
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info};
    use rune::{Cx, Env, Mods, Runtime};

    const RANGE: RangeInclusive<f32> = 136.0..=640.0;

    /// The shell's own gesture table, run through the library's machine: same answers.
    #[test]
    fn layout_resize_machine_clamps_and_cancel_restores() {
        let mut st = Resize::Idle;
        assert_eq!(st.step(ResizeEvent::Press(240.0), RANGE), None);
        assert_eq!(st, Resize::Pressed(240.0));
        assert_eq!(st.step(ResizeEvent::Move(1000.0), RANGE), Some(640.0));
        assert_eq!(st.step(ResizeEvent::Move(-1000.0), RANGE), Some(136.0));
        assert_eq!(st.step(ResizeEvent::Move(20.0), RANGE), Some(260.0));
        assert!(st.is_dragging());
        assert_eq!(st.step(ResizeEvent::Cancel, RANGE), Some(240.0), "cancel puts back where the drag began");
        assert_eq!(st, Resize::Idle);
    }

    #[test]
    fn layout_resize_machine_a_press_without_movement_changes_nothing() {
        let mut st = Resize::Idle;
        st.step(ResizeEvent::Press(240.0), RANGE);
        assert_eq!(st.step(ResizeEvent::Move(0.0), RANGE), None);
        assert_eq!(st.step(ResizeEvent::Release, RANGE), None);
        assert_eq!(st, Resize::Idle);
        // Nor does a cancel before it moved.
        st.step(ResizeEvent::Press(240.0), RANGE);
        assert_eq!(st.step(ResizeEvent::Cancel, RANGE), None);
        assert_eq!(st, Resize::Idle);
    }

    #[test]
    fn layout_resize_machine_release_keeps_the_width_and_idle_ignores_the_rest() {
        let mut st = Resize::Idle;
        st.step(ResizeEvent::Press(300.0), RANGE);
        assert_eq!(st.step(ResizeEvent::Move(10.0), RANGE), Some(310.0));
        assert_eq!(st.step(ResizeEvent::Release, RANGE), None, "the width stays where the drag left it");
        assert_eq!(st, Resize::Idle);
        for event in [ResizeEvent::Move(50.0), ResizeEvent::Release, ResizeEvent::Cancel] {
            assert_eq!(st.step(event, RANGE), None, "{event:?} while idle");
            assert_eq!(st, Resize::Idle);
        }
        // A second press mid-gesture does not restart it.
        st.step(ResizeEvent::Press(300.0), RANGE);
        st.step(ResizeEvent::Move(10.0), RANGE);
        assert_eq!(st.step(ResizeEvent::Press(999.0), RANGE), None);
        assert_eq!(st.step(ResizeEvent::Move(20.0), RANGE), Some(320.0), "still from 300");
    }

    #[test]
    fn layout_resize_machine_a_reversed_range_pins_to_its_minimum() {
        let mut st = Resize::Idle;
        st.step(ResizeEvent::Press(200.0), 300.0..=100.0);
        assert_eq!(st.step(ResizeEvent::Move(50.0), 300.0..=100.0), Some(300.0));
    }

    #[test]
    fn layout_resize_growth_follows_the_side_and_mirrors_under_rtl() {
        assert_eq!(growth(20.0, Side::Trailing, false), 20.0);
        assert_eq!(growth(20.0, Side::Trailing, true), -20.0, "RTL: dragging toward the start grows the pane before the edge");
        assert_eq!(growth(20.0, Side::Leading, false), -20.0);
        assert_eq!(growth(20.0, Side::Leading, true), 20.0);
    }

    /// A window with one handle over the state the shell's sidebar keeps.
    struct Demo {
        t: Theme<'static>,
        drag: Resize,
        w: f32,
        make: fn(&Demo) -> ResizeHandle,
    }

    fn demo(t: Theme<'static>, make: fn(&Demo) -> ResizeHandle) -> Runtime<Demo> {
        fn root(s: &Demo, _: &mut Cx<Demo>) -> El {
            el().key("frame").w_full().h_full().child((s.make)(s).state(|s: &mut Demo| (&mut s.drag, &mut s.w)).build(s.t))
        }
        let mut rt = Runtime::new(Demo { t, drag: Resize::Idle, w: 240.0, make }, root, (480.0, 360.0), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt
    }

    fn sidebar_edge(s: &Demo) -> ResizeHandle {
        ResizeHandle::new("edge", s.w).range(136.0, 640.0).default_width(240.0).width(s.w)
    }

    fn drag(rt: &mut Runtime<Demo>, from: (f32, f32), to: (f32, f32)) {
        rt.pointer_down(from.0, from.1);
        rt.frame(0.0);
        rt.pointer_move(to.0, to.1);
        rt.frame(0.0);
    }

    fn up(rt: &mut Runtime<Demo>, at: (f32, f32)) {
        rt.pointer_up(at.0, at.1);
        rt.frame(0.0);
    }

    #[test]
    fn layout_resize_handle_is_an_invisible_8_pt_strip_centred_on_its_edge() {
        for t in both() {
            let rt = demo(t, sidebar_edge);
            let h = info(&rt, "edge");
            assert_eq!(h.rect, [240.0 - HANDLE / 2.0, 0.0, HANDLE, 360.0], "centred on x = 240, the parent's full height");
            assert_eq!(HANDLE, 8.0);
            assert_eq!((h.fill.a, h.border_color), (0.0, None), "drawn with nothing");
            assert!(!h.focusable, "a pointer edge is not a tab stop unless asked");
        }
    }

    #[test]
    fn layout_resize_handle_shows_the_resize_cursor_and_is_one_named_separator() {
        let mut rt = demo(both()[0], sidebar_edge);
        rt.pointer_move(240.0, 100.0);
        rt.frame(0.0);
        assert_eq!(rt.cursor(), Cursor::ResizeColumn);
        let h = info(&rt, "edge");
        assert_eq!((h.role, h.label.as_deref()), ("separator", Some("Resize")));
        assert!(a11y(&rt, "edge").is_some_and(|n| n["name"] == "Resize"));
        // A row edge takes the row cursor, and a given name replaces the default.
        let rt = demo(both()[0], |s| ResizeHandle::new("edge", 100.0).axis(HandleAxis::Row).label("Resize dock").width(s.w));
        let h = info(&rt, "edge");
        assert_eq!((h.rect, h.label.as_deref()), ([0.0, 100.0 - HANDLE / 2.0, 480.0, HANDLE], Some("Resize dock")));
        let mut rt = rt;
        rt.pointer_move(200.0, 100.0);
        rt.frame(0.0);
        assert_eq!(rt.cursor(), Cursor::ResizeRow);
        // A blank name keeps the default.
        let rt = demo(both()[0], |_| ResizeHandle::new("edge", 100.0).label("  "));
        assert_eq!(info(&rt, "edge").label.as_deref(), Some("Resize"));
    }

    #[test]
    fn layout_resize_handle_inset_start_leaves_room_at_the_top() {
        let rt = demo(both()[0], |s| ResizeHandle::new("edge", s.w).inset_start(48.0));
        assert_eq!(info(&rt, "edge").rect, [236.0, 48.0, HANDLE, 312.0]);
    }

    #[test]
    fn layout_resize_handle_drag_sets_the_width_and_release_keeps_it() {
        let mut rt = demo(both()[1], sidebar_edge);
        drag(&mut rt, (240.0, 100.0), (300.0, 100.0));
        assert!((rt.state.w - 300.0).abs() < 0.5, "width {}", rt.state.w);
        assert!(rt.state.drag.is_dragging());
        up(&mut rt, (300.0, 100.0));
        assert!((rt.state.w - 300.0).abs() < 0.5 && rt.state.drag == Resize::Idle);
        assert!((info(&rt, "edge").rect[0] + HANDLE / 2.0 - 300.0).abs() < 0.5, "the handle follows the edge");
    }

    #[test]
    fn layout_resize_handle_drag_clamps_to_its_range() {
        let mut rt = demo(both()[0], sidebar_edge);
        drag(&mut rt, (240.0, 100.0), (470.0, 100.0));
        assert_eq!(rt.state.w, 470.0, "240 + 230");
        rt.pointer_move(479.0, 100.0);
        rt.frame(0.0);
        up(&mut rt, (479.0, 100.0));
        let mut rt = demo(both()[0], |s| ResizeHandle::new("edge", s.w).range(200.0, 260.0));
        drag(&mut rt, (240.0, 100.0), (470.0, 100.0));
        assert_eq!(rt.state.w, 260.0, "stops at the maximum");
        rt.pointer_move(0.0, 100.0);
        rt.frame(0.0);
        assert_eq!(rt.state.w, 200.0, "and at the minimum");
    }

    #[test]
    fn layout_resize_handle_cancel_restores_the_starting_width() {
        let mut rt = demo(both()[0], sidebar_edge);
        drag(&mut rt, (240.0, 100.0), (320.0, 100.0));
        assert!((rt.state.w - 320.0).abs() < 0.5);
        rt.cancel_pointer();
        rt.frame(0.0);
        assert_eq!((rt.state.w, rt.state.drag), (240.0, Resize::Idle));
    }

    #[test]
    fn layout_resize_handle_a_press_and_release_without_a_move_changes_nothing() {
        let mut rt = demo(both()[0], sidebar_edge);
        drag(&mut rt, (240.0, 100.0), (240.0, 100.0));
        up(&mut rt, (240.0, 100.0));
        assert_eq!((rt.state.w, rt.state.drag), (240.0, Resize::Idle));
    }

    #[test]
    fn layout_resize_handle_on_the_leading_side_a_drag_toward_the_start_grows_the_pane() {
        let mut rt = demo(both()[0], |s| ResizeHandle::new("edge", 480.0 - s.w).side(Side::Leading).range(100.0, 400.0));
        let x = 480.0 - 240.0;
        drag(&mut rt, (x, 100.0), (x - 60.0, 100.0));
        assert!((rt.state.w - 300.0).abs() < 0.5, "width {}", rt.state.w);
        up(&mut rt, (x - 60.0, 100.0));
    }

    #[test]
    fn layout_resize_handle_on_a_row_edge_a_drag_along_y_sets_the_height() {
        // A dock under the edge: it grows as the edge goes up.
        let mut rt = demo(both()[0], |s| ResizeHandle::new("edge", 360.0 - s.w).axis(HandleAxis::Row).side(Side::Leading).range(60.0, 300.0));
        let y = 360.0 - 240.0;
        drag(&mut rt, (100.0, y), (100.0, y - 40.0));
        assert!((rt.state.w - 280.0).abs() < 0.5, "height {}", rt.state.w);
        up(&mut rt, (100.0, y - 40.0));
    }

    #[test]
    fn layout_resize_handle_a_double_click_resets_to_the_default_width() {
        let mut rt = demo(both()[0], sidebar_edge);
        drag(&mut rt, (240.0, 100.0), (320.0, 100.0));
        up(&mut rt, (320.0, 100.0));
        assert!(rt.state.w > 300.0);
        let x = rt.state.w;
        for _ in 0..2 {
            rt.pointer_down(x, 100.0);
            rt.pointer_up(x, 100.0);
            rt.frame(0.0);
        }
        assert_eq!((rt.state.w, rt.state.drag), (240.0, Resize::Idle));
        // Without a default width a double-click leaves it.
        let mut rt = demo(both()[0], |s| ResizeHandle::new("edge", s.w));
        rt.state.w = 300.0;
        rt.frame(0.0);
        for _ in 0..2 {
            rt.pointer_down(300.0, 100.0);
            rt.pointer_up(300.0, 100.0);
            rt.frame(0.0);
        }
        assert_eq!(rt.state.w, 300.0);
    }

    #[test]
    fn layout_resize_handle_without_a_range_has_no_ends_to_jump_to() {
        let mut rt = demo(both()[0], |s| ResizeHandle::new("edge", s.w).tab_stop(true).width(s.w));
        let text = a11y(&rt, "edge").expect("in the tree").to_string();
        assert!(!text.contains("e38") && !text.contains("340282"), "no endless maximum told: {text}");
        focused(&mut rt);
        press(&mut rt, Key::End, false);
        press(&mut rt, Key::Home, false);
        assert_eq!(rt.state.w, 240.0, "Home and End need a range");
        press(&mut rt, Key::Right, false);
        assert_eq!(rt.state.w, 240.0 + KEY_STEP, "the arrows still step");
    }

    #[test]
    fn layout_resize_handle_a_default_outside_the_range_resets_to_its_nearest_end() {
        let mut rt = demo(both()[0], |s| ResizeHandle::new("edge", s.w).range(136.0, 260.0).default_width(800.0));
        for _ in 0..2 {
            rt.pointer_down(240.0, 100.0);
            rt.pointer_up(240.0, 100.0);
            rt.frame(0.0);
        }
        assert_eq!(rt.state.w, 260.0);
    }

    #[test]
    fn layout_resize_handle_reports_its_size_and_range_to_assistive_technology() {
        let rt = demo(both()[0], sidebar_edge);
        let node = a11y(&rt, "edge").expect("in the tree");
        let text = node.to_string();
        assert!(text.contains("240") && text.contains("136") && text.contains("640"), "{text}");
    }

    fn focused(rt: &mut Runtime<Demo>) {
        rt.update(|_, tx| tx.focus("edge", true));
        rt.frame(0.0);
    }

    fn press(rt: &mut Runtime<Demo>, key: Key, shift: bool) {
        rt.key(KeyEvent { key, mods: Mods { shift, ..Mods::default() } });
        rt.frame(0.0);
    }

    #[test]
    fn layout_resize_handle_as_a_tab_stop_the_arrows_move_its_edge() {
        let mut rt = demo(both()[0], |s| ResizeHandle::new("edge", s.w).range(136.0, 640.0).tab_stop(true));
        assert!(info(&rt, "edge").focusable);
        focused(&mut rt);
        assert!(info(&rt, "edge").focused);
        press(&mut rt, Key::Right, false);
        assert_eq!(rt.state.w, 240.0 + KEY_STEP);
        press(&mut rt, Key::Left, true);
        assert_eq!(rt.state.w, 240.0 + KEY_STEP - KEY_STEP_COARSE);
        // Up and Down are a slider's: more and less, whichever way the edge runs.
        press(&mut rt, Key::Up, false);
        assert_eq!(rt.state.w, 240.0 + 2.0 * KEY_STEP - KEY_STEP_COARSE);
        press(&mut rt, Key::Down, false);
        assert_eq!(rt.state.w, 240.0 + KEY_STEP - KEY_STEP_COARSE);
        press(&mut rt, Key::Home, false);
        assert_eq!(rt.state.w, 136.0);
        press(&mut rt, Key::End, false);
        assert_eq!(rt.state.w, 640.0);
        press(&mut rt, Key::Right, false);
        assert_eq!(rt.state.w, 640.0, "clamped");
        assert_eq!(rt.state.drag, Resize::Idle);
    }

    #[test]
    fn layout_resize_handle_the_arrows_send_the_edge_where_they_point_on_either_side() {
        let mut rt = demo(both()[0], |s| ResizeHandle::new("edge", 480.0 - s.w).side(Side::Leading).tab_stop(true));
        focused(&mut rt);
        press(&mut rt, Key::Left, false);
        assert_eq!(rt.state.w, 240.0 + KEY_STEP, "the edge went left, so the pane after it grew");
        let mut rt = demo(both()[0], |s| ResizeHandle::new("edge", 360.0 - s.w).axis(HandleAxis::Row).side(Side::Leading).tab_stop(true));
        focused(&mut rt);
        press(&mut rt, Key::Up, false);
        assert_eq!(rt.state.w, 240.0 + KEY_STEP, "a dock grows as its top edge goes up");
    }
}
