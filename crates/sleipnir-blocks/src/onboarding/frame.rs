//! OnboardingFrame: the whole window of a first-run step (hex's onboarding page).
//!
//! ```ignore
//! OnboardingFrame::new("onboarding")
//!     .top(logo)
//!     .body(StepHeading::new("welcome", "Welcome").lead("Let's set up.").build(t))
//!     .actions(StepActions::new("welcome-actions").on_continue(|s: &mut App, _| s.next()).build(t))
//!     .build(t)
//! ```
//!
//! - **Ground**: it fills the size it is given, on the kit's `bg_deep`.
//! - **Top bar**: a [`TOP_BAR_H`] strip, padded at its sides, holding the `.top` slot (a back
//!   button, a progress mark); empty it still keeps its height, so a step never jumps.
//! - **Body**: what is left, with the `.body` slot centred in it both ways.
//! - **Actions**: one [`ACTION_H`] row at the foot with the `.actions` slot centred in it, and
//!   [`FOOT`] of room under it.
//!
//! The frame is layout only: it names nothing for assistive technology except the body, which
//! is the window's `main` landmark.
//!
//! Keyed `<key>`; parts `<key>-top`, `<key>-body` and `<key>-actions`.

use rune::{El, col, row};
use sleipnir_ui::foundations::{SPACE, Theme};

/// The top bar's height.
pub const TOP_BAR_H: f32 = 48.0;
/// The action row's height: a large control.
pub const ACTION_H: f32 = 32.0;
/// The top bar's sides.
const TOP_PX: f32 = SPACE.lg + SPACE.xs;
/// Room under the action row.
pub const FOOT: f32 = SPACE.xl;

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// `OnboardingFrame::new("onboarding").top(..).body(..).actions(..).build(t)`.
pub struct OnboardingFrame {
    key: String,
    top: Option<El>,
    body: Option<El>,
    actions: Option<El>,
}

impl OnboardingFrame {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), top: None, body: None, actions: None }
    }

    /// What the top bar holds, at its leading edge.
    pub fn top(mut self, el: El) -> Self {
        self.top = Some(el);
        self
    }

    /// The step's content, centred in the middle.
    pub fn body(mut self, el: El) -> Self {
        self.body = Some(el);
        self
    }

    /// The step's actions, centred in the bottom row.
    pub fn actions(mut self, el: El) -> Self {
        self.actions = Some(el);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let top = row().key(part(&key, "top")).w_full().h(TOP_BAR_H).px(TOP_PX).center_y().children(self.top);
        let body = col().key(part(&key, "body")).role("main").w_full().grow(1.0).shrink().center().children(self.body);
        let actions = row().key(part(&key, "actions")).w_full().h(ACTION_H).center().children(self.actions);
        col().key(key).w_full().h_full().fill(t.k.c.bg_deep).pb(FOOT).child(top).child(body).child(actions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::el;
    use sleipnir_ui::elements::testing::{both, info, mount};

    fn framed(t: Theme<'static>) -> El {
        OnboardingFrame::new("frame")
            .top(el().key("mark").size(20.0, 20.0))
            .body(el().key("content").size(100.0, 60.0))
            .actions(el().key("go").size(80.0, ACTION_H))
            .build(t)
    }

    fn bare(t: Theme<'static>) -> El {
        OnboardingFrame::new("frame").build(t)
    }

    #[test]
    fn blocks_onboarding_frame_fills_its_window_on_bg_deep() {
        for t in both() {
            let rt = mount(t, framed);
            let f = info(&rt, "frame");
            assert_eq!(f.fill, t.k.c.bg_deep);
            assert_eq!((f.rect[2], f.rect[3]), (480.0, 360.0), "the window the frame is given");
        }
    }

    #[test]
    fn blocks_onboarding_frame_lays_out_a_top_bar_a_middle_and_one_action_row() {
        for t in both() {
            let rt = mount(t, framed);
            let (frame, top, body, actions) = (info(&rt, "frame"), info(&rt, "frame-top"), info(&rt, "frame-body"), info(&rt, "frame-actions"));
            assert_eq!((top.rect[1], top.rect[3]), (frame.rect[1], TOP_BAR_H));
            assert_eq!(actions.rect[3], ACTION_H);
            assert_eq!(actions.rect[1] + actions.rect[3] + FOOT, frame.rect[1] + frame.rect[3], "the row ends FOOT above the edge");
            assert_eq!(body.rect[1], top.rect[1] + top.rect[3], "the middle starts under the bar");
            assert_eq!(body.rect[1] + body.rect[3], actions.rect[1], "and ends at the actions");
            assert_eq!(info(&rt, "mark").rect[0], TOP_PX, "the bar pads its sides");
        }
    }

    #[test]
    fn blocks_onboarding_frame_centres_the_body_and_the_actions() {
        let rt = mount(both()[0], framed);
        let mid = |r: [f32; 4]| (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let (body, content) = (info(&rt, "frame-body"), info(&rt, "content"));
        assert_eq!(mid(content.rect), mid(body.rect));
        let (actions, go) = (info(&rt, "frame-actions"), info(&rt, "go"));
        assert_eq!(mid(go.rect), mid(actions.rect));
        assert_eq!(info(&rt, "frame-body").role, "main");
    }

    #[test]
    fn blocks_onboarding_frame_keeps_its_bars_when_the_slots_are_empty() {
        let rt = mount(both()[1], bare);
        assert_eq!(info(&rt, "frame-top").rect[3], TOP_BAR_H);
        assert_eq!(info(&rt, "frame-actions").rect[3], ACTION_H);
    }
}
