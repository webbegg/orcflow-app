//! Onboarding.
//!
//! A first-run flow in a framed preview, live: its step is in a kernel slot ([`ONBOARDING`]) the
//! [`Onboarding`] feature registers, so Continue goes on and the scenes open each step.
//!
//! - **Welcome**: a [`StepHeading`] with Continue and Skip.
//! - **Permissions**: a [`PermissionStep`] of three rows; pressing a row's Allow asks (Allow →
//!   Waiting) and Continue takes the system's answers (Waiting → Allowed).
//! - **Ready**: a [`ReadyFinale`]; its Continue starts over at Welcome.
//!
//! Skip jumps to Ready. The preview is a fixed [`PREVIEW_W`] × [`PREVIEW_H`] box; its content is
//! fixed and no clock moves it. Keys: `onboarding-preview`, the frame `flow`, the actions
//! `flow-actions` (`-continue`, `-skip`), the steps `flow-welcome`, `flow-perms` and `flow-ready`.

use rune::{Cx, El, Icon, Tx, col};
use sleipnir_blocks::onboarding::frame::OnboardingFrame;
use sleipnir_blocks::onboarding::permission_step::{PermissionRow, PermissionStep};
use sleipnir_blocks::onboarding::ready_finale::ReadyFinale;
use sleipnir_blocks::onboarding::step_actions::StepActions;
use sleipnir_blocks::onboarding::step_heading::StepHeading;
use sleipnir_kernel::{Feature, KernelBuilder, Slot};
use sleipnir_shell::App;
use sleipnir_ui::elements::icon_tile::{IconTile, TILE_LG};
use sleipnir_ui::feedback::permission::Permission;
use sleipnir_ui::foundations::{RADIUS, TextRole, Theme, Tone};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// The preview's size.
const PREVIEW_W: f32 = 720.0;
const PREVIEW_H: f32 = 460.0;

/// The flow's steps, in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Welcome,
    Permissions,
    Ready,
}

impl Step {
    /// Its place in the flow, from 1.
    fn number(self) -> usize {
        match self {
            Step::Welcome => 1,
            Step::Permissions => 2,
            Step::Ready => 3,
        }
    }

    /// The step Continue goes to; Ready starts over.
    fn next(self) -> Step {
        match self {
            Step::Welcome => Step::Permissions,
            Step::Permissions => Step::Ready,
            Step::Ready => Step::Welcome,
        }
    }
}

/// The steps in the flow, for the top bar.
const STEPS: usize = 3;

/// The permissions the second step asks for: id, icon, title, description.
const ASKS: [(&str, &Icon, &str, &str); 3] = [
    ("mic", &icons::WAVEFORM, "Microphone", "To hear you when you talk."),
    ("keys", &icons::KEYBOARD, "Accessibility", "To type what you said into any app."),
    ("bell", &icons::NOTIFICATIONS, "Notifications", "To tell you when something is done."),
];

/// Where each permission stands when the flow starts: one to ask, one asked, one given.
const START: [Permission; 3] = [Permission::Allow, Permission::Waiting, Permission::Allowed];

/// The page's state: the step the preview shows, and where its permissions stand.
pub struct OnboardingState {
    pub step: Step,
    pub perms: [Permission; 3],
}

impl Default for OnboardingState {
    fn default() -> Self {
        Self { step: Step::default(), perms: START }
    }
}

pub static ONBOARDING: Slot<OnboardingState> = Slot::new();

/// The page's feature: its state's slot.
pub struct Onboarding;

impl Feature<App> for Onboarding {
    fn id(&self) -> &'static str {
        "gallery.onboarding"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&ONBOARDING);
    }
}

/// Shows `step` in the preview (the scenes open each step with it).
pub fn go(s: &mut App, step: Step) {
    s.kernel.slots.get_mut(&ONBOARDING).step = step;
}

/// Continue: on to the next step. Permissions takes the answers to what was asked; Ready starts
/// over with the permissions as they began.
fn advance(s: &mut App) {
    let st = s.kernel.slots.get_mut(&ONBOARDING);
    match st.step {
        Step::Permissions => {
            for p in st.perms.iter_mut().filter(|p| **p == Permission::Waiting) {
                *p = Permission::Allowed;
            }
        }
        Step::Ready => st.perms = START,
        Step::Welcome => {}
    }
    st.step = st.step.next();
}

/// A row's control was pressed: Allow asks; the retry states are given.
fn allow(s: &mut App, id: &str) {
    let st = s.kernel.slots.get_mut(&ONBOARDING);
    if let Some(i) = ASKS.iter().position(|a| a.0 == id) {
        st.perms[i] = match st.perms[i] {
            Permission::Allow => Permission::Waiting,
            _ => Permission::Allowed,
        };
    }
}

fn actions(t: Theme) -> El {
    StepActions::new("flow-actions").on_continue(|s: &mut App, _: &mut Tx| advance(s)).on_skip(|s: &mut App, _: &mut Tx| go(s, Step::Ready)).build(t)
}

fn permissions(t: Theme, state: &OnboardingState) -> El {
    let rows = ASKS.iter().zip(state.perms).map(|(a, st)| PermissionRow::new(a.0, a.1, a.2, a.3, st));
    PermissionStep::new("flow-perms", "Allow what Sleipnir needs")
        .lead("You can change any of these later in System Settings.")
        .rows(rows)
        .on_allow(|s: &mut App, id: &str, _: &mut Tx| allow(s, id))
        .build(t)
}

fn welcome(t: Theme) -> El {
    StepHeading::new("flow-welcome", "Welcome to Sleipnir").lead("A few things to set up first, and then you are ready to go.").build(t)
}

fn ready(t: Theme) -> El {
    ReadyFinale::new("flow-ready", "Sleipnir")
        .mark(IconTile::new(&icons::CUBE).size(TILE_LG).tone(Tone::Accent).build(t))
        .hint("Press the shortcut anywhere to begin.")
        .place(&icons::WINDOW_CURSOR, "Menu bar", "Click its icon at the top right of the screen.")
        .place(&icons::KEYBOARD, "Shortcut", "Press it from any app.")
        .build(t)
}

/// The flow's window at `state.step`, in a fixed box.
fn preview(t: Theme, state: &OnboardingState) -> El {
    let body = match state.step {
        Step::Welcome => welcome(t),
        Step::Permissions => permissions(t, state),
        Step::Ready => ready(t),
    };
    let top = t.typeset(TextRole::Meta, format!("Step {} of {STEPS}", state.step.number())).key("flow-step");
    let frame = OnboardingFrame::new("flow").top(top).body(body).actions(actions(t)).build(t);
    col().key("onboarding-preview").w(PREVIEW_W).h(PREVIEW_H).radius(RADIUS.lg).clip_rounded(RADIUS.lg).border(t.hair, t.border_muted()).child(frame)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let state = s.kernel.slots.get(&ONBOARDING);
    page(
        t,
        "onboarding",
        "Onboarding",
        "A first-run flow: a step's frame, heading and actions, the permissions it asks for, and the finale.",
        vec![section(t, "section-flow", "The flow: Continue goes on, Skip jumps to the end, Allow asks for a permission", preview(t, state))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEF;
    use rune::Runtime;
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    /// Enough frames for the page's rows to lay out and the leaving step to go.
    const SETTLE: usize = 12;

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(1.0 / 60.0);
        }
    }

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&DEF), true);
        rt.update(|s, _| views::open(s, "onboarding"));
        settle(&mut rt);
        rt
    }

    fn at(step: Step) -> Runtime<App> {
        let mut rt = opened();
        rt.update(|s, _| go(s, step));
        settle(&mut rt);
        rt
    }

    fn step(rt: &Runtime<App>) -> Step {
        rt.state.kernel.slots.get(&ONBOARDING).step
    }

    fn press(rt: &mut Runtime<App>, key: &str) {
        click(rt, key);
        settle(rt);
    }

    #[test]
    fn gallery_onboarding_continue_goes_on_and_ready_starts_over() {
        let mut rt = opened();
        assert_eq!(step(&rt), Step::Welcome);
        for expect in [Step::Permissions, Step::Ready, Step::Welcome] {
            press(&mut rt, "flow-actions-continue");
            assert_eq!(step(&rt), expect);
        }
    }

    #[test]
    fn gallery_onboarding_skip_jumps_to_the_finale() {
        let mut rt = opened();
        press(&mut rt, "flow-actions-skip");
        assert_eq!(step(&rt), Step::Ready);
        assert!(shown(&rt, "flow-ready-title"));
    }

    #[test]
    fn gallery_onboarding_each_step_draws_its_block_in_the_framed_preview() {
        for (step, key) in [(Step::Welcome, "flow-welcome-title"), (Step::Permissions, "flow-perms-list"), (Step::Ready, "flow-ready-title")] {
            let rt = at(step);
            for always in ["onboarding-preview", "flow", "flow-top", "flow-body", "flow-actions-continue"] {
                assert!(shown(&rt, always), "{always} at {step:?}");
            }
            assert!(shown(&rt, key), "{key} at {step:?}");
            let others = ["flow-welcome-title", "flow-perms-list", "flow-ready-title"].into_iter().filter(|k| *k != key);
            for other in others {
                assert!(!shown(&rt, other), "{other} gone at {step:?}");
            }
        }
    }

    #[test]
    fn gallery_onboarding_preview_is_a_fixed_box_the_frame_fills() {
        let rt = opened();
        let (b, f) = (
            rt.elements().into_iter().find(|e| e.key.as_deref() == Some("onboarding-preview")),
            rt.elements().into_iter().find(|e| e.key.as_deref() == Some("flow")),
        );
        let (b, f) = (b.map(|e| e.rect), f.map(|e| e.rect));
        assert_eq!(b.map(|r| (r[2], r[3])), Some((PREVIEW_W, PREVIEW_H)));
        assert!(f.is_some_and(|f| f[2] <= PREVIEW_W && f[3] <= PREVIEW_H && f[2] > PREVIEW_W - 4.0 && f[3] > PREVIEW_H - 4.0), "{f:?}");
    }

    #[test]
    fn gallery_onboarding_allow_asks_and_continue_takes_the_answer() {
        let mut rt = at(Step::Permissions);
        let perms = |rt: &Runtime<App>| rt.state.kernel.slots.get(&ONBOARDING).perms;
        assert_eq!(perms(&rt), START);
        press(&mut rt, "flow-perms-row-mic-control");
        assert_eq!(perms(&rt), [Permission::Waiting, Permission::Waiting, Permission::Allowed]);
        press(&mut rt, "flow-actions-continue");
        assert_eq!((step(&rt), perms(&rt)), (Step::Ready, [Permission::Allowed; 3]));
        press(&mut rt, "flow-actions-continue");
        assert_eq!(perms(&rt), START, "starting over restores the flow");
    }
}
