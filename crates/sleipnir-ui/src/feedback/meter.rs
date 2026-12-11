//! RingMeter, LevelMeter and CountdownRing: a value at a glance.
//!
//! None keeps a value of its own: the caller passes what to show (a fraction, a level, what is
//! left) and builds it again when it changes. A [`RingMeter`] shows a fraction with its figure
//! in the middle; a [`LevelMeter`] is hex's three microphone bars, quantised so it draws again
//! only when a step changes; a [`CountdownRing`] is the quiet line that drains round a small
//! button as a timeout runs out.
//!
//! The kit's `ProgressCircle` cannot carry a figure in its middle and its stroke grows with its
//! size, so the rings here are drawn as the kit's other canvases are: a polyline along the arc.

use std::f32::consts::TAU;

use rune::{El, Icon, LineCap, Shape, Tx, canvas, el, icon, row};
use rune_kit::Acts;

use super::progress::{percent, unit};
use crate::focus::FocusExt;
use crate::foundations::{TextRole, Theme, Tone};
use crate::icons;

/// How many segments a full turn of an arc is drawn with: smooth at any size here.
const TURN_STEPS: f32 = 96.0;

/// Points along the circle of radius `r` about `centre`, from `from` to `to` of the way round,
/// clockwise from 12 o'clock (`0.0` is the top, `0.25` the right, `1.0` the top again). Empty
/// when there is no arc to draw; never more than one turn, however far apart they are.
pub(crate) fn arc_points(centre: [f32; 2], r: f32, from: f32, to: f32) -> Vec<[f32; 2]> {
    if !(from.is_finite() && to.is_finite() && r.is_finite()) || to <= from {
        return Vec::new();
    }
    let to = to.min(from + 1.0);
    let n = ((to - from) * TURN_STEPS).ceil().max(1.0) as usize;
    (0..=n)
        .map(|i| {
            let turn = from + (to - from) * i as f32 / n as f32;
            let a = turn * TAU - TAU / 4.0;
            [centre[0] + r * a.cos(), centre[1] + r * a.sin()]
        })
        .collect()
}

// --- RingMeter ---

/// How big a [`RingMeter`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RingSize {
    /// 44 pt, a figure in 11 pt: beside a row's text.
    Small,
    /// 56 pt, 13 pt: a card's stat.
    #[default]
    Medium,
    /// 80 pt, 18 pt: a stat on its own.
    Large,
}

/// Each [`RingSize`]'s diameter and line, small to large: the line grows a point a size, so it
/// stays about a fourteenth of the ring.
const RING_DIAMETERS: [f32; 3] = [44.0, 56.0, 80.0];
const RING_STROKES: [f32; 3] = [3.0, 4.0, 5.0];

impl RingSize {
    const fn index(self) -> usize {
        match self {
            RingSize::Small => 0,
            RingSize::Medium => 1,
            RingSize::Large => 2,
        }
    }

    /// The ring's width and height, in points.
    pub const fn diameter(self) -> f32 {
        RING_DIAMETERS[self.index()]
    }

    /// The line's width, in points.
    pub const fn stroke(self) -> f32 {
        RING_STROKES[self.index()]
    }

    /// The type of the figure in the middle.
    pub const fn text(self) -> TextRole {
        match self {
            RingSize::Small => TextRole::Meta,
            RingSize::Medium => TextRole::Clock,
            RingSize::Large => TextRole::Display,
        }
    }
}

/// `RingMeter::new("disk", 0.42).size(RingSize::Large).label("Disk used").build(t)`: a ring
/// filled clockwise from the top to `value` (0..=1) over a faint track, the percentage centred
/// in it in tabular figures. It reads as a `meter` named by `label`, with its value.
pub struct RingMeter {
    key: String,
    value: f32,
    size: RingSize,
    tone: Tone,
    label: String,
}

impl RingMeter {
    pub fn new(key: impl Into<String>, value: f32) -> Self {
        Self { key: key.into(), value, size: RingSize::default(), tone: Tone::Accent, label: sleipnir_i18n::t!("feedback.value").to_owned() }
    }

    pub fn size(mut self, size: RingSize) -> Self {
        self.size = size;
        self
    }

    /// The line's ink: the accent, by default; a tone when the value means something (a disk
    /// nearly full, in the danger tone).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// What is measured ("Disk used"): the meter's accessible name.
    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = l.into();
        self
    }

    pub fn build(self, t: Theme) -> El {
        let (d, stroke) = (self.size.diameter(), self.size.stroke());
        let (centre, r) = ([d / 2.0, d / 2.0], (d - stroke) / 2.0);
        let value = unit(self.value);
        let shape = Shape::new()
            .stroke_with(arc_points(centre, r, 0.0, 1.0), false, stroke, LineCap::Round, t.border_muted())
            .stroke_with(arc_points(centre, r, 0.0, value), false, stroke, LineCap::Round, t.tone(self.tone).fg)
            .view_box(d, d);
        let shown = percent(value);
        el().key(self.key)
            .role("meter")
            .label(self.label)
            .range_value(f64::from(shown) / 100.0, 0.0, 1.0)
            .a11y_value(format!("{shown}%"))
            .size(d, d)
            .center()
            .child(canvas(shape).key("arc").absolute(0.0, 0.0).size(d, d).inert().a11y_hidden())
            .child(
                t.typeset(self.size.text(), format!("{shown}%")).key("value").font(t.tabular(t.font(self.size.text()))).color(t.text()).a11y_hidden(),
            )
    }
}

// --- LevelMeter ---

/// How many steps a level is quantised to.
pub const LEVEL_STEPS: u8 = 6;
/// The weights of the three bars: the middle one is tallest, and they are uneven at rest too,
/// so the bars never read as an ellipsis.
const BAR_WEIGHTS: [f32; 3] = [0.6, 1.0, 0.75];
/// A bar is 2 pt wide with 2 pt between, in a square 14 pt box.
const BAR_W: f32 = 2.0;
const BAR_GAP: f32 = 2.0;
const LEVEL_BOX: f32 = 14.0;
/// A bar's height: this much, plus its weight of this much at rest, plus its weight of this
/// much for a full level.
const BAR_MIN: f32 = 2.0;
const BAR_REST: f32 = 4.0;
const BAR_GAIN: f32 = 8.0;

/// `level` (0..=1) as the step it shows, `0..=LEVEL_STEPS`: a level between two steps shows the
/// nearer, so the meter draws again only when the step changes. Past either end is that end;
/// what is not a number is 0.
pub fn quantise(level: f32) -> u8 {
    (unit(level) * f32::from(LEVEL_STEPS)).round() as u8
}

/// The height of bar `index` at `step`.
fn bar_height(index: usize, step: u8) -> f32 {
    let weight = BAR_WEIGHTS[index % BAR_WEIGHTS.len()];
    let shown = f32::from(step) / f32::from(LEVEL_STEPS);
    (BAR_MIN + weight * BAR_REST + shown * weight * BAR_GAIN).round()
}

/// `LevelMeter::new("mic", level).label("Microphone level").build(t)`: three bars that rise with
/// `level` (0..=1), dimmed while nothing arrives. Stateless: the app passes the level it wants
/// shown, smoothed with a [`LevelSmoother`] it keeps.
pub struct LevelMeter {
    key: String,
    level: f32,
    label: String,
}

impl LevelMeter {
    pub fn new(key: impl Into<String>, level: f32) -> Self {
        Self { key: key.into(), level, label: sleipnir_i18n::t!("feedback.level").to_owned() }
    }

    /// What is measured ("Microphone level"): the meter's accessible name.
    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = l.into();
        self
    }

    pub fn build(self, t: Theme) -> El {
        let step = quantise(self.level);
        let ink = if step == 0 { t.faint() } else { t.text() };
        let mut bars = row()
            .key(self.key)
            .role("meter")
            .label(self.label)
            .range_value(f64::from(step) / f64::from(LEVEL_STEPS), 0.0, 1.0)
            .a11y_value(format!("{}%", percent(f32::from(step) / f32::from(LEVEL_STEPS))))
            .size(LEVEL_BOX, LEVEL_BOX)
            .gap(BAR_GAP)
            .center();
        for index in 0..BAR_WEIGHTS.len() {
            bars = bars.child(el().key(format!("bar{index}")).size(BAR_W, bar_height(index, step)).radius(BAR_W / 2.0).fill(ink).a11y_hidden());
        }
        bars
    }
}

/// How much of a level is left after one step of falling.
const FALL: f32 = 0.85;
/// Below this a falling level is silence.
const SILENCE: f32 = 0.02;

/// A level that rises at once and falls away, so the bars do not flicker with every sample:
/// the app keeps one and feeds it each reading (`shown = smoother.step(reading)`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LevelSmoother {
    level: f32,
}

impl LevelSmoother {
    pub fn new() -> Self {
        Self::default()
    }

    /// The level to show now for a `level` (0..=1) just read: the reading if it is above what
    /// was shown, else what was shown after it has fallen a step (never below the reading).
    pub fn step(&mut self, level: f32) -> f32 {
        let reading = unit(level);
        self.level = if reading >= self.level {
            reading
        } else {
            let fallen = (self.level * FALL).max(reading);
            if fallen < SILENCE { reading } else { fallen }
        };
        self.level
    }

    /// The level shown now.
    pub fn level(&self) -> f32 {
        self.level
    }
}

// --- CountdownRing ---

/// The round button, and the line round its edge.
const RING: f32 = 28.0;
const RING_STROKE: f32 = 1.5;
/// The × inside.
const RING_ICON: f32 = 12.0;

/// `CountdownRing::new("undo", 0.6).label("Dismiss, closes in 4 seconds").on_press(|s: &mut App, _|
/// ..).build(t)`: a small round × button with a 1.5 pt line round its edge that drains
/// clockwise from the top as `remaining` (0..=1) falls, over a faint track. One calm muted
/// line, no bright head. The app passes `remaining` and builds it again as it changes (rarely
/// enough: a second's worth of steps, not a frame's).
pub struct CountdownRing {
    key: String,
    remaining: f32,
    label: String,
    icon: &'static Icon,
    press: Acts,
}

impl CountdownRing {
    pub fn new(key: impl Into<String>, remaining: f32) -> Self {
        Self { key: key.into(), remaining, label: sleipnir_i18n::t!("common.dismiss").to_owned(), icon: &icons::CLOSE_SMALL, press: Acts::new() }
    }

    /// The button's accessible name, and what it says of the time left ("Dismiss, closes in 4
    /// seconds").
    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = l.into();
        self
    }

    /// What is inside the ring: a × by default.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = icon;
        self
    }

    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.press.press_tx(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let (centre, r) = ([RING / 2.0, RING / 2.0], (RING - RING_STROKE) / 2.0);
        let shape = Shape::new()
            .stroke_with(arc_points(centre, r, 0.0, 1.0), false, RING_STROKE, LineCap::Round, t.border_muted())
            .stroke_with(arc_points(centre, r, 1.0 - unit(self.remaining), 1.0), false, RING_STROKE, LineCap::Round, t.muted())
            .view_box(RING, RING);
        let button = el()
            .key(self.key)
            .role("button")
            .label(self.label)
            .size(RING, RING)
            .center()
            .radius(RING / 2.0)
            .focusable(true)
            .focus_default(t.p)
            .hover(c.hover)
            .press(c.pressed)
            .child(icon(self.icon, RING_ICON).key("icon").color(c.icon_muted).a11y_hidden())
            .child(canvas(shape).key("ring").absolute(0.0, 0.0).size(RING, RING).inert().a11y_hidden());
        self.press.apply(button, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount};

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
    }

    #[test]
    fn feedback_meter_arc_runs_clockwise_from_the_top() {
        let (c, r) = ([10.0, 10.0], 5.0);
        let full = arc_points(c, r, 0.0, 1.0);
        assert!(close(full[0], [10.0, 5.0]) && close(full[full.len() - 1], [10.0, 5.0]), "a full turn starts and ends at the top");
        let quarter = arc_points(c, r, 0.0, 0.25);
        assert!(close(quarter[quarter.len() - 1], [15.0, 10.0]), "a quarter turn clockwise ends at the right");
        let half = arc_points(c, r, 0.0, 0.5);
        assert!(close(half[half.len() - 1], [10.0, 15.0]), "half ends at the bottom");
        assert!(quarter.len() < half.len() && half.len() < full.len());
        assert!(full.iter().all(|p| ((p[0] - 10.0).hypot(p[1] - 10.0) - r).abs() < 1e-3), "every point is on the circle");
    }

    #[test]
    fn feedback_meter_arc_is_empty_when_there_is_nothing_to_draw() {
        assert!(arc_points([0.0, 0.0], 5.0, 0.5, 0.5).is_empty());
        assert!(arc_points([0.0, 0.0], 5.0, 0.8, 0.2).is_empty());
        assert_eq!(arc_points([0.0, 0.0], 5.0, 0.0, 1e9).len(), arc_points([0.0, 0.0], 5.0, 0.0, 1.0).len(), "a span past a turn is one turn");
        assert!(arc_points([0.0, 0.0], 5.0, f32::NAN, 1.0).is_empty());
    }

    fn ring(t: Theme<'static>) -> El {
        RingMeter::new("ring", 0.42).size(RingSize::Large).label("Disk used").build(t)
    }

    #[test]
    fn feedback_ring_meter_is_a_named_meter_with_a_range_value() {
        for t in both() {
            let rt = mount(t, ring);
            let m = info(&rt, "ring");
            assert_eq!((m.role, m.label.as_deref()), ("meter", Some("Disk used")));
            let node = a11y(&rt, "ring").expect("in the accessibility tree");
            assert_eq!(node["role"], "meter");
            assert_eq!(node["value"], "42%");
            assert_eq!(node["range"][0], 0.42);
            assert!(a11y(&rt, "value").is_none() && a11y(&rt, "arc").is_none(), "the figure is read once, as the value");
        }
    }

    #[test]
    fn feedback_ring_meter_keeps_its_size_and_centres_its_figure_at_every_value() {
        fn at(v: f32) -> impl Fn(Theme<'static>) -> El {
            move |t| RingMeter::new("ring", v).size(RingSize::Small).build(t)
        }
        fn zero(t: Theme<'static>) -> El {
            at(0.0)(t)
        }
        fn seven(t: Theme<'static>) -> El {
            at(0.07)(t)
        }
        fn full(t: Theme<'static>) -> El {
            at(1.0)(t)
        }
        for t in both() {
            for view in [zero, seven, full] {
                let rt = mount(t, view);
                let (m, v) = (info(&rt, "ring"), inside(&rt, "ring", "value"));
                assert_eq!((m.rect[2], m.rect[3]), (RingSize::Small.diameter(), RingSize::Small.diameter()));
                let (mid, at) = (m.rect[0] + m.rect[2] / 2.0, v.rect[0] + v.rect[2] / 2.0);
                assert!((mid - at).abs() <= 0.5, "the figure is centred ({at} vs {mid})");
                assert!(v.rect[2] < m.rect[2] - 2.0 * RingSize::Small.stroke(), "and fits inside the line ({} in {})", v.rect[2], m.rect[2]);
            }
        }
    }

    #[test]
    fn feedback_ring_meter_clamps_what_is_not_a_fraction() {
        fn wild(t: Theme<'static>) -> El {
            RingMeter::new("ring", f32::NAN).build(t)
        }
        fn over(t: Theme<'static>) -> El {
            RingMeter::new("ring", 3.0).build(t)
        }
        assert_eq!(inside(&mount(both()[0], wild), "ring", "value").text.as_deref(), Some("0%"));
        assert_eq!(inside(&mount(both()[0], over), "ring", "value").text.as_deref(), Some("100%"));
    }

    #[test]
    fn feedback_level_meter_quantises_to_six_steps() {
        assert_eq!([0.0, 0.08, 0.09, 0.25, 0.5, 0.92, 1.0].map(quantise), [0, 0, 1, 2, 3, 6, 6]);
        assert_eq!([-1.0, 2.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY].map(quantise), [0, 6, 0, 6, 0], "a saturated reading is full");
        let steps: Vec<u8> = (0..=100).map(|i| quantise(i as f32 / 100.0)).collect();
        assert!(steps.windows(2).all(|w| w[0] <= w[1]), "a louder level never shows fewer steps");
        assert_eq!(steps.iter().copied().max(), Some(LEVEL_STEPS));
    }

    #[test]
    fn feedback_level_smoother_rises_at_once_and_falls_away() {
        let mut s = LevelSmoother::new();
        assert_eq!(s.step(0.8), 0.8, "a louder reading shows at once");
        let (a, b) = (s.step(0.0), s.step(0.0));
        assert!(a < 0.8 && b < a && a > 0.0, "silence is let down, not dropped: {a} then {b}");
        assert_eq!(s.step(0.9), 0.9);
        assert_eq!(s.level(), 0.9);
    }

    #[test]
    fn feedback_level_smoother_never_falls_below_the_reading_and_reaches_silence() {
        let mut s = LevelSmoother::new();
        s.step(1.0);
        for _ in 0..4 {
            s.step(0.7);
        }
        assert!(s.level() >= 0.7, "a steady reading holds the level at or above it");
        for _ in 0..80 {
            s.step(0.0);
        }
        assert_eq!(s.level(), 0.0, "it comes to rest");
        assert_eq!(s.step(f32::NAN), 0.0);
        assert_eq!(s.step(5.0), 1.0);
    }

    fn level_view(level: f32) -> impl Fn(Theme<'static>) -> El {
        move |t| LevelMeter::new("mic", level).label("Microphone level").build(t)
    }
    fn idle(t: Theme<'static>) -> El {
        level_view(0.0)(t)
    }
    fn low(t: Theme<'static>) -> El {
        level_view(0.5)(t)
    }
    fn nearly_low(t: Theme<'static>) -> El {
        level_view(0.52)(t)
    }
    fn high(t: Theme<'static>) -> El {
        level_view(1.0)(t)
    }

    #[test]
    fn feedback_level_meter_draws_the_same_bars_within_a_step_and_taller_ones_above() {
        for t in both() {
            let bars = |view: fn(Theme<'static>) -> El| {
                let rt = mount(t, view);
                (0..3).map(|i| inside(&rt, "mic", &format!("bar{i}")).rect).collect::<Vec<_>>()
            };
            assert_eq!(bars(low), bars(nearly_low), "0.50 and 0.52 are one step: nothing to draw again");
            let (rest, some, loud) = (bars(idle), bars(low), bars(high));
            for i in 0..3 {
                assert!(rest[i][3] < some[i][3] && some[i][3] < loud[i][3], "bar {i} rises with the level");
                assert_eq!(rest[i][2], BAR_W);
            }
            assert!(rest[1][3] > rest[0][3] && rest[1][3] > rest[2][3], "the middle bar is tallest, even at rest");
            assert_ne!(rest[0][3], rest[2][3], "and the others are uneven, so the bars never read as an ellipsis");
        }
    }

    #[test]
    fn feedback_level_meter_is_dimmed_when_idle_and_a_named_meter() {
        for t in both() {
            let (rest, live) = (mount(t, idle), mount(t, low));
            assert_eq!(inside(&rest, "mic", "bar1").fill, t.faint());
            assert_eq!(inside(&live, "mic", "bar1").fill, t.text());
            let m = info(&live, "mic");
            assert_eq!((m.role, m.label.as_deref(), m.rect[2], m.rect[3]), ("meter", Some("Microphone level"), LEVEL_BOX, LEVEL_BOX));
            let node = a11y(&live, "mic").expect("in the accessibility tree");
            assert_eq!((node["role"].as_str(), node["range"][0].as_f64()), (Some("meter"), Some(0.5)));
            assert!(a11y(&live, "bar0").is_none());
        }
    }

    fn countdown(t: Theme<'static>) -> El {
        CountdownRing::new("undo", 0.6).label("Dismiss, closes in 4 seconds").on_press(|s: &mut Mounted, _: &mut Tx| s.log.push("dismiss")).build(t)
    }

    #[test]
    fn feedback_countdown_ring_is_a_named_button_that_fires() {
        for t in both() {
            let mut rt = mount(t, countdown);
            let b = info(&rt, "undo");
            assert_eq!((b.role, b.label.as_deref()), ("button", Some("Dismiss, closes in 4 seconds")));
            assert!(b.focusable);
            assert_eq!((b.rect[2], b.rect[3], b.radius), (RING, RING, RING / 2.0), "a round button");
            click(&mut rt, "undo");
            assert_eq!(rt.state.log, ["dismiss"]);
        }
    }

    #[test]
    fn feedback_countdown_ring_draws_its_line_over_the_button_without_taking_its_press() {
        for t in both() {
            let rt = mount(t, countdown);
            let (b, ring) = (info(&rt, "undo"), inside(&rt, "undo", "ring"));
            assert_eq!(ring.rect, b.rect, "the line runs round the button's edge");
            assert!(a11y(&rt, "ring").is_none(), "the button is named once; the line is not a thing");
            assert!(a11y(&rt, "icon").is_none());
        }
    }

    #[test]
    fn feedback_countdown_ring_drains_clockwise_from_the_top() {
        let (centre, r) = ([RING / 2.0, RING / 2.0], (RING - RING_STROKE) / 2.0);
        let line = |remaining: f32| arc_points(centre, r, 1.0 - remaining, 1.0);
        let (full, most, little) = (line(1.0), line(0.6), line(0.2));
        assert!(close(full[0], [RING / 2.0, RING_STROKE / 2.0]), "full: the line starts at the top");
        assert!(close(most[most.len() - 1], full[full.len() - 1]), "what is left always ends at the top");
        assert!(most[0][0] > centre[0] && most[0][1] > centre[1], "0.6 left: it starts low on the right, the top and right gone");
        assert!(most.len() < full.len() && little.len() < most.len());
        assert!(line(0.0).is_empty(), "nothing left, no line");
    }
}
