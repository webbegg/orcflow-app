//! StepActions: Continue, and an optional Skip (hex's `continue_button` and `skip_button`).
//!
//! ```ignore
//! StepActions::new("welcome-actions")
//!     .on_continue(|s: &mut App, _| s.next())
//!     .on_skip(|s: &mut App, _| s.finish())
//!     .build(t)
//! ```
//!
//! - **Continue**: the kit's contrast button (the one primary of the screen) with a trailing
//!   arrow, "Continue" unless [`continue_label`](StepActions::continue_label) says otherwise.
//! - **Skip**: a quiet ghost button with a smaller trailing arrow, "Skip"; there only when
//!   [`on_skip`](StepActions::on_skip) gives it something to run.
//! - **Direction**: under right-to-left text the arrows point left.
//! - **Accessibility**: each is a `button` named by its label; the label text and the arrow
//!   inside are hidden. The row is layout only.
//!
//! Keyed `<key>`; buttons `<key>-continue` and `<key>-skip`. Sized to sit in the frame's
//! [`ACTION_H`](super::frame::ACTION_H) row.

use rune::{El, Icon, Tx, icon, row, text};
use rune_kit::{Acts, Button, ButtonVariant, ControlSize};
use sleipnir_i18n::t;
use sleipnir_ui::foundations::{SPACE, Theme};
use sleipnir_ui::icons;

/// Between the label of Continue and its arrow, and of Skip.
const CONTINUE_GAP: f32 = SPACE.xs + SPACE.xxs;
const SKIP_GAP: f32 = SPACE.xs;
/// The arrows' sides.
const CONTINUE_ARROW: f32 = 15.0;
const SKIP_ARROW: f32 = 12.0;
/// Between Continue and Skip.
const GAP: f32 = SPACE.md;

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// The arrow that points onward: right, or left when the text runs right to left (`rtl`).
fn onward(rtl: bool) -> &'static Icon {
    if rtl { &icons::ARROW_LEFT } else { &icons::ARROW_RIGHT }
}

/// `StepActions::new("welcome-actions").on_continue(..).on_skip(..).build(t)`.
pub struct StepActions {
    key: String,
    continue_label: Option<String>,
    on_continue: Acts,
    on_skip: Option<Acts>,
}

impl StepActions {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), continue_label: None, on_continue: Acts::new(), on_skip: None }
    }

    /// Words for Continue other than the catalogue's "Continue" (say, "Get started").
    pub fn continue_label(mut self, label: impl Into<String>) -> Self {
        self.continue_label = Some(label.into());
        self
    }

    /// What Continue runs.
    pub fn on_continue<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_continue.press_tx(f);
        self
    }

    /// Adds Skip and what it runs.
    pub fn on_skip<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = Acts::new();
        acts.press_tx(f);
        self.on_skip = Some(acts);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let label = self.continue_label.unwrap_or_else(|| t!("blocks.onboarding.continue").to_owned());
        let shown = label.clone();
        let go = Button::new(label)
            .variant(ButtonVariant::Contrast)
            .control_size(ControlSize::Large)
            .label_with(move |font, ink| {
                row()
                    .gap(CONTINUE_GAP)
                    .center_y()
                    .child(text(shown).key("label").font(font).color(ink))
                    .child(icon(onward(crate::rtl()), CONTINUE_ARROW).key("arrow").color(ink))
            })
            .build(t.k);
        let mut e = row().key(key.clone()).gap(GAP).center_y().child(self.on_continue.apply(go, true).key(part(&key, "continue")));
        if let Some(acts) = self.on_skip {
            let skip = Button::new(t!("blocks.onboarding.skip"))
                .variant(ButtonVariant::GhostFaint)
                .control_size(ControlSize::Small)
                .label_with(move |font, ink| {
                    row()
                        .gap(SKIP_GAP)
                        .center_y()
                        .child(text(t!("blocks.onboarding.skip")).key("label").font(font).color(ink))
                        .child(icon(onward(crate::rtl()), SKIP_ARROW).key("arrow").color(ink))
                })
                .build(t.k);
            e = e.child(acts.apply(skip, true).key(part(&key, "skip")));
        }
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::onboarding::frame::ACTION_H;
    use sleipnir_ui::elements::testing::{Mounted, a11y, both, click, info, inside, mount};

    fn both_actions(t: Theme<'static>) -> El {
        StepActions::new("act")
            .on_continue(|s: &mut Mounted, _: &mut Tx| s.log.push("continue"))
            .on_skip(|s: &mut Mounted, _: &mut Tx| s.log.push("skip"))
            .build(t)
    }

    fn only_continue(t: Theme<'static>) -> El {
        StepActions::new("act").continue_label("Get started").on_continue(|s: &mut Mounted, _: &mut Tx| s.log.push("continue")).build(t)
    }

    #[test]
    fn blocks_step_actions_arrows_point_onward_either_way_the_text_runs() {
        assert!(std::ptr::eq(onward(false), &icons::ARROW_RIGHT), "left to right: right");
        assert!(std::ptr::eq(onward(true), &icons::ARROW_LEFT), "right to left: left");
    }

    #[test]
    fn blocks_step_actions_are_two_buttons_named_by_their_words() {
        for t in both() {
            let rt = mount(t, both_actions);
            for (key, name) in [("act-continue", "Continue"), ("act-skip", "Skip")] {
                let b = info(&rt, key);
                assert_eq!((b.role, b.label.as_deref(), b.focusable), ("button", Some(name), true), "{key}");
                let node = a11y(&rt, key).map(|n| n.to_string()).unwrap_or_default();
                assert!(node.contains(name), "{node}");
                assert!(a11y(&rt, "label").is_none() && a11y(&rt, "arrow").is_none(), "the label and arrow are decoration");
                assert!(inside(&rt, key, "arrow").rect[2] > 0.0, "{key} ends in an arrow");
            }
        }
    }

    #[test]
    fn blocks_step_actions_continue_is_the_contrast_primary_and_skip_is_quiet() {
        for t in both() {
            let rt = mount(t, both_actions);
            let (go, skip) = (info(&rt, "act-continue"), info(&rt, "act-skip"));
            assert_ne!(go.fill, skip.fill, "a solid primary beside a ghost");
            assert_eq!(skip.fill.a, 0.0, "the ghost has no fill at rest");
            assert!(go.rect[3] <= ACTION_H && skip.rect[3] < go.rect[3], "both fit the action row, Skip the smaller");
            assert!(go.rect[0] < skip.rect[0], "Continue leads");
        }
    }

    #[test]
    fn blocks_step_actions_presses_run_their_callbacks() {
        let mut rt = mount(both()[0], both_actions);
        click(&mut rt, "act-continue");
        click(&mut rt, "act-skip");
        assert_eq!(rt.state.log, ["continue", "skip"]);
    }

    #[test]
    fn blocks_step_actions_skip_is_there_only_when_it_has_something_to_run() {
        for t in both() {
            let rt = mount(t, only_continue);
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("act-skip")));
            assert_eq!(info(&rt, "act-continue").label.as_deref(), Some("Get started"), "the label overrides");
        }
    }
}
