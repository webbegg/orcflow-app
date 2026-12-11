//! Charts.
//!
//! rune-kit's line and bar charts on our tokens (a line chart of two series with its hover
//! readout on one index, an upright bar chart and one on its side), DailyBars over two weeks
//! with today in the accent, a Heatmap of a year, and HourStrip over a day. Every number is
//! fixed or comes from a small formula, so the page draws the same on every run; nothing
//! reads a clock. The charts hover as the kit's do when the app keeps the hover; the gallery
//! shows one index hovered and keeps none.

use rune::{Cx, El};
use sleipnir_shell::App;
use sleipnir_ui::data::charts::{bar_chart, line_chart};
use sleipnir_ui::data::daily_bars::DailyBars;
use sleipnir_ui::data::heatmap::{self, Heatmap, HourStrip};
use sleipnir_ui::foundations::Theme;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section, tiles};

/// A line or bar chart's width.
const CHART_W: f32 = 420.0;
/// The bars of the daily chart.
const DAILY_W: f32 = 420.0;

/// Two weeks of counts, the last day being today.
const DAILY: [u32; 14] = [3, 8, 12, 0, 5, 9, 14, 6, 0, 2, 11, 7, 4, 10];
/// What each of those days is called.
const DAILY_LABELS: [&str; 14] = ["M", "T", "W", "T", "F", "S", "S", "M", "T", "W", "T", "F", "S", "S"];
/// The days of a week, for the line chart.
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
/// The index the line chart shows hovered.
const HOVERED: usize = 3;
/// What the busiest hours of a day look like: a count for each hour from midnight.
const HOURS: [u32; 24] = [0, 0, 0, 0, 0, 1, 3, 8, 14, 20, 17, 9, 5, 6, 12, 18, 11, 7, 4, 2, 1, 0, 0, 0];
/// Days in the heatmap's year, and its first day's weekday (ISO: Thursday is 4).
const YEAR_DAYS: u32 = 365;
const YEAR_FIRST_WEEKDAY: u8 = 4;

/// A year of counts from a formula: quieter at the weekend, a day off now and then, a busy
/// stretch each month.
fn year() -> Vec<u32> {
    (0..YEAR_DAYS)
        .map(|i| {
            let weekday = (i + u32::from(YEAR_FIRST_WEEKDAY) - 1) % 7;
            let base = (i * 7 + (i / 30) * 5) % 11 + if i % 30 < 6 { 6 } else { 0 };
            match () {
                _ if (i * 13) % 9 == 0 => 0,
                _ if weekday >= 5 => base / 3,
                _ => base,
            }
        })
        .collect()
}

fn line(t: Theme) -> El {
    line_chart(t, "charts-line")
        .label("CPU and memory over a week")
        .labels(WEEKDAYS)
        .series("CPU", [12.0, 30.0, 22.0, 41.0, 35.0, 18.0, 14.0])
        .series("Memory", [40.0, 42.0, 45.0, 44.0, 50.0, 47.0, 46.0])
        .format(|v| format!("{v:.0}%"))
        .range(0.0, 100.0)
        .hovered(Some(HOVERED))
        .build(t.k)
        .w(CHART_W)
}

fn languages() -> [(&'static str, f32); 5] {
    [("Rust", 412.0), ("TypeScript", 180.0), ("Markdown", 64.0), ("JSON", 41.0), ("TOML", 12.0)]
}

fn upright(t: Theme) -> El {
    bar_chart(t, "charts-bars").label("Files by language").bars(languages()).build(t.k).w(CHART_W)
}

fn on_their_side(t: Theme) -> El {
    bar_chart(t, "charts-rows").label("Files by language, in rows").bars(languages()).horizontal().build(t.k).w(CHART_W)
}

fn daily(t: Theme) -> El {
    DailyBars::new("charts-daily").days(&DAILY).labels(DAILY_LABELS).build(t).w(DAILY_W)
}

fn yearly(t: Theme) -> El {
    Heatmap::new("charts-year").days(&year()).first_weekday(YEAR_FIRST_WEEKDAY).build(t)
}

fn hourly(t: Theme) -> El {
    HourStrip::new("charts-hours").hours(&HOURS).build(t).w(heatmap::WIDTH)
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "charts",
        "Charts",
        "Line and bar charts, bars a day, and a year at a glance.",
        vec![
            section(t, "section-line", "Line chart", line(t)),
            section(t, "section-bars", "Bar charts", tiles("charts-bar-tiles", vec![upright(t), on_their_side(t)])),
            section(t, "section-daily", "Daily bars", daily(t)),
            section(t, "section-year", "Heatmap", yearly(t)),
            section(t, "section-hours", "Hour strip", hourly(t)),
        ],
    )
}
