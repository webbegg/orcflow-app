//! Heatmap: a year of day counts in week columns, and HourStrip: a day's 24 hours (hex's stats
//! dialog).
//!
//! ```ignore
//! Heatmap::new("year").days(&counts).first_weekday(4).build(t)   // 1 Jan 2026 was a Thursday
//! HourStrip::new("hours").hours(&by_hour).build(t)
//! ```
//!
//! Counts come in as numbers the app has counted; nothing here reads a clock.
//!
//! # Heatmap
//!
//! - **Grid**: [`WEEKS`] week columns (53) of [`WEEKDAYS`] (7) cells, Monday at the top, each
//!   cell [`CELL`] points square ([`GAP`] apart), [`WIDTH`] across. `.days(&[u32])` is the count
//!   of each day, oldest first, and `.first_weekday(n)` the first day's weekday (ISO: Monday 1 to
//!   Sunday 7, clamped; default Monday), which sets how far down its column the first day sits.
//!   Cells before the first day and after the last are blank. More days than the grid holds drop
//!   the oldest whole weeks ([`grid`]).
//! - **Levels**: each day takes one of four intensities against the busiest day ([`level`]: a
//!   quarter, a half, three quarters, and more), drawn as [`LEVELS`] of the accent
//!   (`.25 .45 .7 1`); a day with nothing is an empty cell on `layer_03`.
//! - **Legend**: under the grid, at its end: "Less", the five swatches (empty and the four
//!   levels), "More" (`data.chart.less`, `data.chart.more`).
//! - **Accessibility**: ONE image: `role("img")` named by `.label(..)` or a summary, "365 days.
//!   Busiest: 12" (`data.chart.days`, `data.chart.busiest`; left out when every day is empty).
//!   Cells and legend are hidden from the tree.
//!
//! Keyed `<key>` (the image); `<key>-weeks` with `<key>-week-<w>`, `<key>-day-<i>` for day `i`
//! of `.days(..)` and `<key>-void-<n>` for blank cells; `<key>-legend` with `<key>-less`,
//! `<key>-more` and `<key>-swatch-<level>`.
//!
//! # HourStrip
//!
//! 24 bars, one per hour, [`HOUR_HEIGHT`] points tall, [`HOUR_GAP`] apart, against the busiest
//! hour, the busiest (the first, on a tie) in the accent, the rest quiet, an hour with nothing a
//! hairline stub (the same bars as [`DailyBars`](super::daily_bars::DailyBars)). One image named
//! by `.label(..)` or "By hour. Busiest: 14:00" (`data.chart.hours`, `data.chart.busiest`; an
//! hour as the 24-hour clock writes it, left out when every hour is empty). Keyed `<key>` with
//! `<key>-bars`, `<key>-bar-<h>` and `<key>-axis`.

use rune::{Color, El, col, el, row};

use super::charts::series_color;
use super::daily_bars::{bars, busiest, summary};
use crate::foundations::{RADIUS, SPACE, TextRole, Theme};

/// A heatmap cell's side.
pub const CELL: f32 = 5.5;
/// Between cells, across and down.
pub const GAP: f32 = 2.0;
/// Week columns: a year and a bit, the current week last.
pub const WEEKS: usize = 53;
/// Cells in a column.
pub const WEEKDAYS: usize = 7;
/// The accent's strength at each of the four levels.
pub const LEVELS: [f32; 4] = [0.25, 0.45, 0.7, 1.0];
/// The grid's width: 53 cells and 52 gaps.
pub const WIDTH: f32 = WEEKS as f32 * CELL + (WEEKS - 1) as f32 * GAP;
/// The hour strip's height and the gap between hours.
pub const HOUR_HEIGHT: f32 = 30.0;
pub const HOUR_GAP: f32 = 3.0;
/// Hours in a day.
pub const HOURS: usize = 24;
/// The grid over its legend.
const LEGEND_GAP: f32 = SPACE.sm;
/// Between the legend's words and swatches.
const LEGEND_ITEM_GAP: f32 = SPACE.xs;
/// The hour strip's bars over its axis.
const STRIP_GAP: f32 = SPACE.xs;
/// Cells in the grid.
const CELLS: usize = WEEKS * WEEKDAYS;

/// The intensity of a day: 0 for a day with nothing, else 1 to 4 by its share of `peak`
/// (up to a quarter, a half, three quarters, more). A count past the peak is 4.
pub fn level(count: u32, peak: u32) -> u8 {
    if count == 0 || peak == 0 {
        return 0;
    }
    // Integer shares: `count/peak <= 1/4` is `4 * count <= peak`.
    let (c, p) = (u64::from(count), u64::from(peak));
    match () {
        _ if c * 4 <= p => 1,
        _ if c * 2 <= p => 2,
        _ if c * 4 <= p * 3 => 3,
        _ => 4,
    }
}

/// How `len` days starting on `first_weekday` (1 to 7, clamped) sit in the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    /// Days dropped from the start, when there are more than the grid holds.
    pub skip: usize,
    /// How far down its column the first day shown sits (0 is Monday's row).
    pub offset: usize,
}

/// Where `len` days go: the first on `first_weekday` unless the grid is too short, when whole
/// oldest weeks drop (and the first day left starts a column).
pub fn grid(len: usize, first_weekday: u8) -> Grid {
    let weekday = usize::from(first_weekday.clamp(1, 7)) - 1;
    let dropped_weeks = (weekday + len).saturating_sub(CELLS).div_ceil(WEEKDAYS);
    let skip = (dropped_weeks * WEEKDAYS).saturating_sub(weekday);
    Grid { skip, offset: weekday + skip - dropped_weeks * WEEKDAYS }
}

/// The fill of a cell at `level`: empty on `layer_03`, else the accent at that level's strength.
pub fn level_fill(t: Theme, level: u8) -> Color {
    match usize::from(level).checked_sub(1).and_then(|i| LEVELS.get(i)) {
        None => t.k.c.layer_03,
        Some(&strength) => {
            let accent = series_color(t, 0);
            accent.alpha(accent.a * strength)
        }
    }
}

/// `Heatmap::new(key).days(&counts).first_weekday(1).build(t)`.
pub struct Heatmap {
    key: String,
    days: Vec<u32>,
    first_weekday: u8,
    label: Option<String>,
}

impl Heatmap {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), days: Vec::new(), first_weekday: 1, label: None }
    }

    /// The count of each day, oldest first.
    pub fn days(mut self, counts: &[u32]) -> Self {
        self.days = counts.to_vec();
        self
    }

    /// The first day's weekday, ISO: Monday 1 to Sunday 7 (clamped; default Monday).
    pub fn first_weekday(mut self, weekday: u8) -> Self {
        self.first_weekday = weekday.clamp(1, 7);
        self
    }

    /// What assistive technology reads for the whole chart, instead of the summary.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn build(self, t: Theme) -> El {
        let Grid { skip, offset } = grid(self.days.len(), self.first_weekday);
        let shown = &self.days[skip.min(self.days.len())..];
        let peak = shown.iter().copied().max().unwrap_or(0);
        let name = self.label.clone().unwrap_or_else(|| summary(shown.len(), busiest(shown).map(|i| shown[i].to_string())));
        let mut weeks = row().key(format!("{}-weeks", self.key)).gap(GAP).a11y_hidden();
        for w in 0..WEEKS {
            let mut column = col().key(format!("{}-week-{w}", self.key)).gap(GAP);
            for d in 0..WEEKDAYS {
                let at = w * WEEKDAYS + d;
                let cell = el().w(CELL).h(CELL).radius(RADIUS.xs).a11y_hidden();
                column = column.child(match at.checked_sub(offset).filter(|&n| n < shown.len()) {
                    Some(n) => cell.key(format!("{}-day-{}", self.key, skip + n)).fill(level_fill(t, level(shown[n], peak))),
                    None => cell.key(format!("{}-void-{at}", self.key)),
                });
            }
            weeks = weeks.child(column);
        }
        col().key(self.key.clone()).role("img").label(name).w(WIDTH).gap(LEGEND_GAP).child(weeks).child(legend(t, &self.key))
    }
}

/// "Less ▢▢▢▢▢ More", at the grid's end.
fn legend(t: Theme, key: &str) -> El {
    let word = |id: &str, s: &str| t.typeset(TextRole::Meta, s.to_owned()).key(format!("{key}-{id}")).single_line().a11y_hidden();
    let line = row()
        .key(format!("{key}-legend"))
        .w_full()
        .justify_end()
        .center_y()
        .gap(LEGEND_ITEM_GAP)
        .a11y_hidden()
        .child(word("less", sleipnir_i18n::t!("data.chart.less")));
    let mut swatches = row().gap(GAP).a11y_hidden();
    for level in 0..=LEVELS.len() as u8 {
        swatches =
            swatches.child(el().key(format!("{key}-swatch-{level}")).w(CELL).h(CELL).radius(RADIUS.xs).fill(level_fill(t, level)).a11y_hidden());
    }
    line.child(swatches).child(word("more", sleipnir_i18n::t!("data.chart.more")))
}

/// `HourStrip::new(key).hours(&by_hour).build(t)`.
pub struct HourStrip {
    key: String,
    hours: [u32; HOURS],
    label: Option<String>,
}

impl HourStrip {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), hours: [0; HOURS], label: None }
    }

    /// The count of each hour of the day, midnight first.
    pub fn hours(mut self, counts: &[u32; HOURS]) -> Self {
        self.hours = *counts;
        self
    }

    /// What assistive technology reads for the whole chart, instead of the summary.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn build(self, t: Theme) -> El {
        let lit = busiest(&self.hours);
        let name = self.label.clone().unwrap_or_else(|| match lit {
            Some(h) => {
                format!("{}. {}", sleipnir_i18n::t!("data.chart.hours"), sleipnir_i18n::t!("data.chart.busiest", label = format!("{h:02}:00")))
            }
            None => sleipnir_i18n::t!("data.chart.hours").to_owned(),
        });
        col().key(self.key.clone()).role("img").label(name).w_full().gap(STRIP_GAP).child(bars(t, &self.key, &self.hours, lit, HOUR_HEIGHT, HOUR_GAP))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, info, mount};
    use rune::Runtime;

    /// A year's days: 0 on every seventh, else the day's number mod 12.
    fn year() -> Vec<u32> {
        (0..365u32).map(|i| if i % 7 == 0 { 0 } else { i % 12 }).collect()
    }

    fn full(t: Theme<'static>) -> El {
        Heatmap::new("h").days(&year()).build(t)
    }

    fn thursday(t: Theme<'static>) -> El {
        Heatmap::new("h").days(&[1, 2, 3]).first_weekday(4).build(t)
    }

    fn levels(t: Theme<'static>) -> El {
        Heatmap::new("h").days(&[0, 4, 8, 12, 13, 16]).build(t)
    }

    fn named(t: Theme<'static>) -> El {
        Heatmap::new("h").days(&[1]).label("Dictations").build(t)
    }

    fn none(t: Theme<'static>) -> El {
        Heatmap::new("h").build(t)
    }

    fn quiet_year(t: Theme<'static>) -> El {
        Heatmap::new("h").days(&[0, 0]).build(t)
    }

    fn sunday_zero(t: Theme<'static>) -> El {
        Heatmap::new("h").days(&[5]).first_weekday(0).build(t)
    }

    fn weekday_nine(t: Theme<'static>) -> El {
        Heatmap::new("h").days(&[5]).first_weekday(9).build(t)
    }

    fn two_years(t: Theme<'static>) -> El {
        Heatmap::new("h").days(&vec![3; 800]).build(t)
    }

    fn cell(rt: &Runtime<Mounted>, key: &str) -> [f32; 4] {
        info(rt, key).rect
    }

    const BUSY: [u32; HOURS] = [0, 0, 0, 0, 0, 1, 3, 8, 14, 20, 17, 9, 5, 6, 12, 18, 11, 7, 4, 2, 1, 0, 0, 0];

    fn hours(t: Theme<'static>) -> El {
        HourStrip::new("o").hours(&BUSY).build(t).w(300.0)
    }

    fn hours_named(t: Theme<'static>) -> El {
        HourStrip::new("o").hours(&BUSY).label("Dictations by hour").build(t).w(300.0)
    }

    fn hours_quiet(t: Theme<'static>) -> El {
        HourStrip::new("o").build(t).w(300.0)
    }

    #[test]
    fn data_heatmap_level_table() {
        // (count, peak, level)
        let table = [
            (0, 10, 0),
            (5, 0, 0),
            (0, 0, 0),
            (1, 10, 1),
            (25, 100, 1),
            (26, 100, 2),
            (50, 100, 2),
            (51, 100, 3),
            (75, 100, 3),
            (76, 100, 4),
            (100, 100, 4),
            (500, 100, 4),
            (u32::MAX, u32::MAX, 4),
        ];
        for (count, peak, want) in table {
            assert_eq!(level(count, peak), want, "{count} of {peak}");
        }
    }

    #[test]
    fn data_heatmap_grid_table() {
        // (len, first weekday, skip, offset)
        let table = [
            (0, 1, 0, 0),
            (0, 4, 0, 3),
            (365, 1, 0, 0),
            (365, 4, 0, 3),
            (371, 1, 0, 0),
            (371, 2, 6, 0),
            (372, 1, 7, 0),
            (371, 4, 4, 0),
            (800, 1, 434, 0),
            (3, 0, 0, 0),
            (3, 9, 0, 6),
        ];
        for (len, weekday, skip, offset) in table {
            let g = grid(len, weekday);
            assert_eq!((g.skip, g.offset), (skip, offset), "{len} days from weekday {weekday}");
            let shown = len - g.skip;
            assert!(g.offset + shown <= CELLS, "{len} days from {weekday} fit: {g:?}");
        }
    }

    #[test]
    fn data_heatmap_the_grid_is_53_weeks_of_5_5_pt_cells_2_apart() {
        assert_eq!(WIDTH, 395.5);
        let rt = mount(both()[0], full);
        let (a, b) = (cell(&rt, "h-day-1"), cell(&rt, "h-day-2"));
        assert_eq!((a[2], a[3]), (CELL, CELL));
        assert!((b[1] - a[1] - (CELL + GAP)).abs() < 0.01, "a day down is a cell and a gap: {a:?} {b:?}");
        let (w0, w52) = (cell(&rt, "h-week-0"), cell(&rt, "h-week-52"));
        assert!((w52[0] - w0[0] - 52.0 * (CELL + GAP)).abs() < 0.01, "52 columns on");
        assert_eq!(cell(&rt, "h-weeks")[2], WIDTH, "the grid is {WIDTH} across");
        assert_eq!(cell(&rt, "h")[2], WIDTH);
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("h-week-53")), "no 54th week");
        let cells = rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("h-day-") || k.starts_with("h-void-"))).count();
        assert_eq!(cells, 371, "53 × 7");
    }

    #[test]
    fn data_heatmap_the_first_day_sits_on_its_weekday() {
        let rt = mount(both()[0], thursday);
        let (top, first, second) = (cell(&rt, "h-week-0")[1], cell(&rt, "h-day-0"), cell(&rt, "h-day-1"));
        assert!((first[1] - top - 3.0 * (CELL + GAP)).abs() < 0.01, "Thursday is the fourth row: {first:?} from {top}");
        assert!((second[1] - first[1] - (CELL + GAP)).abs() < 0.01);
        let void = info(&rt, "h-void-0");
        assert_eq!(void.fill, rune::Color::TRANSPARENT, "a cell before the first day is blank");
        assert!(
            rt.elements().iter().any(|e| e.key.as_deref() == Some("h-void-6")),
            "and so is the one after the last: the third day is the sixth cell"
        );
    }

    #[test]
    fn data_heatmap_levels_are_the_accent_at_four_strengths_and_empty_is_a_layer() {
        for t in both() {
            let rt = mount(t, levels);
            let fill = |i: usize| info(&rt, &format!("h-day-{i}")).fill;
            assert_eq!(fill(0), t.k.c.layer_03, "none is an empty cell on a layer token");
            let accent = series_color(t, 0);
            for (i, strength) in [(1, 0.25), (2, 0.45), (3, 0.7), (4, 1.0), (5, 1.0)] {
                let want = accent.alpha(accent.a * strength);
                assert_eq!(fill(i), want, "day {i} at {strength}");
            }
        }
    }

    #[test]
    fn data_heatmap_the_legend_reads_less_to_more_in_five_swatches() {
        for t in both() {
            let rt = mount(t, full);
            assert_eq!(info(&rt, "h-less").text.as_deref(), Some("Less"));
            assert_eq!(info(&rt, "h-more").text.as_deref(), Some("More"));
            let (less, more) = (cell(&rt, "h-less"), cell(&rt, "h-more"));
            let swatches: Vec<_> = (0..5).map(|l| info(&rt, &format!("h-swatch-{l}"))).collect();
            assert!(less[0] + less[2] <= swatches[0].rect[0] && swatches[4].rect[0] + CELL <= more[0] + 0.01, "Less, the swatches, More");
            for (l, s) in swatches.iter().enumerate() {
                assert_eq!(s.fill, level_fill(t, l as u8));
            }
            let legend = cell(&rt, "h-legend");
            assert!((legend[0] + legend[2] - (cell(&rt, "h")[0] + WIDTH)).abs() < 0.01, "at the grid's end");
            assert!(legend[1] >= cell(&rt, "h-weeks")[1] + cell(&rt, "h-weeks")[3], "under the grid");
        }
    }

    #[test]
    fn data_heatmap_the_whole_is_one_labelled_image() {
        let rt = mount(both()[0], full);
        let img = a11y(&rt, "h").unwrap_or_default();
        assert_eq!((img["role"].as_str(), img["name"].as_str()), (Some("image"), Some("365 days. Busiest: 11")), "{img}");
        for hidden in ["h-weeks", "h-week-3", "h-day-1", "h-void-1", "h-legend", "h-less", "h-more", "h-swatch-2"] {
            assert!(a11y(&rt, hidden).is_none(), "{hidden} is out of the tree");
        }
        let rt = mount(both()[0], named);
        assert_eq!(a11y(&rt, "h").unwrap_or_default()["name"], "Dictations", "the app's label wins");
    }

    #[test]
    fn data_heatmap_no_days_is_a_blank_grid_and_a_quiet_year_has_no_busiest() {
        let rt = mount(both()[0], none);
        assert_eq!(a11y(&rt, "h").unwrap_or_default()["name"], "0 days");
        assert!(rt.elements().iter().all(|e| !e.key.as_deref().is_some_and(|k| k.starts_with("h-day-"))), "no day cells");
        assert_eq!(rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("h-void-"))).count(), 371);
        let t = both()[1];
        let rt = mount(t, quiet_year);
        assert_eq!(a11y(&rt, "h").unwrap_or_default()["name"], "2 days");
        assert_eq!(info(&rt, "h-day-1").fill, t.k.c.layer_03);
    }

    #[test]
    fn data_heatmap_a_weekday_out_of_range_clamps() {
        let top = |view: fn(Theme<'static>) -> El| {
            let rt = mount(both()[0], view);
            cell(&rt, "h-day-0")[1] - cell(&rt, "h-week-0")[1]
        };
        assert_eq!(top(sunday_zero), 0.0, "0 counts as Monday");
        assert!((top(weekday_nine) - 6.0 * (CELL + GAP)).abs() < 0.01, "9 counts as Sunday");
    }

    #[test]
    fn data_heatmap_more_days_than_the_grid_holds_drop_the_oldest_weeks() {
        let rt = mount(both()[0], two_years);
        let cells = rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("h-day-") || k.starts_with("h-void-"))).count();
        assert_eq!(cells, 371, "still 53 × 7");
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("h-day-0")), "the first days are gone");
        info(&rt, "h-day-799");
        assert_eq!(cell(&rt, "h-day-434")[1], cell(&rt, "h-week-0")[1], "the first day left tops the first column");
    }

    #[test]
    fn data_hour_strip_24_bars_30_pt_tall_3_apart_the_busiest_in_the_accent() {
        for t in both() {
            let rt = mount(t, hours);
            assert_eq!(info(&rt, "o-bars").rect[3], 30.0);
            let (b8, b9) = (cell(&rt, "o-bar-8"), cell(&rt, "o-bar-9"));
            assert!((b9[0] - (b8[0] + b8[2]) - HOUR_GAP).abs() < 0.01, "3 pt apart");
            assert_eq!(b9[3], 30.0, "the busiest hour is full height");
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("o-bar-24")));
            for h in 0..HOURS {
                let want = if h == 9 { series_color(t, 0) } else { super::super::charts::quiet(t) };
                assert_eq!(info(&rt, &format!("o-bar-{h}")).fill, want, "hour {h}");
            }
            assert_eq!(cell(&rt, "o-bar-0")[3], t.hair, "an empty hour is a hairline stub");
        }
    }

    #[test]
    fn data_hour_strip_is_one_labelled_image() {
        let rt = mount(both()[0], hours);
        let img = a11y(&rt, "o").unwrap_or_default();
        assert_eq!((img["role"].as_str(), img["name"].as_str()), (Some("image"), Some("By hour. Busiest: 09:00")), "{img}");
        for hidden in ["o-bars", "o-bar-9", "o-axis"] {
            assert!(a11y(&rt, hidden).is_none(), "{hidden} is out of the tree");
        }
        let rt = mount(both()[0], hours_named);
        assert_eq!(a11y(&rt, "o").unwrap_or_default()["name"], "Dictations by hour");
    }

    #[test]
    fn data_hour_strip_an_empty_day_lights_no_hour() {
        let t = both()[0];
        let rt = mount(t, hours_quiet);
        assert_eq!(a11y(&rt, "o").unwrap_or_default()["name"], "By hour");
        for h in 0..HOURS {
            assert_eq!(info(&rt, &format!("o-bar-{h}")).fill, super::super::charts::quiet(t));
        }
    }
}
