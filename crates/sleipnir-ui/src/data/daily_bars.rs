//! DailyBars: a count per day as vertical bars, today's in the accent (hex's stats dialog).
//!
//! ```ignore
//! DailyBars::new("dictations")
//!     .days(&[4, 0, 9, 12, 7, 0, 3])
//!     .labels(["M", "T", "W", "T", "F", "S", "S"])
//!     .build(t)
//! ```
//!
//! - **Bars**: [`HEIGHT`] points tall (`.height(h)`), [`GAP`] apart, equal widths; each bar's
//!   height is its count against the busiest day ([`bar_height`]), at least [`MIN_BAR`] so any
//!   activity shows. A day with nothing is a hairline stub, so it still reads as an empty day.
//!   The bars grow from a hairline axis in the quiet border.
//! - **Today**: the last day, or `.today(i)` (clamped to the last day), takes the accent
//!   ([`series_color`]`(t, 0)`); the others the [`quiet`] fill. With no days there is no bar and
//!   none lit.
//! - **Labels**: `.labels(..)` puts a [`TextRole::Meta`] label under each day, as the app writes
//!   it (a weekday letter, a date: the library reads no clock). Extra labels are dropped, and a
//!   day without one stays blank, so labels and bars always line up.
//! - **Accessibility**: the whole is ONE image: `role("img")` named by `.label(..)` when the app
//!   gives one, else a summary: "14 days. Busiest: Wed (12)" (`data.chart.days`,
//!   `data.chart.busiest`; the busiest day's label and count, or just its count without labels,
//!   left out when every day is empty). Bars, axis and labels are hidden from the tree.
//!
//! Keyed `<key>` (the image); `<key>-bars`, `<key>-bar-<i>`, `<key>-axis`; `<key>-labels` with
//! `<key>-label-<i>`.

use rune::{El, col, el, row};

use super::charts::{quiet, series_color};
use crate::foundations::{RADIUS, SPACE, TextRole, Theme};

/// The bars' default height.
pub const HEIGHT: f32 = 44.0;
/// Between bars.
pub const GAP: f32 = 3.0;
/// The least a day with any count shows.
pub const MIN_BAR: f32 = 2.0;
/// The bars over their labels.
const LABELS_GAP: f32 = SPACE.xs;

/// `DailyBars::new(key).days(&counts).labels(..).build(t)`.
pub struct DailyBars {
    key: String,
    days: Vec<u32>,
    labels: Vec<String>,
    today: Option<usize>,
    label: Option<String>,
    height: f32,
}

impl DailyBars {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), days: Vec::new(), labels: Vec::new(), today: None, label: None, height: HEIGHT }
    }

    /// The count of each day, oldest first.
    pub fn days(mut self, counts: &[u32]) -> Self {
        self.days = counts.to_vec();
        self
    }

    /// A label under each day, as the app writes it.
    pub fn labels<I: IntoIterator<Item = T>, T: Into<String>>(mut self, labels: I) -> Self {
        self.labels = labels.into_iter().map(Into::into).collect();
        self
    }

    /// The day lit in the accent (default the last; past the last counts as the last).
    pub fn today(mut self, i: usize) -> Self {
        self.today = Some(i);
        self
    }

    /// What assistive technology reads for the whole chart, instead of the summary.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The bars' height (default [`HEIGHT`]; a size that is not a positive number counts as the
    /// default, a tiny one as [`MIN_BAR`]).
    pub fn height(mut self, h: f32) -> Self {
        self.height = if h.is_finite() && h > 0.0 { h.max(MIN_BAR) } else { HEIGHT };
        self
    }

    /// The bar lit in the accent: `.today(i)` clamped to the last day, else the last; none when
    /// there are no days.
    fn lit(&self) -> Option<usize> {
        let last = self.days.len().checked_sub(1)?;
        Some(self.today.map_or(last, |i| i.min(last)))
    }

    /// The summary assistive technology reads when the app gave no label.
    fn summary(&self) -> String {
        let busiest = busiest(&self.days).map(|i| {
            let count = self.days[i].to_string();
            match self.labels.get(i) {
                Some(label) => format!("{label} ({count})"),
                None => count,
            }
        });
        summary(self.days.len(), busiest)
    }

    pub fn build(self, t: Theme) -> El {
        let name = self.label.clone().unwrap_or_else(|| self.summary());
        let mut root = col().key(self.key.clone()).role("img").label(name).w_full().gap(LABELS_GAP);
        root = root.child(bars(t, &self.key, &self.days, self.lit(), self.height, GAP));
        if !self.labels.is_empty() {
            let mut line = row().key(format!("{}-labels", self.key)).w_full().gap(GAP).a11y_hidden();
            for i in 0..self.days.len() {
                let text = self.labels.get(i).cloned().unwrap_or_default();
                line = line.child(row().w(0.0).grow(1.0).min_w(0.0).justify_center().child(
                    t.typeset(TextRole::Meta, text).key(format!("{}-label-{i}", self.key)).font(t.tabular(t.font(TextRole::Meta))).single_line(),
                ));
            }
            root = root.child(line);
        }
        root
    }
}

/// The bars of `counts` on their axis: `lit` in the accent, the rest quiet, `height` tall with
/// `gap` between. Keyed `<key>-bars`, `<key>-bar-<i>`, `<key>-axis`; all hidden from assistive
/// technology (the caller's image names them).
pub(crate) fn bars(t: Theme, key: &str, counts: &[u32], lit: Option<usize>, height: f32, gap: f32) -> El {
    let peak = counts.iter().copied().max().unwrap_or(0);
    let mut line = row().key(format!("{key}-bars")).w_full().h(height).gap(gap).items_end().a11y_hidden();
    for (i, &count) in counts.iter().enumerate() {
        line = line.child(
            el().key(format!("{key}-bar-{i}"))
                .grow(1.0)
                .shrink()
                .h(bar_height(count, peak, height, t.hair))
                .radius(RADIUS.xs)
                .fill(if lit == Some(i) { series_color(t, 0) } else { quiet(t) })
                .a11y_hidden(),
        );
    }
    col().w_full().a11y_hidden().child(line).child(el().key(format!("{key}-axis")).w_full().h(t.hair).fill(t.border_muted()).a11y_hidden())
}

/// A bar's height: `count` against `peak` over `height`, at least [`MIN_BAR`]; a hairline stub
/// (`hair`) for none; a count past the peak is the peak.
pub fn bar_height(count: u32, peak: u32, height: f32, hair: f32) -> f32 {
    if count == 0 || peak == 0 {
        return hair;
    }
    (count.min(peak) as f32 / peak as f32 * height).max(MIN_BAR)
}

/// The first of the busiest days (not an all-empty set).
pub(crate) fn busiest(counts: &[u32]) -> Option<usize> {
    let peak = counts.iter().copied().max().filter(|&p| p > 0)?;
    counts.iter().position(|&c| c == peak)
}

/// "14 days. Busiest: Wed (12)": what a chart of `days` days says to assistive technology.
pub(crate) fn summary(days: usize, busiest: Option<String>) -> String {
    let days = sleipnir_i18n::t!("data.chart.days", count = days);
    match busiest {
        Some(label) => format!("{days}. {}", sleipnir_i18n::t!("data.chart.busiest", label = label)),
        None => days.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info, mount};

    const WEEK: [u32; 7] = [4, 0, 9, 12, 7, 0, 3];

    fn plain(t: Theme<'static>) -> El {
        DailyBars::new("d").days(&WEEK).build(t).w(280.0)
    }

    fn labelled(t: Theme<'static>) -> El {
        DailyBars::new("d").days(&WEEK).labels(["M", "T", "W", "T", "F", "S"]).build(t).w(280.0)
    }

    fn named(t: Theme<'static>) -> El {
        DailyBars::new("d").days(&WEEK).label("Dictations per day").build(t).w(280.0)
    }

    fn third(t: Theme<'static>) -> El {
        DailyBars::new("d").days(&WEEK).today(2).build(t).w(280.0)
    }

    fn past_the_end(t: Theme<'static>) -> El {
        DailyBars::new("d").days(&WEEK).today(99).build(t).w(280.0)
    }

    fn none(t: Theme<'static>) -> El {
        DailyBars::new("d").today(3).build(t).w(280.0)
    }

    fn quiet_week(t: Theme<'static>) -> El {
        DailyBars::new("d").days(&[0, 0, 0]).build(t).w(280.0)
    }

    fn tall(t: Theme<'static>) -> El {
        DailyBars::new("d").days(&WEEK).height(80.0).build(t).w(280.0)
    }

    fn fill(rt: &rune::Runtime<crate::elements::testing::Mounted>, i: usize) -> rune::Color {
        info(rt, &format!("d-bar-{i}")).fill
    }

    #[test]
    fn data_daily_bars_the_whole_is_one_image_with_a_summary_and_hidden_parts() {
        let rt = mount(both()[0], plain);
        let img = a11y(&rt, "d").unwrap_or_default();
        assert_eq!(img["role"], "image", "{img}");
        assert_eq!(img["name"], "7 days. Busiest: 12", "{img}");
        for hidden in ["d-bars", "d-bar-0", "d-bar-3", "d-axis"] {
            assert!(a11y(&rt, hidden).is_none(), "{hidden} is out of the tree");
        }
    }

    #[test]
    fn data_daily_bars_the_summary_names_the_busiest_day_by_its_label() {
        let rt = mount(both()[0], labelled);
        assert_eq!(a11y(&rt, "d").unwrap_or_default()["name"], "7 days. Busiest: T (12)", "12 is the fourth day, labelled T");
    }

    #[test]
    fn data_daily_bars_an_app_label_replaces_the_summary() {
        let rt = mount(both()[0], named);
        assert_eq!(a11y(&rt, "d").unwrap_or_default()["name"], "Dictations per day");
    }

    #[test]
    fn data_daily_bars_today_is_the_last_bar_in_the_accent_and_the_rest_quiet() {
        for t in both() {
            let rt = mount(t, plain);
            assert_eq!(fill(&rt, 6), series_color(t, 0), "the last is the accent");
            for i in 0..6 {
                assert_eq!(fill(&rt, i), quiet(t), "day {i} is quiet");
            }
            assert_ne!(series_color(t, 0), quiet(t));
            let rt = mount(t, third);
            assert_eq!((fill(&rt, 2), fill(&rt, 6)), (series_color(t, 0), quiet(t)), ".today(2) lights the third");
        }
    }

    #[test]
    fn data_daily_bars_today_past_the_end_is_the_last_day() {
        let t = both()[1];
        let rt = mount(t, past_the_end);
        assert_eq!(fill(&rt, 6), series_color(t, 0));
        assert_eq!(fill(&rt, 5), quiet(t));
    }

    #[test]
    fn data_daily_bars_default_height_44_gap_3_and_heights_follow_the_counts() {
        for t in both() {
            let rt = mount(t, plain);
            assert_eq!(info(&rt, "d-bars").rect[3], 44.0);
            let (b0, b1) = (info(&rt, "d-bar-0").rect, info(&rt, "d-bar-1").rect);
            assert!((b1[0] - (b0[0] + b0[2]) - GAP).abs() < 0.01, "3 pt between bars: {b0:?} {b1:?}");
            assert_eq!(info(&rt, "d-bar-3").rect[3], 44.0, "the busiest day fills the height");
            assert_eq!(info(&rt, "d-bar-2").rect[3], 44.0 * 9.0 / 12.0);
            assert_eq!(info(&rt, "d-bar-1").rect[3], t.hair, "a zero day is a hairline stub");
            assert!(info(&rt, "d-bar-1").rect[3] < info(&rt, "d-bar-0").rect[3]);
            let bottoms: Vec<f32> = (0..7).map(|i| info(&rt, &format!("d-bar-{i}")).rect).map(|r| r[1] + r[3]).collect();
            assert!(bottoms.iter().all(|b| (b - bottoms[0]).abs() < 0.01), "all stand on the axis: {bottoms:?}");
        }
        let rt = mount(both()[0], tall);
        assert_eq!(info(&rt, "d-bars").rect[3], 80.0, "height overrides");
    }

    #[test]
    fn data_daily_bars_the_height_table() {
        let (hair, h) = (0.5, 44.0);
        assert_eq!(bar_height(0, 12, h, hair), hair, "none is a hairline");
        assert_eq!(bar_height(0, 0, h, hair), hair, "an all-empty set too");
        assert_eq!(bar_height(12, 12, h, hair), h, "the peak is full");
        assert_eq!(bar_height(6, 12, h, hair), 22.0);
        assert_eq!(bar_height(1, 1000, h, hair), MIN_BAR, "any activity shows");
        assert_eq!(bar_height(40, 12, h, hair), h, "past the peak clamps to full");
    }

    #[test]
    fn data_daily_bars_labels_sit_under_their_bars() {
        let rt = mount(both()[0], labelled);
        for i in 0..6 {
            let (bar, label) = (info(&rt, &format!("d-bar-{i}")).rect, info(&rt, &format!("d-label-{i}")));
            let centre = |r: [f32; 4]| r[0] + r[2] / 2.0;
            assert!((centre(bar) - centre(label.rect)).abs() < 1.0, "label {i} is centred under its bar: {bar:?} {:?}", label.rect);
            assert!(label.rect[1] >= info(&rt, "d-axis").rect[1], "under the axis");
            assert!(a11y(&rt, &format!("d-label-{i}")).is_none(), "labels are hidden");
        }
        assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("d-labels")));
        assert_eq!(info(&rt, "d-label-6").text.unwrap_or_default(), "", "a day with no label stays blank");
    }

    #[test]
    fn data_daily_bars_no_days_is_an_empty_image_and_nothing_lit() {
        let rt = mount(both()[0], none);
        let img = a11y(&rt, "d").unwrap_or_default();
        assert_eq!((img["role"].as_str(), img["name"].as_str()), (Some("image"), Some("0 days")), "{img}");
        assert!(rt.elements().iter().all(|e| !e.key.as_deref().is_some_and(|k| k.starts_with("d-bar-"))));
    }

    #[test]
    fn data_daily_bars_a_quiet_week_has_stubs_and_no_busiest() {
        let t = both()[0];
        let rt = mount(t, quiet_week);
        assert_eq!(a11y(&rt, "d").unwrap_or_default()["name"], "3 days");
        assert_eq!(info(&rt, "d-bar-0").rect[3], t.hair);
        assert_eq!(fill(&rt, 2), series_color(t, 0), "today is lit even when it is empty");
    }

    #[test]
    fn data_daily_bars_the_height_clamps() {
        assert_eq!(DailyBars::new("x").height(f32::NAN).height, HEIGHT);
        assert_eq!(DailyBars::new("x").height(-5.0).height, HEIGHT);
        assert_eq!(DailyBars::new("x").height(0.1).height, MIN_BAR);
        assert_eq!(busiest(&[3, 9, 9, 1]), Some(1), "the first of the busiest");
        assert_eq!(busiest(&[0, 0]), None);
    }
}
