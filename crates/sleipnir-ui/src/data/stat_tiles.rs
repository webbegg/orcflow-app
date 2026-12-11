//! StatTiles: headline numbers as tiles, `n` to a row (hex's stats dialog).
//!
//! ```ignore
//! StatTiles::new("stats")
//!     .columns(3)
//!     .stat(Stat::new("Dictations", "1,284"))
//!     .stat(Stat::new("Words", "48,902").delta("+12%").tone(Tone::Success))
//!     .stat(Stat::new("Time saved", "3h 20m"))
//!     .build(t)
//! ```
//!
//! - **Tile**: a [`TextRole::Display`] value made tabular ([`Theme::tabular`]), so a number
//!   that changes does not shift its neighbours, over a muted [`TextRole::Meta`] label, on the
//!   kit's `layer_01` with [`RADIUS`]`.md` corners. An optional line under the label (a
//!   [`delta`](Stat::delta)) takes a [`tone`](Stat::tone)'s ink.
//! - **Rows**: `.columns(n)` (default [`COLUMNS`], at least 1) tiles to a row, equal widths; the
//!   next tile wraps to a new row. A last row with fewer tiles leaves the rest empty, so its
//!   tiles keep the width of the others.
//! - **Accessibility**: the whole is a `group` named "Stats"; each tile is a `group` named
//!   "label: value" and described by its delta line. Its texts are hidden from the tree.
//!
//! [`Stat`] is also what [`StatStrip`](super::stat_strip::StatStrip) takes.
//!
//! Keyed `<key>`; rows `<key>-row-<r>`; tiles `<key>-tile-<i>` with `-value-<i>`, `-label-<i>`
//! and `-delta-<i>`; the empty places that keep widths `<key>-pad-<r>-<k>`.

use rune::{El, col, el, row};

use crate::foundations::{RADIUS, SPACE, TextRole, Theme, Tone};

/// Tiles to a row unless `.columns(n)` says otherwise.
pub const COLUMNS: usize = 3;
/// Between tiles, across and down. (A place left empty carries the tiles' side padding too: a
/// grown box's share counts its padding, so only then do the tiles keep one width.)
const GAP: f32 = SPACE.sm;
/// A tile's padding.
const PAD_X: f32 = SPACE.md;
const PAD_Y: f32 = SPACE.sm;
/// A value to its label.
const TILE_GAP: f32 = SPACE.xxs;

/// One statistic: a value under a label, and perhaps a line about it.
pub struct Stat {
    pub(crate) label: String,
    pub(crate) value: String,
    pub(crate) tone: Tone,
    pub(crate) delta: Option<String>,
}

impl Stat {
    /// `Stat::new("Words", "48,902")`: the label and the value, as the app formats them.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self { label: label.into(), value: value.into(), tone: Tone::Neutral, delta: None }
    }

    /// A line under the label ("+12% this week"): a change, a note.
    pub fn delta(mut self, text: impl Into<String>) -> Self {
        self.delta = Some(text.into());
        self
    }

    /// The tone of the delta line (default neutral: muted). The words say the same.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// What assistive technology reads: "label: value".
    pub(crate) fn name(&self) -> String {
        format!("{}: {}", self.label, self.value)
    }

    /// The ink of the delta line.
    pub(crate) fn delta_ink(&self, t: Theme) -> rune::Color {
        if self.tone == Tone::Neutral { t.muted() } else { t.tone(self.tone).fg }
    }
}

/// `StatTiles::new("stats").columns(3).stat(Stat::new("Words", "48,902")).build(t)`.
pub struct StatTiles {
    key: String,
    stats: Vec<Stat>,
    columns: usize,
}

impl StatTiles {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), stats: Vec::new(), columns: COLUMNS }
    }

    pub fn stat(mut self, stat: Stat) -> Self {
        self.stats.push(stat);
        self
    }

    pub fn stats(mut self, stats: impl IntoIterator<Item = Stat>) -> Self {
        self.stats.extend(stats);
        self
    }

    /// Tiles to a row (default 3; 0 counts as 1).
    pub fn columns(mut self, n: usize) -> Self {
        self.columns = n.max(1);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let mut list = col().key(self.key.clone()).role("group").label(sleipnir_i18n::t!("data.stats")).w_full().gap(GAP);
        let mut stats = self.stats.into_iter().enumerate().peekable();
        let mut r = 0;
        while stats.peek().is_some() {
            let mut line = row().key(format!("{}-row-{r}", self.key)).w_full().gap(GAP).items_start();
            let mut placed = 0;
            for (i, stat) in stats.by_ref().take(self.columns) {
                line = line.child(tile(t, &self.key, i, stat));
                placed += 1;
            }
            for k in placed..self.columns {
                line = line.child(el().key(format!("{}-pad-{r}-{k}", self.key)).grow(1.0).px(PAD_X).a11y_hidden());
            }
            list = list.child(line);
            r += 1;
        }
        list
    }
}

fn tile(t: Theme, key: &str, i: usize, stat: Stat) -> El {
    let mut tile = col()
        .key(format!("{key}-tile-{i}"))
        .role("group")
        .label(stat.name())
        .grow(1.0)
        .min_w(0.0)
        .px(PAD_X)
        .py(PAD_Y)
        .gap(TILE_GAP)
        .radius(RADIUS.md)
        .fill(t.k.c.layer_01)
        .child(
            t.typeset(TextRole::Display, stat.value.clone())
                .key(format!("{key}-value-{i}"))
                .font(t.tabular(t.font(TextRole::Display)))
                .color(t.text())
                .truncate()
                .a11y_hidden(),
        )
        .child(t.typeset(TextRole::Meta, stat.label.clone()).key(format!("{key}-label-{i}")).color(t.muted()).wrap().a11y_hidden());
    if let Some(delta) = &stat.delta {
        tile = tile
            .description(delta.clone())
            .child(t.typeset(TextRole::Meta, delta.clone()).key(format!("{key}-delta-{i}")).color(stat.delta_ink(t)).wrap().a11y_hidden());
    }
    tile
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info, mount};

    fn many(n: usize) -> impl Iterator<Item = Stat> {
        (0..n).map(|i| Stat::new(format!("Label {i}"), format!("{}", 1000 + i)))
    }

    fn seven(t: Theme<'static>) -> El {
        StatTiles::new("s").stats(many(7)).build(t).w(420.0)
    }

    fn two_columns(t: Theme<'static>) -> El {
        StatTiles::new("s").columns(2).stats(many(5)).build(t).w(420.0)
    }

    fn zero_columns(t: Theme<'static>) -> El {
        StatTiles::new("s").columns(0).stats(many(2)).build(t).w(420.0)
    }

    fn with_delta(t: Theme<'static>) -> El {
        StatTiles::new("s")
            .stat(Stat::new("Words", "48,902").delta("+12% this week").tone(Tone::Success))
            .stat(Stat::new("Time", "3h"))
            .build(t)
            .w(420.0)
    }

    fn none(t: Theme<'static>) -> El {
        StatTiles::new("s").build(t)
    }

    #[test]
    fn data_stat_tiles_one_name_per_tile_and_the_whole_is_named_stats() {
        let rt = mount(both()[0], with_delta);
        let all = a11y(&rt, "s").unwrap_or_default();
        assert_eq!((all["role"].as_str(), all["name"].as_str()), (Some("group"), Some("Stats")), "{all}");
        let tile = a11y(&rt, "s-tile-0").unwrap_or_default();
        assert_eq!((tile["role"].as_str(), tile["name"].as_str()), (Some("group"), Some("Words: 48,902")), "{tile}");
        assert_eq!(tile["description"], "+12% this week", "{tile}");
        assert_eq!(tile.to_string().matches("48,902").count(), 1, "the value is read once: {tile}");
        for part in ["value", "label", "delta"] {
            assert!(a11y(&rt, &format!("s-{part}-0")).is_none(), "{part} is out of the tree");
        }
        assert_eq!(a11y(&rt, "s-tile-1").unwrap_or_default()["name"], "Time: 3h");
    }

    #[test]
    fn data_stat_tiles_a_tile_is_a_tabular_display_value_over_a_muted_label_on_layer_01() {
        for t in both() {
            let rt = mount(t, seven);
            let (tile, value, label) = (info(&rt, "s-tile-0"), info(&rt, "s-value-0"), info(&rt, "s-label-0"));
            assert_eq!((tile.fill, tile.radius), (t.k.c.layer_01, RADIUS.md));
            let (size, display) = (value.text_style.map(|s| (s.size, s.weight)), t.font(TextRole::Display));
            assert_eq!(size, Some((display.size, display.weight)), "the display style");
            // Tabular: every digit is as wide as another, so a number never shifts its neighbours.
            let width = |s: &str| rune::text::measure(s, &[], t.tabular(display), None).0;
            assert_eq!(width("1111"), width("8888"));
            assert_eq!((value.text_color, label.text_color), (Some(t.text()), Some(t.muted())));
            assert_eq!(label.text_style.map(|s| s.size), Some(t.font(TextRole::Meta).size));
            assert!(value.rect[1] + value.rect[3] <= label.rect[1], "the value is over its label");
        }
    }

    #[test]
    fn data_stat_tiles_three_to_a_row_by_default_the_next_wraps() {
        for t in both() {
            let rt = mount(t, seven);
            let tiles: Vec<_> = (0..7).map(|i| info(&rt, &format!("s-tile-{i}")).rect).collect();
            assert!(tiles[0][1] == tiles[1][1] && tiles[1][1] == tiles[2][1], "the first row holds three");
            assert!(tiles[3][1] > tiles[2][1] && tiles[3][1] == tiles[5][1], "the second row holds the next three");
            assert!(tiles[6][1] > tiles[5][1], "the seventh wraps to a third row");
            assert_eq!(tiles[3][0], tiles[0][0], "a new row starts at the left");
            assert!(tiles.iter().all(|r| r[2] == tiles[0][2]), "all equal widths, the lone last tile too: {tiles:?}");
            for r in 0..3 {
                assert_eq!(info(&rt, &format!("s-row-{r}")).rect[2], 420.0, "rows fill the width");
            }
        }
    }

    #[test]
    fn data_stat_tiles_columns_sets_how_many_to_a_row() {
        let rt = mount(both()[0], two_columns);
        let y = |i: usize| info(&rt, &format!("s-tile-{i}")).rect[1];
        assert!(y(0) == y(1) && y(2) == y(3) && y(2) > y(0) && y(4) > y(2), "2, 2, 1");
        assert_eq!(info(&rt, "s-tile-4").rect[2], info(&rt, "s-tile-0").rect[2]);
        let rt = mount(both()[0], zero_columns);
        assert!(info(&rt, "s-tile-1").rect[1] > info(&rt, "s-tile-0").rect[1], "0 columns counts as one");
    }

    #[test]
    fn data_stat_tiles_a_delta_line_takes_its_tones_ink_and_neutral_stays_muted() {
        for t in both() {
            let rt = mount(t, with_delta);
            assert_eq!(info(&rt, "s-delta-0").text_color, Some(t.tone(Tone::Success).fg));
            assert_eq!(info(&rt, "s-delta-0").text.as_deref(), Some("+12% this week"));
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("s-delta-1")), "no delta, no line");
            assert_eq!(Stat::new("a", "1").delta("x").delta_ink(t), t.muted());
        }
    }

    #[test]
    fn data_stat_tiles_no_stats_is_an_empty_named_group() {
        let rt = mount(both()[0], none);
        assert_eq!(info(&rt, "s").role, "group");
        assert!(rt.elements().iter().all(|e| !e.key.as_deref().is_some_and(|k| k.starts_with("s-"))));
    }
}
