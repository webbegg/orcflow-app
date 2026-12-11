//! StatStrip: the same stats as [`StatTiles`](super::stat_tiles::StatTiles) in one compact row,
//! divided by hairlines (hex's History stats strip).
//!
//! ```ignore
//! StatStrip::new("stats")
//!     .stat(Stat::new("Dictations", "1,284"))
//!     .stat(Stat::new("Words", "48,902"))
//!     .stat(Stat::new("Streak", "12 days"))
//!     .build(t)
//! ```
//!
//! - **Strip**: one row on the kit's `layer_01` with [`RADIUS`]`.md` corners; every cell takes
//!   the same share of the width. A cell is a [`TextRole::Clock`] value (tabular, so a number
//!   that changes does not shift its neighbours) in the text ink over a muted
//!   [`TextRole::Meta`] label, and the stat's delta line if it has one, in its tone's ink.
//! - **Rules**: a `t.hair` wide rule in the quiet border between neighbouring cells, the strip's
//!   full inner height, so `n` stats have `n - 1` rules.
//! - **Accessibility**: the whole is a `list` named "Stats"; each cell is a `listitem` named
//!   "label: value" and described by its delta line. Its texts and the rules are hidden from
//!   the tree.
//!
//! Keyed `<key>`; cells `<key>-cell-<i>` with `-value-<i>`, `-label-<i>` and `-delta-<i>`;
//! rules `<key>-rule-<i>` (after cell `i`).

use rune::{El, col, el, row};

use super::stat_tiles::Stat;
use crate::foundations::{RADIUS, SPACE, TextRole, Theme};

/// Above and below the cells.
const PAD_Y: f32 = SPACE.sm;
/// Either side of a cell's text, so a rule has room on both sides.
const CELL_PAD_X: f32 = SPACE.md;
/// A value to its label, as in a tile.
const CELL_GAP: f32 = SPACE.xxs;

/// `StatStrip::new("stats").stat(Stat::new("Words", "48,902")).build(t)`.
pub struct StatStrip {
    key: String,
    stats: Vec<Stat>,
}

impl StatStrip {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), stats: Vec::new() }
    }

    pub fn stat(mut self, stat: Stat) -> Self {
        self.stats.push(stat);
        self
    }

    pub fn stats(mut self, stats: impl IntoIterator<Item = Stat>) -> Self {
        self.stats.extend(stats);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let last = self.stats.len().saturating_sub(1);
        let mut strip = row()
            .key(self.key.clone())
            .role("list")
            .label(sleipnir_i18n::t!("data.stats"))
            .w_full()
            .py(PAD_Y)
            .items_stretch()
            .radius(RADIUS.md)
            .fill(t.k.c.layer_01);
        for (i, stat) in self.stats.into_iter().enumerate() {
            strip = strip.child(cell(t, &self.key, i, stat));
            if i < last {
                strip = strip.child(el().key(format!("{}-rule-{i}", self.key)).w(t.hair).fill(t.border_muted()).a11y_hidden());
            }
        }
        strip
    }
}

fn cell(t: Theme, key: &str, i: usize, stat: Stat) -> El {
    let mut cell = col()
        .key(format!("{key}-cell-{i}"))
        .role("listitem")
        .label(stat.name())
        .grow(1.0)
        .min_w(0.0)
        .px(CELL_PAD_X)
        .gap(CELL_GAP)
        .child(t.typeset(TextRole::Clock, stat.value.clone()).key(format!("{key}-value-{i}")).color(t.text()).truncate().a11y_hidden())
        .child(t.typeset(TextRole::Meta, stat.label.clone()).key(format!("{key}-label-{i}")).color(t.muted()).truncate().a11y_hidden());
    if let Some(delta) = &stat.delta {
        cell = cell
            .description(delta.clone())
            .child(t.typeset(TextRole::Meta, delta.clone()).key(format!("{key}-delta-{i}")).color(stat.delta_ink(t)).truncate().a11y_hidden());
    }
    cell
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info, mount};
    use crate::foundations::Tone;

    fn four(t: Theme<'static>) -> El {
        StatStrip::new("s")
            .stat(Stat::new("Dictations", "1,284"))
            .stat(Stat::new("Words", "48,902").delta("+12%").tone(Tone::Success))
            .stat(Stat::new("Time saved", "3h 20m"))
            .stat(Stat::new("Streak", "12 days"))
            .build(t)
            .w(480.0)
    }

    fn one(t: Theme<'static>) -> El {
        StatStrip::new("s").stat(Stat::new("Words", "48,902")).build(t).w(480.0)
    }

    fn none(t: Theme<'static>) -> El {
        StatStrip::new("s").build(t)
    }

    #[test]
    fn data_stat_strip_is_a_named_list_of_cells_named_label_and_value() {
        let rt = mount(both()[0], four);
        let list = a11y(&rt, "s").unwrap_or_default();
        assert_eq!((list["role"].as_str(), list["name"].as_str()), (Some("list"), Some("Stats")), "{list}");
        let cell = a11y(&rt, "s-cell-1").unwrap_or_default();
        assert_eq!((cell["role"].as_str(), cell["name"].as_str()), (Some("list-item"), Some("Words: 48,902")), "{cell}");
        assert_eq!(cell["description"], "+12%", "{cell}");
        assert_eq!(cell.to_string().matches("48,902").count(), 1, "the value is read once: {cell}");
        for hidden in ["value-1", "label-1", "delta-1", "rule-0"] {
            assert!(a11y(&rt, &format!("s-{hidden}")).is_none(), "{hidden} is out of the tree");
        }
    }

    #[test]
    fn data_stat_strip_n_stats_are_divided_by_n_minus_one_hairline_rules() {
        for t in both() {
            let rt = mount(t, four);
            let rules: Vec<_> = (0..4).filter(|i| rt.elements().iter().any(|e| e.key.as_deref() == Some(&format!("s-rule-{i}")))).collect();
            assert_eq!(rules, [0, 1, 2], "three rules between four cells");
            let strip = info(&rt, "s");
            for i in 0..3 {
                let (rule, a, b) = (info(&rt, &format!("s-rule-{i}")), info(&rt, &format!("s-cell-{i}")), info(&rt, &format!("s-cell-{}", i + 1)));
                assert_eq!((rule.rect[2], rule.fill), (t.hair, t.border_muted()));
                assert!(a.rect[0] + a.rect[2] <= rule.rect[0] && rule.rect[0] + rule.rect[2] <= b.rect[0], "rule {i} is between its cells");
                assert_eq!((rule.rect[1], rule.rect[3]), (strip.rect[1] + PAD_Y, strip.rect[3] - 2.0 * PAD_Y), "it spans the cells' height");
            }
        }
        for view in [one, none] {
            let rt = mount(both()[0], view);
            assert!(rt.elements().iter().all(|e| !e.key.as_deref().is_some_and(|k| k.starts_with("s-rule-"))), "nothing to divide");
        }
    }

    #[test]
    fn data_stat_strip_cells_share_one_row_in_equal_widths() {
        for t in both() {
            let rt = mount(t, four);
            let cells: Vec<_> = (0..4).map(|i| info(&rt, &format!("s-cell-{i}")).rect).collect();
            assert!(cells.iter().all(|r| r[1] == cells[0][1] && r[2] == cells[0][2]), "{cells:?}");
            let strip = info(&rt, "s");
            assert_eq!((strip.fill, strip.radius, strip.rect[2]), (t.k.c.layer_01, RADIUS.md, 480.0));
        }
    }

    #[test]
    fn data_stat_strip_a_cell_is_a_tabular_value_over_a_muted_label() {
        for t in both() {
            let rt = mount(t, four);
            let (value, label) = (info(&rt, "s-value-0"), info(&rt, "s-label-0"));
            assert_eq!((value.text_color, label.text_color), (Some(t.text()), Some(t.muted())));
            let (clock, meta) = (t.font(TextRole::Clock), t.font(TextRole::Meta));
            assert_eq!((value.text_style.map(|s| s.size), label.text_style.map(|s| s.size)), (Some(clock.size), Some(meta.size)));
            assert_eq!(clock.features, "'tnum' 1", "the value's role is tabular");
            assert!(value.rect[1] + value.rect[3] <= label.rect[1], "the value is over its label");
            assert_eq!(info(&rt, "s-delta-1").text_color, Some(t.tone(Tone::Success).fg));
        }
    }
}
