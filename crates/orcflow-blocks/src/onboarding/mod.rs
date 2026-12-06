//! Onboarding: a first-run flow's pieces. [`OnboardingFrame`](frame) lays the whole window out
//! (top bar, centred middle, one action row), [`StepHeading`](step_heading) titles a step,
//! [`StepActions`](step_actions) carries Continue and Skip, [`PermissionStep`](permission_step)
//! asks for what the app needs, and [`ReadyFinale`](ready_finale) ends the flow.

pub mod frame;
pub mod permission_step;
pub mod ready_finale;
pub mod step_actions;
pub mod step_heading;

pub use frame::OnboardingFrame;
pub use permission_step::{PermissionRow, PermissionStep};
pub use ready_finale::ReadyFinale;
pub use step_actions::StepActions;
pub use step_heading::StepHeading;
