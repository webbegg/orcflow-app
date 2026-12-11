//! ProgressLine: how far along something is, on one line, held still while it counts.
//!
//! Hex's `progress_line` and `compact_progress`: a percentage in tabular figures, a bar, an
//! optional stage ("Downloading"), an optional × to cancel. The percentage sits in a slot as
//! wide as "100%", so the bar's ends stay where they are as the digits grow. With no value the
//! work has no figure yet: no percentage, and the kit's bar sweeping.

use rune::{El, Tx, col, row, text};
use rune_kit::{Acts, ControlSize, IconButton, IconButtonVariant, Progress};

use crate::foundations::{SPACE, TextRole, Theme};

/// The widest the percentage reads, which the slot holds room for.
const WIDEST: &str = "100%";

/// The whole percent `value` shows, 0 to 100; a value that is not a number shows 0.
pub fn percent(value: f32) -> u8 {
    (unit(value) * 100.0).round() as u8
}

/// A fraction held to 0..=1: past either end (infinities too, as a saturated ratio gives) it
/// is that end, and what is not a number is 0.
pub(crate) fn unit(fraction: f32) -> f32 {
    if fraction.is_nan() { 0.0 } else { fraction.clamp(0.0, 1.0) }
}

/// `ProgressLine::new("download", Some(0.42)).stage("Downloading").on_cancel(|s: &mut App, _|
/// ..).build(t)`: `value` in 0..=1, or `None` while there is no figure to show.
pub struct ProgressLine {
    key: String,
    value: Option<f32>,
    stage: Option<String>,
    label: Option<String>,
    cancel: Acts,
    cancel_label: String,
    cancellable: bool,
}

impl ProgressLine {
    pub fn new(key: impl Into<String>, value: Option<f32>) -> Self {
        Self {
            key: key.into(),
            value,
            stage: None,
            label: None,
            cancel: Acts::new(),
            cancel_label: sleipnir_i18n::t!("feedback.cancel").to_owned(),
            cancellable: false,
        }
    }

    /// What it is doing now ("Downloading", "Unpacking"), small above the bar.
    pub fn stage(mut self, s: impl Into<String>) -> Self {
        self.stage = Some(s.into());
        self
    }

    /// The accessible name: what is progressing ("Voice model"). The stage, else "Progress",
    /// by default.
    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = Some(l.into());
        self
    }

    /// A ghost × at the end, named "Cancel" (or `cancel_label`), that stops the work.
    pub fn on_cancel<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.cancel.press_tx(f);
        self.cancellable = true;
        self
    }

    /// The ×'s accessible name, where "Cancel" alone is too little ("Cancel download").
    pub fn cancel_label(mut self, l: impl Into<String>) -> Self {
        self.cancel_label = l.into();
        self
    }

    pub fn build(self, t: Theme) -> El {
        let name = self.label.or_else(|| self.stage.clone()).unwrap_or_else(|| sleipnir_i18n::t!("feedback.progress").to_owned());
        let mut line = row().key(self.key).role("progressbar").label(name).w_full().gap(SPACE.sm).center_y();
        if let Some(v) = self.value {
            let shown = percent(v);
            line = line.range_value(f64::from(shown) / 100.0, 0.0, 1.0).a11y_value(format!("{shown}%"));
            line = line.child(slot(t, shown));
        }
        let mut main = col().key("main").grow(1.0).shrink().min_w(0.0).gap(SPACE.xs);
        if let Some(stage) = self.stage {
            main = main.child(t.typeset(TextRole::Meta, stage).key("stage").truncate().a11y_hidden());
        }
        line = line.child(main.child(Progress::new(self.value.map(unit)).build(t.k).key("bar").a11y_hidden()));
        if self.cancellable {
            let button = IconButton::new(t.k.glyph.close)
                .variant(IconButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .label(self.cancel_label)
                .build(t.k)
                .key("cancel");
            line = line.child(self.cancel.apply(button, true));
        }
        line
    }
}

/// The percentage, right-aligned in room for the widest it gets.
fn slot(t: Theme, shown: u8) -> El {
    let font = t.font(TextRole::Clock);
    let room = rune::text::measure(WIDEST, &[], font, None).0.ceil();
    row().key("percent-slot").w(room).justify_end().a11y_hidden().child(text(format!("{shown}%")).key("percent").font(font).color(t.text()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount};

    fn at(v: Option<f32>, t: Theme<'static>) -> El {
        ProgressLine::new("line", v).stage("Downloading").build(t)
    }

    fn zero(t: Theme<'static>) -> El {
        at(Some(0.0), t)
    }
    fn seven(t: Theme<'static>) -> El {
        at(Some(0.07), t)
    }
    fn full(t: Theme<'static>) -> El {
        at(Some(1.0), t)
    }
    fn unknown(t: Theme<'static>) -> El {
        at(None, t)
    }

    #[test]
    fn feedback_progress_line_percent_rounds_and_survives_nonsense() {
        assert_eq!((percent(0.0), percent(0.424), percent(0.425), percent(1.0)), (0, 42, 43, 100));
        assert_eq!((percent(-1.0), percent(7.0), percent(f32::NAN)), (0, 100, 0));
        assert_eq!((percent(f32::INFINITY), percent(f32::NEG_INFINITY)), (100, 0), "past the ends saturates, as 7.0 does");
    }

    #[test]
    fn feedback_progress_line_holds_its_width_while_it_counts() {
        for t in both() {
            let rts = [mount(t, zero), mount(t, seven), mount(t, full)];
            let slot = |i: usize| inside(&rts[i], "line", "percent-slot").rect;
            let bar = |i: usize| inside(&rts[i], "line", "bar").rect;
            for i in 1..3 {
                assert_eq!(slot(i), slot(0), "the percentage slot is the same at 0, 7 and 100");
                assert_eq!(bar(i), bar(0), "so the bar's ends hold still");
            }
            let [d0, d7, d100] = [0, 1, 2].map(|i| inside(&rts[i], "line", "percent").text.unwrap_or_default());
            assert_eq!((d0.as_str(), d7.as_str(), d100.as_str()), ("0%", "7%", "100%"));
        }
    }

    #[test]
    fn feedback_progress_line_reads_in_tabular_figures_with_the_percent_right_aligned() {
        let t = both()[0];
        let rt = mount(t, seven);
        let (slot, percent) = (inside(&rt, "line", "percent-slot").rect, inside(&rt, "line", "percent"));
        assert_eq!(percent.rect[0] + percent.rect[2], slot[0] + slot[2], "it ends where the slot does");
        assert_eq!(percent.text_color, Some(t.text()));
    }

    #[test]
    fn feedback_progress_line_is_a_named_progressbar_with_a_range_value() {
        for t in both() {
            let rt = mount(t, seven);
            let line = info(&rt, "line");
            assert_eq!((line.role, line.label.as_deref()), ("progressbar", Some("Downloading")));
            let node = a11y(&rt, "line").expect("in the accessibility tree");
            assert_eq!(node["role"], "progress-indicator");
            assert_eq!((&node["name"], &node["value"]), (&serde_json::json!("Downloading"), &serde_json::json!("7%")));
            assert_eq!(node["range"][0], 0.07);
            assert!(a11y(&rt, "bar").is_none() && a11y(&rt, "percent-slot").is_none(), "parts are hidden: the line says it once");
        }
    }

    #[test]
    fn feedback_progress_line_without_a_value_is_indeterminate() {
        for t in both() {
            let rt = mount(t, unknown);
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("percent")), "no percentage to show");
            assert!(inside(&rt, "line", "fill").loop_phase.is_some(), "the kit's bar sweeps, and rests under Reduce Motion");
            let json = a11y(&rt, "line").map(|n| n.to_string()).unwrap_or_default();
            assert!(!json.contains('%'), "no value is read: {json}");
        }
    }

    #[test]
    fn feedback_progress_line_is_named_by_the_caller_before_the_stage() {
        fn named(t: Theme<'static>) -> El {
            ProgressLine::new("line", Some(0.5)).stage("Downloading").label("Voice model").build(t)
        }
        fn bare(t: Theme<'static>) -> El {
            ProgressLine::new("line", Some(0.5)).build(t)
        }
        assert_eq!(info(&mount(both()[0], named), "line").label.as_deref(), Some("Voice model"));
        assert_eq!(info(&mount(both()[0], bare), "line").label.as_deref(), Some("Progress"));
    }

    #[test]
    fn feedback_progress_line_cancel_is_a_named_button_that_fires() {
        fn cancellable(t: Theme<'static>) -> El {
            ProgressLine::new("line", Some(0.3))
                .cancel_label("Cancel download")
                .on_cancel(|s: &mut Mounted, _: &mut Tx| s.log.push("cancel"))
                .build(t)
        }
        for t in both() {
            let mut rt = mount(t, cancellable);
            let cancel = info(&rt, "cancel");
            assert_eq!((cancel.role, cancel.label.as_deref()), ("button", Some("Cancel download")));
            assert!(cancel.focusable);
            click(&mut rt, "cancel");
            assert_eq!(rt.state.log, ["cancel"]);
        }
        let rt = mount(both()[0], seven);
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("cancel")), "no handler, no ×");
    }
}
