//! ActivityGroup: a turn's steps folded under one line that says what was done.
//!
//! Ported from opencode-rune's session-view `turns/view.rs` (`group`; MIT, Copyright (c) 2026
//! Anomaly; see `NOTICE`), with its transcript, sticky headers, virtual rows, fold ghosts, file
//! cards and event rows cut (D21): the group is a disclosure over the rows the app draws.
//!
//! ```ignore
//! ActivityGroup::of("turn-3-activity", &steps)          // "Edited 2 files · 3 reads, 1 command"
//!     .rows(vec![/* the app's step rows */])
//!     .open(app.open.contains("turn-3-activity"))
//!     .reduced_motion(cx.is_reduced_motion())
//!     .on_toggle(|s: &mut App, _| s.toggle("turn-3-activity"))
//!     .build(t)
//! ```
//!
//! - **Trigger**: a [`TRIGGER_H`] row holding the label in the muted ink, and, after it, the
//!   disclosure arrow, which shows while the pointer is over the row or keyboard focus is in it
//!   (and always while open). While a step runs ([`running`](ActivityGroup::running)) the label
//!   shimmers (`feedback::ShimmerText`), sweeping a light band across the words; under Reduce
//!   Motion the band rests over the middle of them.
//! - **Open**: the app's rows stand [`INSET`] in from the start edge, [`STEP_GAP`] apart, with a
//!   rail along them: a hairline [`RAIL_AT`] in, which brightens under the pointer, and, as its
//!   hit strip, a press on it shuts the group, as the trigger does (not a Tab stop).
//! - **Direction**: the inset, the rail and the row's flow sit on the start side, the left in a
//!   left-to-right locale and the right in a right-to-left one ([`inset_sides`], [`rail_sides`]).
//! - **Accessibility**: one `button` named by the label that reads expanded or collapsed, and
//!   busy while a step runs; the words, the shimmer's copies, the arrow and the rail are hidden
//!   from the tree. The rows are the app's own. A group with no steps and no words is named
//!   "0 steps", never nothing.
//! - **No `on_toggle`**: a group the app gave no press has nothing to open, as a
//!   [`ToolCall`](crate::tool::ToolCall) without one: a still `group` row of the same label, no
//!   arrow, no rail, no body, no focus stop.
//!
//! Parts, keyed `<key>`, `<key>-trigger`, `<key>-words`, `<key>-label`, `<key>-arrow`,
//! `<key>-body`, `<key>-rail`, `<key>-rail-line` and `<key>-steps`. Stateless: `open` is the
//! app's, and so is the press that flips it (`on_toggle`).

use std::rc::Rc;

use rune::{El, Tx, col, el, row, text};
use rune_kit::Acts;
use sleipnir_ui::elements::DisclosureArrow;
use sleipnir_ui::feedback::ShimmerText;
use sleipnir_ui::focus::FocusExt;
use sleipnir_ui::foundations::space::COMPACT;
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme, motion};
use sleipnir_ui::style::hover_reveal;

use super::label;
use super::rules::{Kind, Step};
use crate::{flow, rtl};

/// The trigger's height: a compact row's.
pub const TRIGGER_H: f32 = COMPACT.row_h;
/// How far in from the start edge the steps stand, and how wide the rail's hit strip is.
pub const INSET: f32 = 14.0;
/// How far in from the start edge the rail's line runs (inside its hit strip).
pub const RAIL_AT: f32 = SPACE.xxs;
/// The rail's line: one point, at rest at half the border's ink.
const RAIL_W: f32 = 1.0;
/// The line's ink at rest, against full under the pointer.
const RAIL_REST: f32 = 0.5;
/// Between the label and its arrow.
const GAP: f32 = SPACE.xs;
/// Between the steps, and above and below them.
pub const STEP_GAP: f32 = SPACE.xs;
/// Above the steps and below them, inside the body.
const BODY_PAD: f32 = SPACE.xs;

/// The body's padding, `[left, right]`: the steps stand [`INSET`] in from the start edge, the
/// left in a left-to-right locale (`rtl` false) and the right in a right-to-left one.
pub const fn inset_sides(rtl: bool) -> [f32; 2] {
    if rtl { [0.0, INSET] } else { [INSET, 0.0] }
}

/// Where the rail's hit strip pins, `[left, right]`: against the start edge.
pub const fn rail_sides(rtl: bool) -> [Option<f32>; 2] {
    if rtl { [None, Some(0.0)] } else { [Some(0.0), None] }
}

/// Where the rail's line pins inside its strip, `[left, right]`: [`RAIL_AT`] in from the start
/// edge.
pub const fn line_sides(rtl: bool) -> [Option<f32>; 2] {
    if rtl { [None, Some(RAIL_AT)] } else { [Some(RAIL_AT), None] }
}

/// What pressing a disclosure does, for the trigger and for the rail beside the steps: the
/// app's one handler, attached to both.
#[derive(Default)]
pub(super) struct Toggle {
    trigger: Acts,
    rail: Acts,
    set: bool,
}

impl Toggle {
    /// Whether the app gave a press: without one there is nothing to open.
    const fn is_set(&self) -> bool {
        self.set
    }

    pub(super) fn on<S: 'static>(&mut self, f: impl Fn(&mut S, &mut Tx) + 'static) {
        self.set = true;
        let f = Rc::new(f);
        let rail = Rc::clone(&f);
        self.trigger.press_tx(move |s: &mut S, tx: &mut Tx| f(s, tx));
        self.rail.press_tx(move |s: &mut S, tx: &mut Tx| rail(s, tx));
    }
}

/// What a disclosure's trigger says and shows.
pub(super) struct Face {
    pub key: String,
    pub label: String,
    pub open: bool,
    /// The label shimmers and the trigger reads busy.
    pub running: bool,
    /// There is something to open: a button with an arrow; else a plain line of words. Only
    /// with a press to open it ([`Toggle::on`]) too: a disclosure with none is a still line.
    pub expandable: bool,
    pub reduced: bool,
}

/// The disclosure both [`ActivityGroup`] and [`Thoughts`](super::Thoughts) draw: a trigger row
/// and, while open, `content` hung from the rail.
pub(super) fn disclosure(t: Theme, rtl: bool, face: Face, toggle: Toggle, content: El) -> El {
    let Face { key, label, open, running, expandable, reduced } = face;
    let expandable = expandable && toggle.is_set();
    let part = |name: &str| format!("{key}-{name}");
    let reveal = if reduced { motion::INSTANT } else { motion::HOVER_REVEAL };

    let words = if running {
        let shimmer = ShimmerText::new(part("label"), label.clone()).role(TextRole::Row).build(t).a11y_hidden();
        row().key(part("words")).shrink().min_w(0.0).clip_soft(0.0).child(shimmer)
    } else {
        let words = text(label.clone()).key(part("label")).font(t.font(TextRole::Row)).color(t.muted()).a11y_hidden();
        row().key(part("words")).shrink().min_w(0.0).child(words.truncate_fade())
    };
    let arrow = expandable.then(|| {
        let arrow = DisclosureArrow::new(open).build(t).key(part("arrow"));
        if open { arrow } else { hover_reveal(arrow) }
    });
    let trigger = row().key(part("trigger")).w_full().min_w(0.0).h(TRIGGER_H).gap(GAP).center_y().radius(RADIUS.md).dir(flow(rtl)).busy(running);
    let trigger = trigger.label(label).child(words).children(arrow);
    let trigger = if expandable {
        let trigger = trigger.role("button").expanded(open).focusable(true).focus_default(t.p).press_on_return();
        toggle.trigger.apply(trigger.hover_group().hover_motion(reveal, reveal), true)
    } else {
        trigger.role("group")
    };

    let body = (open && expandable).then(|| {
        let [pad_l, pad_r] = inset_sides(rtl);
        let [strip_l, strip_r] = rail_sides(rtl);
        let [line_l, line_r] = line_sides(rtl);
        let line = el().key(part("rail-line")).pin(line_l, Some(0.0), line_r, Some(0.0)).w(RAIL_W).fill(t.border()).group_opacity(RAIL_REST, 1.0);
        let strip = el()
            .key(part("rail"))
            .pin(strip_l, Some(0.0), strip_r, Some(0.0))
            .w(INSET)
            .hover_group()
            .hover_motion(motion::INSTANT, motion::INSTANT)
            .focusable(false)
            .a11y_hidden()
            .child(line);
        let strip = toggle.rail.apply(strip, true);
        col().key(part("body")).w_full().pl(pad_l).pr(pad_r).py(BODY_PAD).child(strip).child(content)
    });
    col().key(key.clone()).w_full().child(trigger).children(body)
}

/// `ActivityGroup::of("turn-3-activity", &steps).rows(rows).open(open).build(t)`.
pub struct ActivityGroup {
    key: String,
    label: String,
    rows: Vec<El>,
    open: bool,
    running: bool,
    reduced: bool,
    toggle: Toggle,
}

impl ActivityGroup {
    /// A group keyed `key` whose trigger says `label`, shut, with no rows.
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self { key: key.into(), label: label.into(), rows: Vec::new(), open: false, running: false, reduced: false, toggle: Toggle::default() }
    }

    /// A group keyed `key` of the facts in `steps`: its label is their [`label::label`] and it
    /// is [`running`](Self::running) while one of them is ([`label::running`]).
    pub fn of(key: impl Into<String>, steps: &[Step]) -> Self {
        Self::new(key, label::label(steps)).running(label::running(steps))
    }

    /// The step rows shown while open, the app's own, in order.
    pub fn rows(mut self, rows: Vec<El>) -> Self {
        self.rows = rows;
        self
    }

    /// Whether the app holds the group open: its rows show under the trigger.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// A step is under way: the label shimmers and the trigger reads busy.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// Under Reduce Motion the arrow shows and hides at once instead of fading: a view passes
    /// `cx.is_reduced_motion()`.
    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced = reduced;
        self
    }

    /// What pressing the trigger (or the rail, or Enter or Space on the trigger) does: the app
    /// flips the `open` it holds.
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.toggle.on(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        self.build_in(t, rtl())
    }

    /// [`build`](Self::build) for a locale that runs right to left (`rtl`) or not.
    fn build_in(self, t: Theme, rtl: bool) -> El {
        let Self { key, label, rows, open, running, reduced, toggle } = self;
        // A group is never nameless: with no steps and no words it counts none.
        let label = if label.trim().is_empty() { label::lead_text(Kind::Other, 0) } else { label };
        let steps = col().key(format!("{key}-steps")).w_full().gap(STEP_GAP).children(rows);
        disclosure(t, rtl, Face { key, label, open, running, expandable: true, reduced }, toggle, steps)
    }
}

#[cfg(test)]
mod tests;
