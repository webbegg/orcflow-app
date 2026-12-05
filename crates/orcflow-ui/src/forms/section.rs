//! FormSection: a label above a card of rows (hex's `section` and `section_with`). The card is
//! a raised surface on `RADIUS.lg` and its rows are told apart by hairlines inset to the text
//! rail, never by boxes of their own. A section reads as a `group` named by its label.
//!
//! An accessory (an "Advanced" [`Link`](crate::elements::Link), an add button) sits on the
//! label's line, ending where the rows' controls end. The line keeps the label's height, so a
//! taller accessory overhangs it instead of pushing the card down.

use rune::{El, col, el, row};

use crate::foundations::{Elevation, RADIUS, SPACE, TextRole, Theme};

/// The label's line: tighter than a control's, so the label sits close to its card.
pub const LABEL_LINE: f32 = 16.0;

/// `FormSection::new("Capture").row(a).row(b).accessory(link).build(t)`: the label (a `Label`
/// role, muted) over a raised card holding the rows with a hairline between each pair. Key
/// the rows you pass; the section's parts are `header`, `label`, `accessory`, `card` and
/// `sep0`, `sep1`… (the rule after row 0, row 1…).
pub struct FormSection {
    label: String,
    accessory: Option<El>,
    rows: Vec<El>,
}

impl FormSection {
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), accessory: None, rows: Vec::new() }
    }

    /// A control at the end of the label's line.
    pub fn accessory(mut self, e: El) -> Self {
        self.accessory = Some(e);
        self
    }

    /// The next row of the card.
    pub fn row(mut self, e: El) -> Self {
        self.rows.push(e);
        self
    }

    /// Several rows, in order.
    pub fn rows(mut self, rows: impl IntoIterator<Item = El>) -> Self {
        self.rows.extend(rows);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let m = t.metrics();
        // The section is named by its label, so the label's text stays out of the tree.
        let header = row()
            .key("header")
            .h(LABEL_LINE)
            .mx(m.row_px)
            .gap(SPACE.sm)
            .center_y()
            .child(t.typeset(TextRole::Label, self.label.clone()).key("label").grow(1.0).a11y_hidden());
        let header = match self.accessory {
            Some(accessory) => header.child(accessory.key("accessory")),
            None => header,
        };
        let mut card = t.elevate(col().key("card").fill(t.k.c.bg_base).radius(RADIUS.lg), Elevation::Raised);
        for (i, r) in self.rows.into_iter().enumerate() {
            if i > 0 {
                card = card.child(separator(t, i - 1));
            }
            card = card.child(r);
        }
        col().role("group").label(self.label).gap(m.label_gap).child(header).child(card)
    }
}

/// The hairline after row `i`, inset to the text rail.
fn separator(t: Theme, i: usize) -> El {
    let m = t.metrics();
    el().key(format!("sep{i}")).h(t.hair).mx(m.row_px).fill(t.border_muted()).a11y_hidden()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::Link;
    use crate::elements::testing::{a11y, both, info, inside, mount};

    fn plain(t: Theme<'static>) -> El {
        FormSection::new("Capture")
            .row(el().key("a").h(48.0).w(320.0))
            .row(el().key("b").h(48.0).w(320.0))
            .row(el().key("c").h(48.0).w(320.0))
            .build(t)
            .key("section")
    }

    fn with_accessory(t: Theme<'static>) -> El {
        FormSection::new("Capture")
            .accessory(row().h(28.0).center_y().child(Link::new("Advanced").on_press(|_: &mut (), _| {}).text(TextRole::Label).build(t)))
            .row(el().key("a").h(48.0).w(320.0))
            .build(t)
            .key("section")
    }

    #[test]
    fn forms_section_is_a_group_named_by_its_label() {
        let rt = mount(both()[0], plain);
        let s = info(&rt, "section");
        assert_eq!((s.role, s.label.as_deref()), ("group", Some("Capture")));
        let tree = a11y(&rt, "section").map(|n| n.to_string()).unwrap_or_default();
        assert_eq!(tree.matches("Capture").count(), 1, "the label's text is not a second name: {tree}");
    }

    #[test]
    fn forms_section_card_is_raised_on_the_large_radius() {
        for t in both() {
            let rt = mount(t, plain);
            let (label, card) = (inside(&rt, "section", "label"), inside(&rt, "section", "card"));
            assert_eq!((card.radius, card.fill), (RADIUS.lg, t.k.c.bg_base));
            assert_eq!(label.text_color, Some(t.muted()));
            assert_eq!(label.rect[0] - card.rect[0], t.metrics().row_px, "the label starts on the text rail");
            let header = inside(&rt, "section", "header");
            assert_eq!(card.rect[1] - (header.rect[1] + header.rect[3]), t.metrics().label_gap);
        }
    }

    #[test]
    fn forms_section_rows_are_told_apart_by_hairlines() {
        for t in both() {
            let rt = mount(t, plain);
            let (a, b, c) = (info(&rt, "a"), info(&rt, "b"), info(&rt, "c"));
            let (s0, s1) = (inside(&rt, "section", "sep0"), inside(&rt, "section", "sep1"));
            assert_eq!((s0.rect[3], s0.fill), (t.hair, t.border_muted()));
            assert_eq!(s1.rect[3], t.hair);
            assert_eq!(s0.rect[1], a.rect[1] + a.rect[3]);
            assert_eq!(b.rect[1], s0.rect[1] + s0.rect[3]);
            assert_eq!(c.rect[1], s1.rect[1] + s1.rect[3]);
            assert_eq!(s0.rect[0] - inside(&rt, "section", "card").rect[0], t.metrics().row_px);
            assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("sep2")), "none after the last row");
        }
    }

    #[test]
    fn forms_section_accessory_keeps_the_label_line_and_the_card_where_it_was() {
        for t in both() {
            let (plain_rt, rt) = (mount(t, plain), mount(t, with_accessory));
            let (before, after) = (inside(&plain_rt, "section", "header"), inside(&rt, "section", "header"));
            assert_eq!(before.rect[3], LABEL_LINE);
            assert_eq!(after.rect[3], LABEL_LINE, "a taller accessory overhangs the line");
            let acc = inside(&rt, "section", "accessory");
            assert!(acc.rect[3] > LABEL_LINE);
            assert_eq!(inside(&rt, "section", "card").rect[1], inside(&plain_rt, "section", "card").rect[1]);
            let label = inside(&rt, "section", "label");
            assert!(acc.rect[0] > label.rect[0], "the accessory follows the label on its line");
        }
    }
}
