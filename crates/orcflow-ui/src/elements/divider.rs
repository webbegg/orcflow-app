//! LabeledDivider: a hairline rule with words in it, centred ("or") or leading ("Yesterday").
//! Opencode's timeline separator: flat, muted lines flank a faint label, `SPACE.md` apart.
//!
//! A plain rule is rune-kit's [`Divider`](super::Divider).

use rune::{El, el, row};

use crate::foundations::{SPACE, TextRole, Theme};

/// The shortest a rule runs when long words fill the row.
const RULE_MIN: f32 = 24.0;

/// Where the label sits on the rule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LabelAt {
    /// Between two rules ("or").
    #[default]
    Center,
    /// First, then a rule to the end ("Yesterday").
    Start,
}

/// `LabeledDivider::new("or").build(t)`: the label in the group type (11 pt medium) and the
/// faint ink, between hairlines in the muted border. Read as a `separator` named by the label.
pub struct LabeledDivider {
    label: String,
    at: LabelAt,
}

impl LabeledDivider {
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), at: LabelAt::Center }
    }

    /// Where the label sits (centred unless set).
    pub fn at(mut self, at: LabelAt) -> Self {
        self.at = at;
        self
    }

    /// The label first, a rule after it: a day's heading in a list.
    pub fn leading(self) -> Self {
        self.at(LabelAt::Start)
    }

    pub fn build(self, t: Theme) -> El {
        let rule = |key: &'static str| el().key(key).h(t.hair).grow(1.0).min_w(RULE_MIN).fill(t.border_muted()).a11y_hidden();
        let label = t.typeset(TextRole::Group, self.label.clone()).key("label").truncate_fade().a11y_hidden();
        let bar = row().role("separator").label(self.label).w_full().gap(SPACE.md).center_y();
        match self.at {
            LabelAt::Center => bar.child(rule("start")).child(label).child(rule("end")),
            LabelAt::Start => bar.child(label).child(rule("end")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{both, info, inside, mount};

    fn view(t: Theme<'static>) -> El {
        rune::col()
            .w(320.0)
            .gap(SPACE.md)
            .child(LabeledDivider::new("or").build(t).key("centred"))
            .child(LabeledDivider::new("Yesterday").leading().build(t).key("leading"))
    }

    #[test]
    fn elements_divider_centres_its_label_between_two_rules() {
        for t in both() {
            let rt = mount(t, view);
            let (bar, label) = (info(&rt, "centred"), inside(&rt, "centred", "label"));
            assert_eq!((bar.role, bar.label.as_deref()), ("separator", Some("or")));
            assert_eq!(label.text.as_deref(), Some("or"));
            assert_eq!(label.text_color, Some(t.faint()));
            let (start, end) = (inside(&rt, "centred", "start"), inside(&rt, "centred", "end"));
            assert!((start.rect[2] - end.rect[2]).abs() < 1e-3, "equal rules");
            let (bar_mid, label_mid) = (bar.rect[0] + bar.rect[2] / 2.0, label.rect[0] + label.rect[2] / 2.0);
            // Within a hundredth of a point: text widths land on subpixels.
            assert!((bar_mid - label_mid).abs() < 0.01, "the label sits mid-rule");
            assert_eq!((start.fill, start.rect[3]), (t.border_muted(), t.hair));
            // The rules meet the label's middle.
            let mid = |r: [f32; 4]| r[1] + r[3] / 2.0;
            assert!((mid(start.rect) - mid(label.rect)).abs() < 1.0);
        }
    }

    #[test]
    fn elements_divider_leading_label_starts_the_row_and_one_rule_follows() {
        for t in both() {
            let rt = mount(t, view);
            let (bar, label, end) = (info(&rt, "leading"), inside(&rt, "leading", "label"), inside(&rt, "leading", "end"));
            assert_eq!(label.rect[0], bar.rect[0]);
            assert!((label.rect[0] + label.rect[2] + SPACE.md - end.rect[0]).abs() < 1e-3);
            assert!((end.rect[0] + end.rect[2] - (bar.rect[0] + bar.rect[2])).abs() < 1e-3, "the rule runs to the end");
            assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("start") && e.path.starts_with(&bar.path)));
        }
    }
}
