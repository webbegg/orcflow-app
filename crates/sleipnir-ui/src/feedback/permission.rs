//! PermissionControl: the one control a permission's row ends with (hex's permission pill).
//!
//! It morphs through a grant on one key, so the caller keys it once and the width and the inks
//! ease from state to state ([`motion::CONTROL`], no bounce):
//!
//! - [`Permission::Allow`]: a button that asks for the permission;
//! - [`Permission::Waiting`]: a raised chip, a breathing 6 pt dot and "Waiting…": the system's
//!   prompt is up. Not pressable. The dot loops with `El::looping`, so it rests under Reduce
//!   motion;
//! - [`Permission::Stale`]: back from the system's settings and still not granted: a button to
//!   try again ("Open Settings");
//! - [`Permission::Restart`]: only a restart sees the grant: a "Restart" button;
//! - [`Permission::Allowed`]: a success check and "Allowed", no chrome, not pressable.
//!
//! The state is passed in; `on_press` runs from the pressable states. It reads as a `button`
//! named by its label, or as a `status` when it is not pressable (Waiting, Allowed).
//!
//! ```ignore
//! PermissionControl::new("perm-mic", s.mic).on_press(|s: &mut App, _| s.ask_mic()).build(t)
//! ```

use rune::{El, Tx, el, icon, row};
use rune_kit::Acts;

use crate::elements::status::PULSE;
use crate::focus::FocusExt;
use crate::foundations::{METRICS, RADIUS, SPACE, TextRole, Theme, Tone, motion};
use crate::icons;

/// Where a permission stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Permission {
    /// Not asked yet.
    #[default]
    Allow,
    /// Asked: the system's prompt or settings are up.
    Waiting,
    /// Back from the system's settings, still not granted.
    Stale,
    /// Granted, but only a restart sees it.
    Restart,
    /// Granted.
    Allowed,
}

impl Permission {
    pub const ALL: [Permission; 5] = [Permission::Allow, Permission::Waiting, Permission::Stale, Permission::Restart, Permission::Allowed];

    /// Whether the control can be pressed in this state.
    pub const fn pressable(self) -> bool {
        matches!(self, Permission::Allow | Permission::Stale | Permission::Restart)
    }
}

/// The words of each state, from the app's catalogue by default; give others with
/// [`PermissionControl::labels`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermissionLabels {
    pub allow: String,
    pub waiting: String,
    pub stale: String,
    pub restart: String,
    pub allowed: String,
}

impl Default for PermissionLabels {
    fn default() -> Self {
        Self {
            allow: sleipnir_i18n::t!("feedback.permission.allow").into(),
            waiting: sleipnir_i18n::t!("feedback.permission.waiting").into(),
            stale: sleipnir_i18n::t!("feedback.permission.stale").into(),
            restart: sleipnir_i18n::t!("feedback.permission.restart").into(),
            allowed: sleipnir_i18n::t!("feedback.permission.allowed").into(),
        }
    }
}

impl PermissionLabels {
    fn of(&self, state: Permission) -> &str {
        match state {
            Permission::Allow => &self.allow,
            Permission::Waiting => &self.waiting,
            Permission::Stale => &self.stale,
            Permission::Restart => &self.restart,
            Permission::Allowed => &self.allowed,
        }
    }
}

/// The dot of Waiting.
const DOT: f32 = 6.0;
/// The check of Allowed.
const CHECK: f32 = METRICS.icon;
/// The control's sides, and between its mark and its label.
const PX: f32 = SPACE.md - 1.0;
const GAP: f32 = SPACE.xs + SPACE.xxs;

/// `PermissionControl::new("perm-mic", Permission::Allow).on_press(..).build(t)`.
pub struct PermissionControl {
    key: String,
    state: Permission,
    labels: PermissionLabels,
    press: Acts,
}

impl PermissionControl {
    /// The control keyed `key`, in `state`: keep the key as the state moves on, so it eases.
    pub fn new(key: impl Into<String>, state: Permission) -> Self {
        Self { key: key.into(), state, labels: PermissionLabels::default(), press: Acts::new() }
    }

    /// The words of every state.
    pub fn labels(mut self, labels: PermissionLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Pressing it where it is a button (Allow, Stale, Restart), by pointer or keyboard.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.press.press_tx(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let state = self.state;
        let name = self.labels.of(state).to_owned();
        // Every state is this one row: only its inks and its children change, so the same
        // element eases between them.
        let (fill, edge, ink) = match state {
            Permission::Allow | Permission::Stale | Permission::Restart => (c.bg_button_neutral, t.border(), t.text()),
            Permission::Waiting => (c.layer_02, t.border_muted(), t.muted()),
            Permission::Allowed => (rune::Color::TRANSPARENT, rune::Color::TRANSPARENT, t.tone(Tone::Success).fg),
        };
        let mut control = row()
            .key(self.key)
            .h(t.metrics().control_h)
            .px(PX)
            .gap(GAP)
            .center_y()
            .radius(RADIUS.md)
            .fill(fill)
            .border(t.hair, edge)
            .label(name.clone())
            .motion(motion::CONTROL);
        control = match state {
            Permission::Waiting => control.role("status").child(waiting_dot(t)),
            Permission::Allowed => control.role("status").child(check(t)),
            _ => {
                let button = control
                    .role("button")
                    .focusable(true)
                    .focus_default(t.p)
                    .hover(c.hover)
                    .press(c.pressed)
                    .hover_motion(motion::INSTANT, motion::INSTANT);
                self.press.apply(button, true)
            }
        };
        control.child(t.typeset(TextRole::Strong, name).key("label").color(ink).a11y_hidden())
    }
}

/// The 6 pt dot that breathes while the system's prompt is up.
fn waiting_dot(t: Theme) -> El {
    el().key("dot").size(DOT, DOT).radius(DOT / 2.0).fill(t.accent()).a11y_hidden().looping(PULSE)
}

fn check(t: Theme) -> El {
    icon(&icons::CHECK, CHECK).key("check").color(t.tone(Tone::Success).icon).a11y_hidden()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, mount};

    fn make(t: Theme<'static>, state: Permission) -> El {
        PermissionControl::new("perm", state).on_press(|s: &mut Mounted, _: &mut Tx| s.log.push("press")).build(t)
    }

    fn allow(t: Theme<'static>) -> El {
        make(t, Permission::Allow)
    }
    fn waiting(t: Theme<'static>) -> El {
        make(t, Permission::Waiting)
    }
    fn stale(t: Theme<'static>) -> El {
        make(t, Permission::Stale)
    }
    fn restart(t: Theme<'static>) -> El {
        make(t, Permission::Restart)
    }
    fn allowed(t: Theme<'static>) -> El {
        make(t, Permission::Allowed)
    }

    /// Each state's view, its role and its name.
    fn states() -> [(fn(Theme<'static>) -> El, &'static str, &'static str); 5] {
        [
            (allow, "button", "Allow"),
            (waiting, "status", "Waiting…"),
            (stale, "button", "Open Settings"),
            (restart, "button", "Restart"),
            (allowed, "status", "Allowed"),
        ]
    }

    fn has(rt: &rune::Runtime<Mounted>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
    }

    #[test]
    fn feedback_permission_each_state_has_its_role_and_name() {
        for t in both() {
            for (view, role, label) in states() {
                let rt = mount(t, view);
                let c = info(&rt, "perm");
                assert_eq!((c.role, c.label.as_deref()), (role, Some(label)));
                assert_eq!(c.rect[3], t.metrics().control_h);
                let node = a11y(&rt, "perm").map(|n| n.to_string()).unwrap_or_default();
                assert!(node.contains(label), "{node}");
                assert!(a11y(&rt, "label").is_none(), "the control's name says it once");
            }
        }
    }

    #[test]
    fn feedback_permission_presses_only_where_it_is_a_button() {
        for (view, _, label) in states() {
            let mut rt = mount(both()[0], view);
            let pressable = info(&rt, "perm").focusable;
            click(&mut rt, "perm");
            let fired = !rt.state.log.is_empty();
            let expect = ["Allow", "Open Settings", "Restart"].contains(&label);
            assert_eq!((pressable, fired), (expect, expect), "{label}");
        }
        assert!(Permission::ALL.iter().filter(|s| s.pressable()).count() == 3);
    }

    #[test]
    fn feedback_permission_waiting_breathes_a_6_pt_dot_and_allowed_shows_a_check() {
        for t in both() {
            for (view, _, label) in states() {
                let rt = mount(t, view);
                assert_eq!(has(&rt, "dot"), label == "Waiting…", "{label}");
                assert_eq!(has(&rt, "check"), label == "Allowed", "{label}");
            }
            let rt = mount(t, waiting);
            let dot = info(&rt, "dot");
            assert_eq!((dot.rect[2], dot.rect[3]), (DOT, DOT));
            assert!(dot.loop_phase.is_some(), "the dot loops, and rests under Reduce motion");
        }
    }

    #[test]
    fn feedback_permission_allowed_drops_its_chrome_and_inks_the_label_in_success() {
        for t in both() {
            let (on, rest) = (mount(t, allowed), mount(t, allow));
            let (on, rest) = (info(&on, "perm"), info(&rest, "perm"));
            assert_eq!(on.fill, rune::Color::TRANSPARENT);
            assert_ne!(rest.fill, rune::Color::TRANSPARENT);
            let label = crate::elements::testing::inside(&mount(t, allowed), "perm", "label");
            assert_eq!(label.text_color, Some(t.tone(Tone::Success).fg));
        }
    }

    #[test]
    fn feedback_permission_keeps_one_element_across_states_and_the_width_follows() {
        let mut rt = mount(both()[0], allow);
        let before = info(&rt, "perm");
        for next in [waiting as fn(Theme<'static>) -> El, allowed] {
            rt.state.view = next;
            rt.invalidate();
            for _ in 0..40 {
                rt.frame(0.05);
            }
            let after = info(&rt, "perm");
            assert_eq!(after.path, before.path, "the same element morphs, it is not replaced");
        }
        assert_eq!(info(&rt, "perm").label.as_deref(), Some("Allowed"));
        assert_ne!(info(&rt, "perm").rect[2], before.rect[2], "the label's width changed the control's");
    }

    #[test]
    fn feedback_permission_labels_can_be_translated() {
        fn es(t: Theme<'static>) -> El {
            let labels = PermissionLabels { allow: "Permitir".into(), ..PermissionLabels::default() };
            PermissionControl::new("perm", Permission::Allow).labels(labels).build(t)
        }
        let rt = mount(both()[0], es);
        assert_eq!(info(&rt, "perm").label.as_deref(), Some("Permitir"));
    }
}
