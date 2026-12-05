//! ReservedSegmented: a segmented control with room for its widest label.
//!
//! Segments that count something ("Turned on · 3") change width as the count does, and a tab
//! slides out from under the pointer that is about to press it. A [`ReservedSegmented`] is the
//! kit's [`SegmentedControl`] at one width that holds the widest label each segment may ever
//! show (`.reserve(&["Discover", "Turned on · 999"])`), so nothing moves as the labels change
//! (hex's `segmented_reserved_tx`). Picking is the kit's: `.on_pick(|s: &mut App, i, tx| ..)`.

use rune::{El, Tx};
use rune_kit::{SegmentedControl, SegmentedMetrics};

use crate::foundations::Theme;

/// The width of a segmented control of `widths.len()` equal segments, each wide enough for the
/// widest of `widths` (a label's drawn width) between `padding_x` either side, in the kit's
/// groove: `inset` around the segments, `gap` between them. Segments are rounded up to a whole
/// point, so the kit's own layout never has to cut a label short.
pub fn reserved_width(widths: &[f32], padding_x: f32, inset: f32, gap: f32) -> f32 {
    let n = widths.len().max(1) as f32;
    let widest = widths.iter().copied().filter(|w| w.is_finite()).fold(0.0_f32, f32::max);
    let segment = (widest.max(0.0) + 2.0 * padding_x.max(0.0)).ceil();
    segment * n + 2.0 * inset.max(0.0) + gap.max(0.0) * (n - 1.0)
}

/// How wide `label` draws in a segment: the kit's UI text (a line height takes no width).
fn label_width(t: Theme, label: &str) -> f32 {
    rune::text::measure(label, &[], t.k.ty.ui, None).0
}

/// The kit's metrics for a segmented control: its theme's, else the built-in.
fn metrics(t: Theme) -> SegmentedMetrics {
    t.k.metrics.segmented.unwrap_or_else(|| SegmentedMetrics::kit(t.k))
}

/// `ReservedSegmented::new(&["Discover", "Turned on · 3"], 1).reserve(&["Discover", "Turned on ·
/// 999"]).on_pick(|s: &mut App, i, _| s.tab = i).build(t)`.
pub struct ReservedSegmented {
    labels: Vec<String>,
    reserve: Vec<String>,
    selected: Option<usize>,
    label: Option<String>,
    pick: Option<Box<dyn FnOnce(SegmentedControl) -> SegmentedControl>>,
}

impl ReservedSegmented {
    /// Segments showing `labels` now, `selected` raised.
    pub fn new<S: AsRef<str>>(labels: &[S], selected: Option<usize>) -> Self {
        let labels: Vec<String> = labels.iter().map(|l| l.as_ref().to_owned()).collect();
        Self { reserve: labels.clone(), labels, selected, label: None, pick: None }
    }

    /// The widest label each segment may show, one per segment in order: room is kept for
    /// whichever of it and the label now shown is wider. A shorter list leaves the later
    /// segments reserving their own label.
    pub fn reserve<S: AsRef<str>>(mut self, widest: &[S]) -> Self {
        for (slot, w) in self.reserve.iter_mut().zip(widest) {
            *slot = w.as_ref().to_owned();
        }
        self
    }

    /// The accessible name of the choice the segments make ("View").
    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = Some(l.into());
        self
    }

    /// A segment picked, by its index.
    pub fn on_pick<S: 'static>(mut self, f: impl Fn(&mut S, usize, &mut Tx) + Clone + 'static) -> Self {
        self.pick = Some(Box::new(move |c| c.on_pick(f)));
        self
    }

    /// The width every segment's room is sized for, in points.
    pub fn width(&self, t: Theme) -> f32 {
        let m = metrics(t);
        let widths: Vec<f32> = self.labels.iter().zip(&self.reserve).map(|(l, r)| label_width(t, l).max(label_width(t, r))).collect();
        reserved_width(&widths, m.padding_x, m.inset, m.gap)
    }

    pub fn build(self, t: Theme) -> El {
        let width = self.width(t);
        let mut control = SegmentedControl::new(&self.labels, self.selected).width(Some(width));
        if let Some(label) = self.label {
            control = control.label(label);
        }
        if let Some(pick) = self.pick {
            control = pick(control);
        }
        control.build(t.k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, both, click, info, inside, mount};

    #[test]
    fn forms_segmented_width_is_the_widest_segment_times_the_count() {
        // Two segments, the widest label 80 wide: each is 80 + 2 × 12 = 104.
        assert_eq!(reserved_width(&[40.0, 80.0], 12.0, 0.0, 0.0), 208.0);
        // The widest of all sets every segment, not just its own.
        assert_eq!(reserved_width(&[80.0, 40.0, 10.0], 12.0, 0.0, 0.0), 312.0);
    }

    #[test]
    fn forms_segmented_width_rounds_each_segment_up_and_adds_groove_and_gaps() {
        // 80.2 + 24 rounds to 105 a segment; three of them, 2 × 2 of groove and 2 × 3 of gaps.
        assert_eq!(reserved_width(&[80.2, 1.0, 1.0], 12.0, 2.0, 3.0), 3.0 * 105.0 + 4.0 + 6.0);
    }

    #[test]
    fn forms_segmented_width_has_no_gaps_for_one_segment_and_survives_nothing() {
        assert_eq!(reserved_width(&[50.0], 10.0, 1.0, 5.0), 72.0);
        assert_eq!(reserved_width(&[], 12.0, 0.0, 0.0), 24.0);
        assert_eq!(reserved_width(&[f32::NAN, 10.0], 12.0, 0.0, 0.0), 2.0 * 34.0);
    }

    fn few(t: Theme<'static>) -> El {
        ReservedSegmented::new(&["Discover", "Turned on · 3"], Some(1)).reserve(&["Discover", "Turned on · 999"]).build(t).key("tabs")
    }

    fn many(t: Theme<'static>) -> El {
        ReservedSegmented::new(&["Discover", "Turned on · 128"], Some(1)).reserve(&["Discover", "Turned on · 999"]).build(t).key("tabs")
    }

    #[test]
    fn forms_segmented_reserved_keeps_its_size_as_the_counts_change() {
        for t in both() {
            let (a, b) = (mount(t, few), mount(t, many));
            assert_eq!(info(&a, "tabs").rect[2], info(&b, "tabs").rect[2]);
            for seg in ["segment0", "segment1"] {
                assert_eq!(inside(&a, "tabs", seg).rect, inside(&b, "tabs", seg).rect, "{seg} stays put");
            }
        }
    }

    #[test]
    fn forms_segmented_reserved_is_wider_than_the_labels_alone() {
        fn plain(t: Theme<'static>) -> El {
            ReservedSegmented::new(&["Discover", "Turned on · 3"], Some(1)).build(t).key("tabs")
        }
        for t in both() {
            let (reserved, bare) = (mount(t, few), mount(t, plain));
            assert!(info(&reserved, "tabs").rect[2] > info(&bare, "tabs").rect[2]);
            let want = ReservedSegmented::new(&["Discover", "Turned on · 3"], Some(1)).reserve(&["Discover", "Turned on · 999"]).width(t);
            assert_eq!(info(&reserved, "tabs").rect[2], want);
        }
    }

    #[test]
    fn forms_segmented_reserved_names_its_segments_and_picks_by_index() {
        fn view(t: Theme<'static>) -> El {
            ReservedSegmented::new(&["Discover", "Turned on · 3"], Some(0))
                .label("Labs")
                .on_pick(|s: &mut Mounted, i: usize, _: &mut Tx| s.log.push(if i == 0 { "discover" } else { "on" }))
                .build(t)
                .key("tabs")
        }
        let mut rt = mount(both()[0], view);
        let tabs = info(&rt, "tabs");
        assert_eq!((tabs.role, tabs.label.as_deref()), ("radiogroup", Some("Labs")));
        assert_eq!(inside(&rt, "tabs", "segment1").label.as_deref(), Some("Turned on · 3"));
        click(&mut rt, "segment1");
        assert_eq!(rt.state.log, ["on"]);
    }
}
