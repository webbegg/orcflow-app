//! StepHeading: a step's title over its lead (hex's onboarding `heading`).
//!
//! ```ignore
//! StepHeading::new("welcome", "Welcome to Sleipnir").lead("A few things to set up first.").build(t)
//! ```
//!
//! - **Title**: [`title_style`], 26 pt, tight-tracked, a touch lighter in the dark theme
//!   ([`TITLE_WEIGHT`], [`TITLE_WEIGHT_DARK`]): light text on dark looks heavier than it is.
//!   Onboarding's one display size, outside the app's six: nothing else in a window competes
//!   with it.
//! - **Lead**: [`lead_style`], 15 pt, in the muted ink, wrapped and held to a [`LEAD_W`]
//!   measure, centred.
//! - **Entrance**: the heading rises `RISE` (8 pt) and fades in on [`motion::SWAP_IN`] when a step
//!   mounts (and out on [`motion::SWAP_OUT`]); under Reduce motion Rune shortens it itself, so
//!   it rests.
//! - **Accessibility**: the title is a `heading` of level 1; the lead is plain text after it.
//!
//! Keyed `<key>`; parts `<key>-title` and `<key>-lead`.
//! [`title_text`] and [`lead_style`] are shared with
//! [`ReadyFinale`](super::ready_finale::ReadyFinale), which titles its screen the same way.

use rune::{Align, El, SpringPair, TextStyle, Transition, col, text};
use sleipnir_ui::foundations::{SPACE, Theme, motion};

/// The title's size and line.
const TITLE_SIZE: f32 = 26.0;
const TITLE_LINE: f32 = 32.0;
/// The title's weight, and in the dark theme.
pub const TITLE_WEIGHT: f32 = 580.0;
pub const TITLE_WEIGHT_DARK: f32 = 550.0;
/// The title's tracking, in points.
const TITLE_TRACKING: f32 = -0.35;
/// The lead's size, line and weight.
const LEAD_SIZE: f32 = 15.0;
const LEAD_LINE: f32 = 22.0;
const LEAD_WEIGHT: f32 = 410.0;
/// The widest the lead runs: the blocks' measure.
pub const LEAD_W: f32 = crate::MEASURE;
/// Between the title and the lead.
const GAP: f32 = SPACE.sm;
/// How far the heading rises into place.
const RISE: f32 = SPACE.sm;

/// The style of a step's title in `t`.
pub fn title_style(t: Theme) -> TextStyle {
    let weight = if t.dark() { TITLE_WEIGHT_DARK } else { TITLE_WEIGHT };
    TextStyle::new(TITLE_SIZE, weight).lh(TITLE_LINE).tracking(TITLE_TRACKING)
}

/// The style of a lead or a one-line hint under a title.
pub fn lead_style() -> TextStyle {
    TextStyle::new(LEAD_SIZE, LEAD_WEIGHT).lh(LEAD_LINE)
}

/// `s` as the screen's title: [`title_style`] in the text ink, a level-1 heading.
pub fn title_text(t: Theme, key: impl Into<String>, s: impl Into<String>) -> El {
    text(s.into()).key(key.into()).font(title_style(t)).color(t.text()).role("heading").level(1)
}

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// `StepHeading::new("welcome", "Welcome").lead("Let's set up.").build(t)`.
pub struct StepHeading {
    key: String,
    title: String,
    lead: Option<String>,
}

impl StepHeading {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), lead: None }
    }

    /// The line under the title, muted and held to [`LEAD_W`].
    pub fn lead(mut self, s: impl Into<String>) -> Self {
        self.lead = Some(s.into());
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let mut e = col()
            .key(key.clone())
            .items_center()
            .gap(GAP)
            .transition(Transition::offset(0.0, RISE).combined(Transition::opacity()).springs(SpringPair::new(motion::SWAP_IN, motion::SWAP_OUT)))
            .child(title_text(t, part(&key, "title"), self.title));
        if let Some(lead) = self.lead {
            e = e.child(text(lead).key(part(&key, "lead")).font(lead_style()).color(t.muted()).align(Align::Center).wrap().max_w(LEAD_W));
        }
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleipnir_ui::elements::testing::{a11y, both, info, mount};

    const LEAD: &str = "A few things to set up before you start, in the order you will need them, so that nothing surprises you later on.";

    fn heading(t: Theme<'static>) -> El {
        StepHeading::new("step", "Welcome to Sleipnir").lead(LEAD).build(t)
    }

    fn bare(t: Theme<'static>) -> El {
        StepHeading::new("step", "Welcome to Sleipnir").build(t)
    }

    #[test]
    fn blocks_step_heading_title_is_a_level_one_heading() {
        for t in both() {
            let rt = mount(t, heading);
            let title = info(&rt, "step-title");
            assert_eq!((title.role, title.text.as_deref()), ("heading", Some("Welcome to Sleipnir")));
            let node = a11y(&rt, "step-title").map(|n| n.to_string()).unwrap_or_default();
            assert!(node.contains("heading") && node.contains("Welcome to Sleipnir"), "{node}");
            assert!(node.contains('1'), "level 1: {node}");
        }
    }

    #[test]
    fn blocks_step_heading_title_is_lighter_in_the_dark_theme() {
        const { assert!(TITLE_WEIGHT_DARK < TITLE_WEIGHT) };
        for (t, weight) in both().into_iter().zip([TITLE_WEIGHT, TITLE_WEIGHT_DARK]) {
            let rt = mount(t, heading);
            assert_eq!(info(&rt, "step-title").text_style.map(|s| s.weight), Some(weight));
        }
        let light = both()[0];
        let style = title_style(light);
        assert_eq!((style.size, style.tracking < 0.0), (TITLE_SIZE, true));
    }

    #[test]
    fn blocks_step_heading_lead_is_muted_wrapped_and_held_to_its_measure() {
        for t in both() {
            let rt = mount(t, heading);
            let (title, lead) = (info(&rt, "step-title"), info(&rt, "step-lead"));
            assert_eq!(lead.text_color, Some(t.muted()));
            assert_eq!(title.text_color, Some(t.text()));
            assert!(lead.rect[2] <= LEAD_W, "{} wide", lead.rect[2]);
            assert!(lead.rect[3] > LEAD_LINE, "a long lead wraps onto more lines");
            let (root, c) = (info(&rt, "step"), |r: [f32; 4]| r[0] + r[2] / 2.0);
            assert!((c(title.rect) - c(root.rect)).abs() < 1.0 && (c(lead.rect) - c(root.rect)).abs() < 1.0, "both centred");
            assert!(lead.rect[1] >= title.rect[1] + title.rect[3], "under the title");
        }
    }

    #[test]
    fn blocks_step_heading_without_a_lead_is_the_title_alone() {
        let rt = mount(both()[0], bare);
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("step-lead")));
        assert_eq!(info(&rt, "step-title").text.as_deref(), Some("Welcome to Sleipnir"));
    }
}
