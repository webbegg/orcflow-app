//! Table preset: rune-kit's [`Table`] on the library's tokens.
//!
//! The kit's table already is the behaviour (a virtualised body, a sticky header, sortable,
//! resizable and reorderable columns, row selection and keyboard navigation, one focus stop) and
//! the look's structure, so this is thin. [`table_style`] is the kit's `TableStyle::from_kit`
//! taken from the [`Theme`] instead of the kit:
//!
//! - **Rows** are the theme's density row height ([`Metrics::row_h`](crate::foundations::Metrics)),
//!   28 compact and 48 comfortable; the header is a control's height, whatever the density.
//! - **Type**: cells in the row role, ids and sizes in the code face with tabular digits, the
//!   header in the group role (11, medium) in the faint ink (the sorted column's in body ink).
//! - **Fills**: the selected row takes `layer3`, as a selected sidebar row does, and a row under
//!   the pointer the step between `layer1` and it; [`Table::zebra`] stripes in `layer1`.
//! - **Rules**: the header's rule and the lines between its cells are the quiet border.
//!
//! [`table`] returns the kit's builder with that style set and every row ruled with a hairline
//! ([`ruled`]); the kit draws no line between rows. The caller adds what is its own (the
//! columns, `.cell(..)`, `.on_sort(..)`, `.on_select(..)`, `.name(..)`) and builds with the
//! theme's kit. If it sets its own `.row(..)` hook, that replaces the rules: call [`ruled`] on
//! the row in it.
//!
//! The kit's [`Cell`], [`SortDir`] and [`Align`] are re-exported here so a view needs no
//! `rune_kit` of its own.
//!
//! ```ignore
//! table(t, |s: &App| &s.table, |s: &mut App| &mut s.table, |s: &App| s.files.len(), |s: &App, i| s.files[i].id.as_str().into())
//!     .column(TableColumn::new("name", "Name").flex(2.0).sortable())
//!     .column(TableColumn::new("size", "Size").width(90.0).align(Align::End).sortable())
//!     .cell(|s: &App, i, col| match col {
//!         "name" => Cell::text(&s.files[i].name),
//!         _ => Cell::text(format_size(s.files[i].size)).mono(),
//!     })
//!     .on_sort(|s: &mut App, col, dir, _| s.sort_files(col, dir))
//!     .name("Files")
//!     .build(s, t.k)
//! ```
//!
//! The table is keyed by its [`TableState`] (`TableState::new().key("files")`): its rows are
//! keyed by the ids the caller gives, its header cells by their column ids, and a row's rule
//! `rule`.

use std::borrow::Cow;

pub use rune::Align;
use rune::{Color, El, el};
pub use rune_kit::{Cell, SortDir};

use crate::foundations::{SPACE, TextRole, Theme};

use super::{Table, TableState, TableStyle};

/// Space either side of a cell's content.
pub const CELL_PAD: f32 = SPACE.md;

/// The kit's table style on the library's tokens (see the module).
pub fn table_style(t: Theme) -> TableStyle {
    let m = t.metrics();
    TableStyle {
        row_height: m.row_h,
        header_height: m.control_h,
        cell_pad: CELL_PAD,
        font: t.font(TextRole::Row),
        mono: t.tabular(t.font(TextRole::Code)),
        header_font: t.font(TextRole::Group),
        text: t.text(),
        muted: t.muted(),
        header_text: t.faint(),
        rule: t.border_muted(),
        selected: t.p.layer3,
        stripe: t.p.layer1,
    }
}

/// A hairline along the foot of a row: `rule` thick `hair`, over the row's full width.
fn rule_el(rule: Color, hair: f32) -> El {
    el().key("rule").pin(Some(0.0), None, Some(0.0), Some(0.0)).h(hair).fill(rule).a11y_hidden()
}

/// `row` with the hairline under it, in the quiet border.
pub fn ruled(t: Theme, row: El) -> El {
    row.child(rule_el(t.border_muted(), t.hair))
}

/// The kit's [`Table`] over the caller's rows, in the library's style and with a hairline under
/// every row (see the module). `get` and `get_mut` find the [`TableState`], `len` counts the
/// rows and `row_id` names row `i` with an id unique among them.
///
/// `row_id` must not read the [`TableState`]: while a press works out which row it hit, the kit
/// takes the state out of the app (leaving a default one), so rows ordered by `state.sort()`
/// there would name the wrong row. Keep the rows' order beside the state and update it in
/// `.on_sort`.
pub fn table<S: 'static>(
    t: Theme,
    get: impl Fn(&S) -> &TableState + 'static,
    get_mut: impl Fn(&mut S) -> &mut TableState + 'static,
    len: impl Fn(&S) -> usize + 'static,
    row_id: impl for<'a> Fn(&'a S, usize) -> Cow<'a, str> + 'static,
) -> Table<S> {
    // The hook outlives the theme's palette borrow, so it keeps what it paints with.
    let (rule, hair) = (t.border_muted(), t.hair);
    Table::new(get, get_mut, len, row_id).style(table_style(t)).row(move |_: &S, _, row| row.child(rule_el(rule, hair)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, click, info, inside, states};
    use crate::foundations::Density;
    use rune::{Cx, Env, Runtime, col};
    use rune_kit::TableColumn;

    /// The room the table has in the tests.
    const ROOM: (f32, f32) = (480.0, 240.0);
    /// What the demo's rows hold: an id, a name and a size.
    const ROWS: [(&str, &str, u32); 4] =
        [("r-a", "Cargo.toml", 1_204), ("r-b", "README.md", 8_431), ("r-c", "main.rs", 2_097), ("r-d", "lib.rs", 15_640)];

    struct Demo {
        t: Theme<'static>,
        table: TableState,
        rows: Vec<(&'static str, &'static str, u32)>,
        log: Vec<String>,
    }

    fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
        let table = table(s.t, |s: &Demo| &s.table, |s: &mut Demo| &mut s.table, |s: &Demo| s.rows.len(), |s: &Demo, i| Cow::Borrowed(s.rows[i].0))
            .column(TableColumn::new("name", "Name").flex(2.0).min(120.0).sortable())
            .column(TableColumn::new("size", "Size").width(90.0).align(Align::End).sortable())
            .cell(|s: &Demo, i, col| match col {
                "name" => Cell::text(s.rows[i].1),
                _ => Cell::text(s.rows[i].2.to_string()).mono(),
            })
            .on_sort(|s: &mut Demo, col, dir, _| {
                s.log.push(format!("sort {col} {dir:?}"));
                s.rows.sort_by(|a, b| dir.apply(if col == "name" { a.1.cmp(b.1) } else { a.2.cmp(&b.2) }));
            })
            .on_select(|s: &mut Demo, id, _| s.log.push(format!("select {id}")))
            .name("Files");
        col().size(ROOM.0, ROOM.1).child(table.build(s, s.t.k).h(ROOM.1))
    }

    fn mounted(t: Theme<'static>) -> Runtime<Demo> {
        let state = Demo { t, table: TableState::new().key("files"), rows: ROWS.to_vec(), log: Vec::new() };
        let mut rt = Runtime::new(state, view, ROOM, Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    #[test]
    fn data_table_style_rows_are_the_density_row_height_and_the_header_a_control() {
        for t in both() {
            let (comfortable, compact) = (table_style(t), table_style(t.density(Density::Compact)));
            assert_eq!((comfortable.row_height, compact.row_height), (48.0, 28.0));
            assert_eq!(comfortable.row_height, t.metrics().row_h);
            assert_eq!((comfortable.header_height, compact.header_height), (28.0, 28.0));
            assert_eq!(comfortable.header_height, t.metrics().control_h);
            assert_eq!(comfortable.cell_pad, SPACE.md);
        }
    }

    #[test]
    fn data_table_style_inks_and_fills_are_the_themes() {
        for t in both() {
            let s = table_style(t);
            assert_eq!((s.text, s.muted, s.header_text), (t.text(), t.muted(), t.faint()));
            assert_eq!(s.rule, t.border_muted());
            assert_eq!((s.selected, s.stripe), (t.p.layer3, t.p.layer1));
            assert_eq!(s.header_font, t.font(TextRole::Group));
            assert_eq!(s.font, t.font(TextRole::Row));
            assert_ne!(s.selected, TableStyle::from_kit(t.k).selected, "not the kit's accent wash");
        }
    }

    #[test]
    fn data_table_a_mounted_table_is_a_named_grid_with_its_rows() {
        for t in both() {
            let rt = mounted(t);
            let grid = info(&rt, "files");
            assert_eq!((grid.role, grid.label.as_deref()), ("grid", Some("Files")));
            let rows: Vec<_> = ROWS.iter().map(|r| info(&rt, r.0)).collect();
            for (row, spec) in rows.iter().zip(ROWS) {
                assert_eq!(row.role, "row", "{spec:?}");
                assert_eq!(row.rect[3], t.metrics().row_h, "{spec:?}");
            }
            for w in rows.windows(2) {
                assert_eq!(w[1].rect[1] - w[0].rect[1], t.metrics().row_h, "rows stack at the row height");
            }
            assert_eq!(info(&rt, "header").rect[3], t.metrics().control_h);
            for (id, title) in [("name", "Name"), ("size", "Size")] {
                let header = inside(&rt, "header", id);
                assert_eq!((header.role, header.label.as_deref()), ("columnheader", Some(title)));
            }
            let cell = inside(&rt, "r-a", "name");
            assert_eq!(cell.role, "gridcell");
        }
    }

    #[test]
    fn data_table_every_row_is_ruled_by_a_hairline() {
        for t in both() {
            let rt = mounted(t);
            for r in ROWS {
                let rule = inside(&rt, r.0, "rule");
                let row = info(&rt, r.0).rect;
                assert_eq!(rule.rect[3], t.hair, "{r:?}");
                assert_eq!(rule.rect[2], row[2], "the rule spans the row");
                assert!((rule.rect[1] + rule.rect[3] - (row[1] + row[3])).abs() < 0.01, "the rule sits on the row's foot");
            }
        }
    }

    #[test]
    fn data_table_ruled_adds_the_same_rule_to_a_row_a_caller_draws() {
        fn own(t: &Theme<'static>, _: &mut Cx<Theme<'static>>) -> El {
            ruled(*t, rune::row().key("mine").size(100.0, 30.0))
        }
        let t = both()[0];
        let mut rt = Runtime::new(t, own, (200.0, 100.0), Env::new(false, 2.0));
        rt.frame(0.0);
        assert_eq!(inside(&rt, "mine", "rule").rect[3], t.hair);
    }

    #[test]
    fn data_table_a_selected_row_is_selected_to_assistive_technology() {
        let mut rt = mounted(both()[0]);
        assert!(!states(&rt, "r-b").contains("selected"), "{}", states(&rt, "r-b"));
        click(&mut rt, "r-b");
        assert!(rt.state.table.is_selected("r-b"));
        assert_eq!(rt.state.log, ["select r-b"]);
        assert!(states(&rt, "r-b").contains("selected"), "{}", states(&rt, "r-b"));
        assert!(!states(&rt, "r-a").contains("selected"));
    }

    #[test]
    fn data_table_a_header_click_sorts_the_rows_and_shows_the_sort() {
        let mut rt = mounted(both()[1]);
        click(&mut rt, "name");
        assert_eq!(rt.state.log, ["sort name Ascending"]);
        assert_eq!(rt.state.rows.iter().map(|r| r.1).collect::<Vec<_>>(), ["Cargo.toml", "README.md", "lib.rs", "main.rs"]);
        let header = a11y(&rt, "name").unwrap_or_default().to_string();
        assert!(header.contains("\"sort\":\"ascending\""), "{header}");
        assert!(info(&rt, "r-a").rect[1] < info(&rt, "r-d").rect[1], "Cargo.toml is above main.rs");
        click(&mut rt, "name");
        assert_eq!(rt.state.log.last().map(String::as_str), Some("sort name Descending"));
    }

    #[test]
    fn data_table_returns_the_kits_builder_for_the_caller_to_go_on_with() {
        // A caller's own row hook replaces the rules, as it would on the kit's builder.
        fn plain(s: &Demo, _: &mut Cx<Demo>) -> El {
            let t = table(s.t, |s: &Demo| &s.table, |s: &mut Demo| &mut s.table, |s: &Demo| s.rows.len(), |s: &Demo, i| Cow::Borrowed(s.rows[i].0))
                .column(TableColumn::new("name", "Name"))
                .cell(|s: &Demo, i, _| Cell::text(s.rows[i].1))
                .row(|_: &Demo, _, row| row)
                .zebra(true);
            col().size(ROOM.0, ROOM.1).child(t.build(s, s.t.k).h(ROOM.1))
        }
        let t = both()[0];
        let mut rt =
            Runtime::new(Demo { t, table: TableState::new().key("files"), rows: ROWS.to_vec(), log: Vec::new() }, plain, ROOM, Env::new(false, 2.0));
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("rule") && e.path.contains("r-a")), "no rule under the first row");
        assert_eq!(info(&rt, "r-a").rect[3], t.metrics().row_h, "the style stays");
    }
}
