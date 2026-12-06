//! Onboarding.
//!
//! A first-run flow in a framed preview, live: its step is in a kernel slot ([`ONBOARDING`]) the
//! [`Onboarding`] feature registers, so Continue goes on and the scenes open each step.

use orcflow_kernel::{Feature, KernelBuilder, Slot};
use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

/// The flow's steps, in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Welcome,
    Permissions,
    Ready,
}

/// The page's state: the step the preview shows.
#[derive(Default)]
pub struct OnboardingState {
    pub step: Step,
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

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(t, "onboarding", "Onboarding", "A first-run flow: a step's frame, heading and actions, the permissions it asks for, and the finale.", vec![])
}
