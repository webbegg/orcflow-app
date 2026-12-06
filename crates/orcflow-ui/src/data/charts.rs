//! Line and bar charts: rune-kit's [`LineChart`] and [`BarChart`] on the library's tokens.
//!
//! The kit's charts already are the behaviour (equal x bands that are also the hover targets,
//! gridlines and ticks, a readout and a guide for the hovered index, every band a list item for
//! assistive technology) and read only kit tokens, so they follow the theme. These presets set
//! what is ours and hand back the kit's builder, so everything it has (`.labels`, `.series`,
//! `.bar`, `.horizontal`, `.range`, `.format`, `.hovered`, `.on_hover`, `.label`) works as it
//! does there; build with the theme's kit:
//!
//! ```ignore
//! line_chart(t, "load")
//!     .label("CPU and memory")
//!     .labels(["Mon", "Tue", "Wed"])
//!     .series("CPU", [12.0, 30.0, 22.0])
//!     .series("Memory", [40.0, 42.0, 45.0])
//!     .format(|v| format!("{v:.0}%"))
//!     .hovered(s.hover)
//!     .on_hover(|s: &mut App, i| s.hover = i)
//!     .build(t.k)
//!
//! bar_chart(t, "langs").label("Files by language").bar("Rust", 412.0).bar("Markdown", 64.0).horizontal().build(t.k)
//! ```
//!
//! - **Plot height**: [`plot_height`], [`HEIGHT`] points in a comfortable theme and
//!   [`COMPACT_HEIGHT`] in a compact one; `.height(h)` still overrides it. Lines are
//!   [`LINE_WIDTH`] points wide.
//! - **Colours**: series take the tones in [`SERIES`] in turn (accent, success, warning, danger,
//!   info, then round again), their icon inks: [`series_color`]. That is the kit's own order, so
//!   a chart built without `.series_colored` and a swatch drawn with `series_color(t, i)` agree.
//!   A bar chart's bars are the accent's (`.color(c)` changes it). Colour never says which series
//!   is which alone: the legend names them, and a band reads out its values.
//! - **Accessibility**: as the kit's: the chart is a `group` named by `.label(..)`, its bands a
//!   `list` of `listitem`s keyed `<key>-band-<i>` that say `Tue: CPU 30, Memory 42`; the axes
//!   and marks are hidden. The plot is keyed `<key>-plot`.
//! - **Hover** is the app's state, as in the kit: pass it back with `.hovered(i)` and update it
//!   from `.on_hover(..)`.
//!
//! [`DailyBars`](super::daily_bars::DailyBars), [`Heatmap`](super::heatmap::Heatmap) and
//! [`HourStrip`](super::heatmap::HourStrip) are the library's own small charts and share
//! [`series_color`]'s accent and [`quiet`] fill.

use rune::Color;
use rune_kit::{BarChart, LineChart};

use crate::foundations::{Density, Theme, Tone};

/// The plot's height in a comfortable theme.
pub const HEIGHT: f32 = 160.0;
/// The plot's height in a compact theme.
pub const COMPACT_HEIGHT: f32 = 120.0;
/// A line's width.
pub const LINE_WIDTH: f32 = 2.0;
/// The tones series take, in turn: the kit's order.
pub const SERIES: [Tone; 5] = [Tone::Accent, Tone::Success, Tone::Warning, Tone::Danger, Tone::Info];

/// How tall the plot of a chart in `t` is.
pub fn plot_height(t: Theme) -> f32 {
    match t.density {
        Density::Compact => COMPACT_HEIGHT,
        Density::Comfortable => HEIGHT,
    }
}

/// Series `i`'s colour: the icon ink of the `i`th tone of [`SERIES`], wrapping round.
pub fn series_color(t: Theme, i: usize) -> Color {
    t.tone(SERIES[i % SERIES.len()]).icon
}

/// The quiet fill of a bar that is not the one lit: the faint ink.
pub fn quiet(t: Theme) -> Color {
    t.faint()
}

/// The kit's [`LineChart`] keyed `key`, at the theme's plot height and [`LINE_WIDTH`].
pub fn line_chart(t: Theme, key: impl Into<String>) -> LineChart {
    LineChart::new(key).height(plot_height(t)).line_width(LINE_WIDTH)
}

/// The kit's [`BarChart`] keyed `key`, at the theme's plot height, its bars in the accent.
pub fn bar_chart(t: Theme, key: impl Into<String>) -> BarChart {
    BarChart::new(key).height(plot_height(t)).color(series_color(t, 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info, mount};
    use rune::El;

    fn load(t: Theme<'static>) -> El {
        line_chart(t, "c")
            .label("Load")
            .labels(["Mon", "Tue", "Wed"])
            .series("CPU", [12.0, 30.0, 22.0])
            .series("Memory", [40.0, 42.0, 45.0])
            .build(t.k)
            .w(360.0)
    }

    fn load_compact(t: Theme<'static>) -> El {
        let t = t.density(Density::Compact);
        line_chart(t, "c").labels(["a", "b"]).series("one", [1.0, 2.0]).build(t.k).w(360.0)
    }

    fn load_hovered(t: Theme<'static>) -> El {
        line_chart(t, "c")
            .labels(["Mon", "Tue", "Wed"])
            .series("CPU", [12.0, 30.0, 22.0])
            .hovered(Some(1))
            .on_hover(|_: &mut crate::elements::testing::Mounted, _| {})
            .build(t.k)
            .w(360.0)
    }

    fn langs(t: Theme<'static>) -> El {
        bar_chart(t, "b").label("Files").bar("Rust", 412.0).bar("Markdown", 64.0).build(t.k).w(360.0)
    }

    fn langs_on_their_side(t: Theme<'static>) -> El {
        bar_chart(t, "b").label("Files").bar("Rust", 412.0).bar("Markdown", 64.0).horizontal().build(t.k).w(360.0)
    }

    fn empty(t: Theme<'static>) -> El {
        bar_chart(t, "b").build(t.k).w(360.0)
    }

    fn empty_line(t: Theme<'static>) -> El {
        line_chart(t, "c").build(t.k).w(360.0)
    }

    #[test]
    fn data_charts_series_take_the_tones_in_turn_and_wrap() {
        for t in both() {
            let c = &t.k.c;
            let kit = [c.icon_accent, c.success.icon, c.warning.icon, c.danger.icon, c.info.icon];
            for (i, ink) in kit.into_iter().enumerate() {
                assert_eq!(series_color(t, i), ink, "series {i} is the kit's");
                assert_eq!(series_color(t, i + SERIES.len()), ink, "and wraps round");
            }
            assert_eq!(quiet(t), t.faint());
        }
    }

    #[test]
    fn data_charts_a_line_chart_has_the_preset_height_and_reads_its_bands() {
        for t in both() {
            let rt = mount(t, load);
            assert_eq!(info(&rt, "c-plot").rect[3], HEIGHT, "the comfortable plot height");
            let all = a11y(&rt, "c").unwrap_or_default();
            assert_eq!((all["role"].as_str(), all["name"].as_str()), (Some("group"), Some("Load")), "{all}");
            let band = a11y(&rt, "c-band-1").unwrap_or_default();
            assert_eq!((band["role"].as_str(), band["name"].as_str()), (Some("list-item"), Some("Tue: CPU 30, Memory 42")), "{band}");
            assert!(a11y(&rt, "y-0").is_none(), "the axes are out of the tree");
            info(&rt, "readout");
        }
    }

    #[test]
    fn data_charts_a_compact_theme_has_a_shorter_plot() {
        let rt = mount(both()[0], load_compact);
        assert_eq!(info(&rt, "c-plot").rect[3], COMPACT_HEIGHT);
        assert_eq!(plot_height(both()[0]), HEIGHT);
    }

    #[test]
    fn data_charts_hover_keeps_the_kits_readout() {
        let rt = mount(both()[1], load_hovered);
        let readout = info(&rt, "readout");
        assert!(readout.rect[3] > 0.0, "the readout shows for the hovered band");
        let rest = mount(both()[1], load);
        assert!(rest.elements().iter().any(|e| e.key.as_deref() == Some("readout")), "two series keep a legend in the same place");
    }

    #[test]
    fn data_charts_a_bar_chart_reads_its_bars_upright_and_on_their_side() {
        for view in [langs as fn(Theme<'static>) -> El, langs_on_their_side] {
            let rt = mount(both()[0], view);
            let all = a11y(&rt, "b").unwrap_or_default();
            assert_eq!((all["role"].as_str(), all["name"].as_str()), (Some("group"), Some("Files")), "{all}");
            let band = a11y(&rt, "b-band-0").unwrap_or_default();
            assert_eq!(band["name"], "Rust: 412", "{band}");
            assert_eq!(a11y(&rt, "b-band-1").unwrap_or_default()["name"], "Markdown: 64");
        }
        let rt = mount(both()[0], langs);
        assert_eq!(info(&rt, "b-plot").rect[3], HEIGHT, "upright bars take the plot height");
    }

    #[test]
    fn data_charts_no_data_is_an_empty_chart_not_a_panic() {
        let rt = mount(both()[0], empty);
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("b-band-0")), "no bands");
        let rt = mount(both()[1], empty_line);
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("c-band-0")), "no bands");
        info(&rt, "c-plot");
    }
}
