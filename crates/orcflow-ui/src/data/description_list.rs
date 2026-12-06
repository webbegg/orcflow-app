//! DescriptionList: a record's facts, a key and its value per row, with hairlines between.
//!
//! ```ignore
//! DescriptionList::new("facts")
//!     .row("Created", "Nov 29, 2026")
//!     .row("Size", "1.4 MB")
//!     .row_el("Status", StatusPill::new("Ready").tone(Tone::Success).build(t))
//!     .narrow(false)
//!     .build(t)
//! ```
//!
//! - **Wide**: each row is its key on a [`LABEL_W`] column (muted, wrapping), then the value
//!   beside it (the text ink, wrapping, taking the rest of the width). Every value starts at
//!   one x, whatever its key. The row's top edge is shared, so a wrapped value hangs from its
//!   key's first line.
//! - **Narrow**: `.narrow(true)` drops each value under its key and gives it the full width. The
//!   list does not measure itself: **the caller says when** (as
//!   [`PageHeader::narrow`](crate::layout::page::PageHeader::narrow) does, from
//!   [`is_narrow`](crate::layout::page::is_narrow) on the width it knows).
//! - **Values**: [`row`](DescriptionList::row) takes text; [`row_el`](DescriptionList::row_el)
//!   takes any element (a pill, a link, a button), which keeps its own place in the tree.
//! - **Rules**: a [`t.hair`](crate::foundations::Theme::hair) rule in the quiet border between
//!   rows, none above the first or under the last.
//! - **Accessibility**: each row is a `group`. A text row is named "Key: value" (one name; its
//!   texts are hidden from the tree). An element row is named by its key, and its value stays
//!   in the tree so it can be reached and pressed.
//!
//! Keyed `<key>`; rows `<key>-row-<i>`, with `-label-<i>`, `-value-<i>` and `-rule-<i>` (the
//! rule under row `i`, so one fewer than rows).

use rune::{El, col, el, row};

use crate::foundations::{SPACE, TextRole, Theme};

/// The key column's width (a key wraps within it).
pub const LABEL_W: f32 = 120.0;
/// Room above and below a row's content.
const ROW_PY: f32 = SPACE.sm;
/// Between the key column and the value.
const COLUMN_GAP: f32 = SPACE.lg;
/// Between a key and the value under it, when narrow.
const STACK_GAP: f32 = SPACE.xxs;

enum Value {
    Text(String),
    El(El),
}

/// `DescriptionList::new("facts").row("Size", "1.4 MB").narrow(false).build(t)`.
pub struct DescriptionList {
    key: String,
    rows: Vec<(String, Value)>,
    narrow: bool,
}

impl DescriptionList {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), rows: Vec::new(), narrow: false }
    }

    /// A row of `label` and a text `value`.
    pub fn row(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.rows.push((label.into(), Value::Text(value.into())));
        self
    }

    /// A row of `label` and any element as its value.
    pub fn row_el(mut self, label: impl Into<String>, value: El) -> Self {
        self.rows.push((label.into(), Value::El(value)));
        self
    }

    /// The space is narrow: each value drops under its label.
    pub fn narrow(mut self, on: bool) -> Self {
        self.narrow = on;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let last = self.rows.len().saturating_sub(1);
        let mut list = col().key(self.key.clone()).w_full();
        for (i, (label, value)) in self.rows.into_iter().enumerate() {
            list = list.child(fact(t, &self.key, i, label, value, self.narrow));
            if i < last {
                list = list.child(el().key(part(&self.key, "rule", i)).h(t.hair).fill(t.border_muted()).a11y_hidden());
            }
        }
        list
    }
}

fn part(key: &str, name: &str, i: usize) -> String {
    format!("{key}-{name}-{i}")
}

fn fact(t: Theme, key: &str, i: usize, label: String, value: Value, narrow: bool) -> El {
    let name = match &value {
        Value::Text(v) => format!("{label}: {v}"),
        Value::El(_) => label.clone(),
    };
    let mut key_text = t.typeset(TextRole::Description, label).key(part(key, "label", i)).wrap().a11y_hidden();
    let value = match value {
        Value::Text(v) => t.typeset(TextRole::Description, v).key(part(key, "value", i)).color(t.text()).wrap().a11y_hidden(),
        Value::El(e) => col().key(part(key, "value", i)).items_start().child(e),
    };
    let line = if narrow {
        col().items_start().gap(STACK_GAP).child(key_text).child(value.w_full())
    } else {
        key_text = key_text.w(LABEL_W);
        row().gap(COLUMN_GAP).child(key_text).child(value.grow(1.0).shrink())
    };
    line.key(part(key, "row", i)).role("group").label(name).w_full().py(ROW_PY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::StatusPill;
    use crate::elements::testing::{a11y, both, info, mount};
    use crate::foundations::Tone;

    const LONG: &str = "A value long enough that it has to wrap onto a second line inside the narrow room it is given";

    fn facts(t: Theme<'static>, narrow: bool) -> El {
        DescriptionList::new("d")
            .row("Created", "Nov 29")
            .row("A longer key that wraps", LONG)
            .row_el("Status", StatusPill::new("Ready").tone(Tone::Success).build(t).key("pill"))
            .narrow(narrow)
            .build(t)
            .w(320.0)
    }

    fn wide(t: Theme<'static>) -> El {
        facts(t, false)
    }

    fn narrow(t: Theme<'static>) -> El {
        facts(t, true)
    }

    fn one(t: Theme<'static>) -> El {
        DescriptionList::new("d").row("Only", "row").build(t)
    }

    fn none(t: Theme<'static>) -> El {
        DescriptionList::new("d").build(t)
    }

    #[test]
    fn data_description_list_a_text_row_is_one_group_named_key_and_value() {
        let rt = mount(both()[0], wide);
        let node = a11y(&rt, "d-row-0").unwrap_or_default();
        assert_eq!((node["role"].as_str(), node["name"].as_str()), (Some("group"), Some("Created: Nov 29")), "{node}");
        assert_eq!(node.to_string().matches("Nov 29").count(), 1, "the value is read once: {node}");
        assert!(a11y(&rt, "d-label-0").is_none() && a11y(&rt, "d-value-0").is_none(), "the texts are out of the tree");
    }

    #[test]
    fn data_description_list_an_element_row_is_named_by_its_key_and_keeps_its_value_in_the_tree() {
        let rt = mount(both()[0], wide);
        let node = a11y(&rt, "d-row-2").unwrap_or_default();
        assert_eq!((node["role"].as_str(), node["name"].as_str()), (Some("group"), Some("Status")), "{node}");
        let pill = a11y(&rt, "pill").unwrap_or_default();
        assert_eq!((pill["role"].as_str(), pill["name"].as_str()), (Some("status"), Some("Ready")), "{pill}");
    }

    #[test]
    fn data_description_list_every_value_starts_at_one_x_beside_the_label_column() {
        for t in both() {
            let rt = mount(t, wide);
            let (first, label) = (info(&rt, "d-value-0"), info(&rt, "d-label-0"));
            assert_eq!(label.rect[2], LABEL_W, "the key column is the named width");
            assert_eq!(first.rect[0], label.rect[0] + LABEL_W + COLUMN_GAP);
            for i in 1..3 {
                assert_eq!(info(&rt, &format!("d-value-{i}")).rect[0], first.rect[0], "value {i}");
                assert_eq!(info(&rt, &format!("d-label-{i}")).rect[0], label.rect[0], "label {i}");
                assert_eq!(info(&rt, &format!("d-value-{i}")).rect[1], info(&rt, &format!("d-label-{i}")).rect[1], "row {i} hangs from one top");
            }
        }
    }

    #[test]
    fn data_description_list_a_long_value_wraps_inside_its_column() {
        let rt = mount(both()[0], wide);
        let (value, row) = (info(&rt, "d-value-1"), info(&rt, "d-row-1"));
        assert!(value.rect[0] + value.rect[2] <= row.rect[0] + row.rect[2], "the value stays inside the row");
        assert!(value.rect[3] > info(&rt, "d-value-0").rect[3], "it wrapped onto more lines");
        assert!(info(&rt, "d-row-1").rect[3] > info(&rt, "d-row-0").rect[3], "and its row grew with it");
    }

    #[test]
    fn data_description_list_narrow_drops_each_value_under_its_label() {
        for t in both() {
            let rt = mount(t, narrow);
            for i in 0..2 {
                let (label, value) = (info(&rt, &format!("d-label-{i}")), info(&rt, &format!("d-value-{i}")));
                assert_eq!(value.rect[0], label.rect[0], "value {i} under its label");
                assert!(value.rect[1] >= label.rect[1] + label.rect[3], "value {i} below its label");
            }
            assert!(info(&rt, "d-label-1").rect[2] > LABEL_W, "a long key is no longer held to the column");
            let (row, value) = (info(&rt, "d-row-1"), info(&rt, "d-value-1"));
            assert_eq!(value.rect[2], row.rect[2], "the value takes the row's width");
        }
    }

    #[test]
    fn data_description_list_hairlines_run_between_rows_only() {
        for t in both() {
            let rt = mount(t, wide);
            let rules: Vec<_> = rt.elements().into_iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("d-rule-"))).collect();
            assert_eq!(rules.len(), 2, "one fewer than rows");
            assert!(rules.iter().all(|r| r.rect[3] == t.hair && r.fill == t.border_muted()));
            let (a, rule, b) = (info(&rt, "d-row-0"), info(&rt, "d-rule-0"), info(&rt, "d-row-1"));
            assert!(a.rect[1] + a.rect[3] <= rule.rect[1] && rule.rect[1] + rule.rect[3] <= b.rect[1], "the rule is between its rows");
            assert!(a11y(&rt, "d-rule-0").is_none(), "rules are out of the tree");
        }
        for view in [one, none] {
            let rt = mount(both()[0], view);
            assert!(rt.elements().iter().all(|e| !e.key.as_deref().is_some_and(|k| k.starts_with("d-rule-"))));
        }
    }
}
