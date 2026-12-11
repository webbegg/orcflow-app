//! Stepper: numbered steps through a flow, done, current and upcoming.
//!
//! `Stepper::new("setup").steps(["Account", "Plan", "Team", "Done"]).current(1)
//! .on_step(|s: &mut App, i, _| s.step = i).build(t)` draws a numbered marker and a label per
//! step, joined by connector lines. Where people are in the flow is the app's: pass
//! `.current(index)` and move it yourself.
//!
//! - **Marker**: a [`MARKER`] circle. *Done* is the accent's soft wash with a check, *current*
//!   the contrast fill with its digit, *upcoming* a hairline ring with a muted digit. Digits are
//!   tabular, and every marker is the same size, so nothing moves as the flow advances.
//! - **Label**: the text ink for the current step, muted for the rest (one size throughout).
//! - **Connectors**: the accent for those that lead up to the current step, the quiet border
//!   for the rest. They grow to fill a horizontal stepper's width.
//! - **Going back**: with [`on_step`](Stepper::on_step) the *done* steps are buttons that report
//!   their own index; upcoming steps, and the current one, are never pressable. Without it every
//!   step is a plain list item.
//! - **Out of range**: a `current` past the last step saturates, so every step is done.
//! - **Accessibility**: the whole is a `list` named "Steps"; each step is a `listitem` (a `button`
//!   when pressable) named by its label and described as "Step 2 of 4"; the current one is
//!   `aria-current="step"`. The marker, digit, check and lines are out of the tree.
//!
//! Parts are keyed `<key>-step-<i>`, `-marker-<i>`, `-digit-<i>` / `-check-<i>` (a marker shows
//! one), `-label-<i>` and `-line-<i>` (the connector after step `i`).

use std::rc::Rc;

use rune::{Color, Current, El, Tx, col, el, icon, row};
use rune_kit::Acts;

use crate::focus::FocusExt;
use crate::foundations::{METRICS, RADIUS, SPACE, TextRole, Theme, Tone, motion};
use crate::icons;

/// A marker's diameter.
pub const MARKER: f32 = SPACE.xl;
/// The check inside a done marker.
const CHECK: f32 = METRICS.icon;
/// A connector's thickness.
pub const LINE_W: f32 = 2.0;
/// How far a step's fill reaches around its marker and label.
const STEP_PAD: f32 = SPACE.xs;
/// A step's corners: its hover fill.
const STEP_RADIUS: f32 = RADIUS.md;
/// A marker to its label.
const STEP_GAP: f32 = SPACE.sm;
/// A horizontal connector's shortest length, and its room either side.
const LINE_MIN: f32 = SPACE.xl;
const LINE_MARGIN: f32 = SPACE.xs;
/// A vertical connector's length.
const LINE_LEN: f32 = SPACE.md;

/// Which way the steps run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Orientation {
    /// In a line, the connectors filling the width between them.
    #[default]
    Horizontal,
    /// One above the next, the connectors under the markers.
    Vertical,
}

/// Where a step stands against the current one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StepState {
    Done,
    Current,
    Upcoming,
}

/// The state of step `i` when step `current` is the one in progress (0-based). A `current`
/// past the last step leaves every step done.
pub fn step_state(i: usize, current: usize) -> StepState {
    match i.cmp(&current) {
        std::cmp::Ordering::Less => StepState::Done,
        std::cmp::Ordering::Equal => StepState::Current,
        std::cmp::Ordering::Greater => StepState::Upcoming,
    }
}

fn part(key: &str, name: &str, i: usize) -> String {
    format!("{key}-{name}-{i}")
}

/// `Stepper::new("setup").steps(labels).current(1).on_step(..).build(t)`.
pub struct Stepper {
    key: String,
    steps: Vec<String>,
    current: usize,
    orientation: Orientation,
    /// A step's press, made at `build` for each done step.
    press: Option<Box<dyn Fn(usize) -> Acts>>,
}

impl Stepper {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), steps: Vec::new(), current: 0, orientation: Orientation::default(), press: None }
    }

    /// The steps' labels, in order.
    pub fn steps<L: Into<String>>(mut self, labels: impl IntoIterator<Item = L>) -> Self {
        self.steps = labels.into_iter().map(Into::into).collect();
        self
    }

    /// The step in progress, 0-based: those before it are done, those after upcoming. Past the
    /// last step, all are done.
    pub fn current(mut self, index: usize) -> Self {
        self.current = index;
        self
    }

    pub fn orientation(mut self, o: Orientation) -> Self {
        self.orientation = o;
        self
    }

    /// Makes the done steps buttons: pressing one reports its index, to store as the new
    /// `.current(..)`. Upcoming steps and the current one are never pressable.
    pub fn on_step<S: 'static>(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        self.press = Some(Box::new(move |i| {
            let f = Rc::clone(&f);
            let mut acts = Acts::new();
            acts.press_tx(move |s: &mut S, tx: &mut Tx| f(s, i, tx));
            acts
        }));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let total = self.steps.len();
        let current = self.current.min(total);
        let vertical = self.orientation == Orientation::Vertical;
        let mut list = if vertical { col().items_start() } else { row().w_full().min_w(0.0).center_y() };
        list = list.key(self.key.clone()).role("list").label(sleipnir_i18n::t!("navigation.steps"));
        for (i, label) in self.steps.into_iter().enumerate() {
            let state = step_state(i, current);
            let acts = match (&self.press, state) {
                (Some(make), StepState::Done) => Some(make(i)),
                _ => None,
            };
            let step = step(t, &self.key, i, total, label, state, acts);
            if i + 1 == total {
                list = list.child(step);
            } else if vertical {
                list = list.child(col().items_start().child(step).child(vertical_line(t, &self.key, i, i < current)));
            } else {
                list = list.child(step).child(horizontal_line(t, &self.key, i, i < current));
            }
        }
        list
    }
}

/// The colour of a connector: the accent leading up to the current step, the quiet border after.
fn line_color(t: Theme, done: bool) -> Color {
    if done { t.tone(Tone::Accent).fg } else { t.border_muted() }
}

fn horizontal_line(t: Theme, key: &str, i: usize, done: bool) -> El {
    el().key(part(key, "line", i)).grow(1.0).min_w(LINE_MIN).h(LINE_W).mx(LINE_MARGIN).radius(LINE_W / 2.0).fill(line_color(t, done)).a11y_hidden()
}

/// Under the marker's middle: the step's own inset, then half the marker less half the line.
fn vertical_line(t: Theme, key: &str, i: usize, done: bool) -> El {
    el().key(part(key, "line", i))
        .w(LINE_W)
        .h(LINE_LEN)
        .ml(STEP_PAD + (MARKER - LINE_W) / 2.0)
        .radius(LINE_W / 2.0)
        .fill(line_color(t, done))
        .a11y_hidden()
}

/// One step: marker and label, a list item or, when it has `acts`, a button that goes back.
fn step(t: Theme, key: &str, i: usize, total: usize, label: String, state: StepState, acts: Option<Acts>) -> El {
    let c = &t.k.c;
    let ink = if state == StepState::Current { t.text() } else { t.muted() };
    let mut e = row()
        .key(part(key, "step", i))
        .role("listitem")
        .label(label.clone())
        .description(sleipnir_i18n::t!("navigation.step", index = i + 1, total = total))
        .min_w(0.0)
        .padding(STEP_PAD)
        .gap(STEP_GAP)
        .center_y()
        .radius(STEP_RADIUS)
        .child(marker(t, key, i, state))
        .child(t.typeset(TextRole::Row, label).key(part(key, "label", i)).color(ink).truncate().a11y_hidden());
    if state == StepState::Current {
        e = e.current(Current::Step);
    }
    match acts {
        Some(acts) => acts.apply(
            e.role("button").focusable(true).focus_default(t.p).hover(c.hover).press(c.pressed).hover_motion(motion::INSTANT, motion::INSTANT),
            true,
        ),
        None => e,
    }
}

/// The numbered circle: a check on the accent's wash (done), the digit on the contrast fill
/// (current), the digit inside a hairline ring (upcoming).
fn marker(t: Theme, key: &str, i: usize, state: StepState) -> El {
    let c = &t.k.c;
    let m = el().key(part(key, "marker", i)).size(MARKER, MARKER).radius(MARKER / 2.0).center().a11y_hidden();
    let digit = |ink: Color| t.typeset(TextRole::Clock, (i + 1).to_string()).key(part(key, "digit", i)).color(ink);
    match state {
        StepState::Done => {
            let done = t.tone(Tone::Accent);
            m.fill(done.bg).border(t.hair, done.border).child(icon(&icons::CHECK_SMALL, CHECK).key(part(key, "check", i)).color(done.icon))
        }
        StepState::Current => m.fill(c.bg_contrast).child(digit(c.text_contrast)),
        StepState::Upcoming => m.border(t.hair, t.border()).child(digit(t.muted())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount};

    const FLOW: [&str; 4] = ["Account", "Plan", "Team", "Done"];

    fn at(current: usize, orientation: Orientation, t: Theme<'static>) -> El {
        Stepper::new("s").steps(FLOW).current(current).orientation(orientation).build(t).w(400.0)
    }

    fn middle(t: Theme<'static>) -> El {
        at(1, Orientation::Horizontal, t)
    }

    fn past_the_end(t: Theme<'static>) -> El {
        at(9, Orientation::Horizontal, t)
    }

    fn vertical(t: Theme<'static>) -> El {
        at(2, Orientation::Vertical, t)
    }

    fn pressable(t: Theme<'static>) -> El {
        Stepper::new("s")
            .steps(FLOW)
            .current(2)
            .on_step(|s: &mut Mounted, i: usize, _: &mut Tx| s.log.push(["first", "second", "third", "fourth"][i]))
            .build(t)
            .w(400.0)
    }

    #[test]
    fn navigation_stepper_step_state_is_done_before_current_and_upcoming_after() {
        use StepState::*;
        for (i, current, want) in [(0, 0, Current), (1, 0, Upcoming), (0, 2, Done), (2, 2, Current), (3, 2, Upcoming), (3, 4, Done), (3, 99, Done)] {
            assert_eq!(step_state(i, current), want, "step {i} of current {current}");
        }
    }

    #[test]
    fn navigation_stepper_markers_are_done_current_and_upcoming_in_both_themes() {
        for t in both() {
            let rt = mount(t, middle);
            let (c, done) = (&t.k.c, t.tone(Tone::Accent));
            let m: Vec<_> = (0..4).map(|i| info(&rt, &format!("s-marker-{i}"))).collect();
            for (i, e) in m.iter().enumerate() {
                assert_eq!((e.rect[2], e.rect[3], e.radius), (MARKER, MARKER, MARKER / 2.0), "marker {i} is a circle of the named size");
            }
            // Done: the accent's wash and a check, no digit.
            assert_eq!((m[0].fill, m[0].border_color), (done.bg, Some(done.border)));
            assert_eq!(inside(&rt, "s-marker-0", "s-check-0").rect[2], CHECK);
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("s-digit-0")), "a done marker shows no digit");
            // Current: the contrast fill, its digit in the contrast ink.
            assert_eq!(m[1].fill, c.bg_contrast);
            assert_eq!(inside(&rt, "s-marker-1", "s-digit-1").text_color, Some(c.text_contrast));
            assert_eq!(info(&rt, "s-digit-1").text.as_deref(), Some("2"));
            // Upcoming: a hairline ring, the muted digit.
            assert_eq!((m[2].fill, m[2].border_color), (Color::TRANSPARENT, Some(t.border())));
            assert_eq!(info(&rt, "s-digit-2").text_color, Some(t.muted()));
            assert_eq!(info(&rt, "s-digit-3").text.as_deref(), Some("4"));
        }
    }

    #[test]
    fn navigation_stepper_digits_are_tabular_at_one_size() {
        let rt = mount(both()[0], middle);
        let sizes: Vec<_> = (1..4).map(|i| info(&rt, &format!("s-digit-{i}")).text_style.map(|s| s.size)).collect();
        assert!(sizes.iter().all(|s| s.is_some() && *s == sizes[0]), "{sizes:?}");
        assert_eq!(TextRole::Clock.name(), "Clock", "the role that is tabular");
    }

    #[test]
    fn navigation_stepper_labels_are_ink_for_the_current_step_and_muted_for_the_rest() {
        for t in both() {
            let rt = mount(t, middle);
            let inks: Vec<_> = (0..4).map(|i| info(&rt, &format!("s-label-{i}")).text_color).collect();
            assert_eq!(inks, [Some(t.muted()), Some(t.text()), Some(t.muted()), Some(t.muted())]);
            assert_eq!(info(&rt, "s-label-1").text.as_deref(), Some("Plan"));
        }
    }

    #[test]
    fn navigation_stepper_connectors_lead_in_the_accent_up_to_the_current_step() {
        for t in both() {
            let rt = mount(t, middle);
            let fills: Vec<_> = (0..3).map(|i| info(&rt, &format!("s-line-{i}")).fill).collect();
            assert_eq!(fills, [t.tone(Tone::Accent).fg, t.border_muted(), t.border_muted()]);
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("s-line-3")), "one fewer connector than steps");
            let (a, line, b) = (info(&rt, "s-step-0"), info(&rt, "s-line-0"), info(&rt, "s-step-1"));
            assert!(a.rect[0] + a.rect[2] <= line.rect[0] && line.rect[0] + line.rect[2] <= b.rect[0], "the connector is between its steps");
            assert_eq!(line.rect[3], LINE_W);
        }
    }

    #[test]
    fn navigation_stepper_the_whole_is_a_named_list_of_described_items_with_the_current_marked() {
        let rt = mount(both()[0], middle);
        let list = a11y(&rt, "s").unwrap_or_default();
        assert_eq!((list["role"].clone(), list["name"].clone()), ("list".into(), "Steps".into()), "{list}");
        for (i, name) in FLOW.iter().enumerate() {
            let e = info(&rt, &format!("s-step-{i}"));
            assert_eq!((e.role, e.label.as_deref()), ("listitem", Some(*name)));
            let node = a11y(&rt, &format!("s-step-{i}")).unwrap_or_default();
            assert_eq!(node["description"], format!("Step {} of 4", i + 1), "{node}");
            assert_eq!(node.to_string().matches(name).count(), 1, "the label is the name once: {node}");
            for hidden in ["marker", "label"] {
                assert!(a11y(&rt, &format!("s-{hidden}-{i}")).is_none(), "{hidden} {i} is out of the tree");
            }
            assert_eq!(node.get("current").and_then(|c| c.as_str()), (i == 1).then_some("step"), "only step 2 is current: {node}");
        }
        assert!(a11y(&rt, "s-line-0").is_none());
    }

    #[test]
    fn navigation_stepper_a_current_past_the_end_leaves_every_step_done() {
        for t in both() {
            let rt = mount(t, past_the_end);
            for i in 0..4 {
                let marker = info(&rt, &format!("s-marker-{i}"));
                assert_eq!(marker.fill, t.tone(Tone::Accent).bg, "marker {i}");
                assert!(a11y(&rt, &format!("s-step-{i}")).unwrap_or_default().get("current").is_none(), "none is current");
                if i < 3 {
                    assert_eq!(info(&rt, &format!("s-line-{i}")).fill, t.tone(Tone::Accent).fg);
                }
            }
        }
    }

    #[test]
    fn navigation_stepper_nothing_is_pressable_without_on_step() {
        let mut rt = mount(both()[0], middle);
        for i in 0..4 {
            let e = info(&rt, &format!("s-step-{i}"));
            assert_eq!((e.role, e.focusable), ("listitem", false), "step {i}");
        }
        click(&mut rt, "s-step-0");
        assert!(rt.state.log.is_empty());
    }

    #[test]
    fn navigation_stepper_with_on_step_only_the_done_steps_are_buttons_that_go_back_to_themselves() {
        let mut rt = mount(both()[0], pressable);
        let roles: Vec<_> = (0..4).map(|i| (info(&rt, &format!("s-step-{i}")).role, info(&rt, &format!("s-step-{i}")).focusable)).collect();
        assert_eq!(roles, [("button", true), ("button", true), ("listitem", false), ("listitem", false)]);
        assert_eq!(info(&rt, "s-step-0").label.as_deref(), Some("Account"), "still named by its label");
        click(&mut rt, "s-step-1");
        click(&mut rt, "s-step-0");
        click(&mut rt, "s-step-2");
        click(&mut rt, "s-step-3");
        assert_eq!(rt.state.log, ["second", "first"], "the current and upcoming steps do nothing");
    }

    #[test]
    fn navigation_stepper_a_pressable_step_keeps_the_size_of_a_plain_one() {
        for t in both() {
            let (plain, press) = (mount(t, vertical_two), mount(t, vertical_two_pressable));
            for i in 0..2 {
                assert_eq!(info(&plain, &format!("s-step-{i}")).rect, info(&press, &format!("s-step-{i}")).rect, "step {i}");
            }
        }
    }

    fn vertical_two(t: Theme<'static>) -> El {
        Stepper::new("s").steps(["One", "Two"]).current(1).orientation(Orientation::Vertical).build(t)
    }

    fn vertical_two_pressable(t: Theme<'static>) -> El {
        Stepper::new("s").steps(["One", "Two"]).current(1).orientation(Orientation::Vertical).on_step(|_: &mut Mounted, _, _: &mut Tx| {}).build(t)
    }

    #[test]
    fn navigation_stepper_horizontal_steps_share_a_line_and_vertical_ones_a_column() {
        let t = both()[0];
        let h = mount(t, middle);
        let tops: Vec<_> = (0..4).map(|i| info(&h, &format!("s-marker-{i}")).rect[1]).collect();
        assert!(tops.windows(2).all(|w| w[0] == w[1]), "{tops:?}");
        assert_eq!(info(&h, "s").rect[2], 400.0, "it fills the width it is given");
        let v = mount(t, vertical);
        let lefts: Vec<_> = (0..4).map(|i| info(&v, &format!("s-marker-{i}")).rect[0]).collect();
        assert!(lefts.windows(2).all(|w| w[0] == w[1]), "{lefts:?}");
        let ys: Vec<_> = (0..4).map(|i| info(&v, &format!("s-marker-{i}")).rect[1]).collect();
        assert!(ys.windows(2).all(|w| w[1] > w[0]), "{ys:?}");
        // The connector runs down the markers' middle.
        let (m, line) = (info(&v, "s-marker-0"), info(&v, "s-line-0"));
        assert_eq!(line.rect[0] + line.rect[2] / 2.0, m.rect[0] + m.rect[2] / 2.0);
        assert_eq!((line.rect[2], line.rect[3]), (LINE_W, LINE_LEN));
        assert!(line.rect[1] >= m.rect[1] + m.rect[3] && line.rect[1] + line.rect[3] <= info(&v, "s-marker-1").rect[1]);
    }

    #[test]
    fn navigation_stepper_markers_stay_put_as_the_flow_advances() {
        for t in both() {
            let (a, b) = (mount(t, middle), mount(t, past_the_end));
            for i in 0..4 {
                assert_eq!(info(&a, &format!("s-marker-{i}")).rect, info(&b, &format!("s-marker-{i}")).rect, "marker {i}");
                assert_eq!(info(&a, &format!("s-step-{i}")).rect, info(&b, &format!("s-step-{i}")).rect, "step {i}");
            }
        }
    }

    #[test]
    fn navigation_stepper_no_steps_is_an_empty_named_list() {
        fn none(t: Theme<'static>) -> El {
            Stepper::new("s").build(t)
        }
        let rt = mount(both()[0], none);
        assert_eq!(info(&rt, "s").role, "list");
        assert!(rt.elements().iter().all(|e| !e.key.as_deref().is_some_and(|k| k.starts_with("s-"))));
    }
}
