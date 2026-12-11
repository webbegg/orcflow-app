//! Permission.
//!
//! A tool asks before it acts, in the composer's place: a [`PermissionDock`] with its tool, the
//! request, its arguments and the patterns it asks for, then Deny, Allow always and Allow once.
//! Two docks stacked. The first is live: press a button, or Escape, and the line under it says
//! what was decided, with a Reset that asks again (the dock has focus as it appears, so Escape
//! denies at once, and Tab enters its buttons, Allow once first; an Enter answers nothing until
//! one has focus). It is wired as an app should wire a dock: the press claims the request (the
//! dock is built `claimed` from the press until Reset, which stands for the app having the next
//! request), so a second press, an Enter or an Escape that follows answers nothing, and Reset
//! puts focus back on the dock's face. The second dock shows the claimed state at rest, as it
//! stands while the app waits on the server after a press: its three buttons are off and
//! "Waiting" shimmers where the footer starts.
//!
//! The decision sits in a kernel slot (`PERMISSION`) that the first press fills: until then the
//! page draws its start (nothing decided, nothing claimed). Nothing ticks by itself but the claimed dock's
//! shimmer, which rests under Reduce motion, so a still of the page, its golden, is at rest.

use rune::{Cx, El, Tx, col, row};
use sleipnir_chat::dock::permission::{Decision, PermissionDock};
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// How wide the page's column of docks is.
const COLUMN_W: f32 = 560.0;
/// The tool the docks ask about, what it does and what it is called with.
const TOOL: &str = "bash";
const MESSAGE: &str = "Run `rm -rf build`";
const ARGS: &str = "{\"command\": \"rm -rf build\", \"description\": \"Remove the build folder\"}";
const PATTERNS: [&str; 2] = ["build/**", "target/debug/**"];

/// The page's state: what the live dock was answered with.
#[derive(Default)]
pub struct PermissionState {
    decided: Option<Decision>,
}

/// What the line under the live dock says of an answer, or of none yet.
fn verdict(decided: Option<Decision>) -> &'static str {
    match decided {
        None => "Nothing decided yet: press a button, or Escape.",
        Some(Decision::Deny) => "Denied.",
        Some(Decision::Always) => "Allowed always.",
        Some(Decision::Once) => "Allowed once.",
    }
}

/// The page's state, put in the kernel's slots by the first press.
static PERMISSION: Slot<PermissionState> = Slot::new();

/// Runs `f` on the page's state, creating it on the first press.
fn with_state(s: &mut App, f: impl FnOnce(&mut PermissionState)) {
    f(s.kernel.slots.get_or_default(&PERMISSION));
}

/// The request both docks show.
fn dock(key: &str) -> PermissionDock {
    PermissionDock::new(key, TOOL).message(MESSAGE).args(Some(ARGS.to_owned())).patterns(PATTERNS.iter().map(|p| (*p).to_owned()).collect())
}

/// The live dock, answered by a press, and the line and Reset under it. An answer claims the
/// request (`claimed` while one is held), as an app's does until it has the next request.
fn live(t: Theme, decided: Option<Decision>) -> El {
    let answer = |decision: Decision| move |s: &mut App, _: &mut Tx| with_state(s, |n| n.decided = Some(decision));
    let dock = dock("permission-live")
        .claimed(decided.is_some())
        .on_deny(answer(Decision::Deny))
        .on_always(answer(Decision::Always))
        .on_once(answer(Decision::Once))
        .build(t);
    let reset = Button::new("Reset")
        .variant(ButtonVariant::Neutral)
        .on_press(|s: &mut App, tx: &mut Tx| {
            with_state(s, |n| *n = PermissionState::default());
            PermissionDock::focus(tx, "permission-live");
        })
        .build(t.k)
        .key("permission-reset");
    let line = row()
        .key("permission-answer")
        .gap(SPACE.md)
        .center_y()
        .px(SPACE.md)
        .child(t.typeset(TextRole::Row, verdict(decided)).key("permission-result"))
        .child(reset);
    col().key("permission-live-box").w(COLUMN_W).gap(SPACE.sm).child(dock).child(line)
}

/// The claimed dock: a press has been taken and the app waits on the server.
fn claimed(t: Theme) -> El {
    col().key("permission-claimed-box").w(COLUMN_W).child(dock("permission-claimed").claimed(true).build(t))
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let decided = s.kernel.slots.try_get(&PERMISSION).and_then(|state| state.decided);
    page(
        t,
        "chat-permission",
        "Permission",
        "A tool asks before it acts, in the composer's place.",
        vec![
            section(t, "section-live", "Live: the dock has focus; Escape is Deny, Tab reaches the answers", live(t, decided)),
            section(t, "section-claimed", "Claimed: a press waits on the server, so the buttons are off", claimed(t)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Key, KeyEvent, Mods, Runtime};
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    /// Frames for the page's rows to lay out, and for a fade to rest.
    const SETTLE: usize = 120;
    const FRAME: f64 = 1.0 / 60.0;

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&crate::DEF), true);
        rt.update(|s, _| views::open(s, "chat-permission"));
        settle(&mut rt);
        rt
    }

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(FRAME);
        }
    }

    fn of(rt: &Runtime<App>, key: &str) -> rune::ElementInfo {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap_or_else(|| panic!("no element keyed {key}"))
    }

    fn press(rt: &mut Runtime<App>, key: Key) {
        rt.key(KeyEvent { key, mods: Mods::default() });
        settle(rt);
    }

    fn result(rt: &Runtime<App>) -> String {
        of(rt, "permission-result").text.unwrap_or_default()
    }

    #[test]
    fn gallery_chat_permission_shows_a_live_and_a_claimed_dock_at_rest() {
        let rt = opened();
        for key in [
            "permission-live-title",
            "permission-live-deny",
            "permission-live-always",
            "permission-live-once",
            "permission-claimed-title",
            "permission-claimed-waiting",
            "permission-reset",
        ] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        assert_eq!(result(&rt), "Nothing decided yet: press a button, or Escape.");
        assert!(rt.state.kernel.slots.try_get(&PERMISSION).is_none(), "no slot until the first press");
        assert!(!shown(&rt, "permission-live-waiting"), "the live dock waits on no one");
    }

    #[test]
    fn gallery_chat_permission_an_answer_claims_the_live_dock_until_reset() {
        let mut rt = opened();
        click(&mut rt, "permission-live-once");
        settle(&mut rt);
        assert!(shown(&rt, "permission-live-waiting"), "the answer claimed the request: Waiting shows");
        for key in ["deny", "always", "once"] {
            assert!(!of(&rt, &format!("permission-live-{key}")).focusable, "{key} is off while claimed");
        }
        click(&mut rt, "permission-live-deny");
        press(&mut rt, Key::Escape);
        press(&mut rt, Key::Enter);
        assert_eq!(result(&rt), "Allowed once.", "nothing more answers while claimed");
        click(&mut rt, "permission-reset");
        settle(&mut rt);
        assert!(!shown(&rt, "permission-live-waiting"), "Reset frees it");
        press(&mut rt, Key::Enter);
        assert_eq!(result(&rt), "Nothing decided yet: press a button, or Escape.", "the Enter after Reset answers nothing");
    }

    #[test]
    fn gallery_chat_permission_each_button_says_what_was_decided_and_reset_asks_again() {
        let mut rt = opened();
        for (key, said) in
            [("permission-live-deny", "Denied."), ("permission-live-always", "Allowed always."), ("permission-live-once", "Allowed once.")]
        {
            click(&mut rt, key);
            settle(&mut rt);
            assert_eq!(result(&rt), said, "{key}");
            click(&mut rt, "permission-reset");
            settle(&mut rt);
            assert_eq!(result(&rt), "Nothing decided yet: press a button, or Escape.");
            assert!(of(&rt, "permission-live-face").focused, "Reset puts focus back on the dock");
        }
    }

    #[test]
    fn gallery_chat_permission_the_claimed_dock_is_off_and_waiting() {
        let mut rt = opened();
        assert_eq!(of(&rt, "permission-claimed-waiting").label.as_deref(), Some("Waiting"));
        for key in ["deny", "always", "once"] {
            let key = format!("permission-claimed-{key}");
            assert!(!of(&rt, &key).focusable && of(&rt, &key).layer_opacity < 1.0, "{key} is off and dimmed");
            click(&mut rt, &key);
        }
        settle(&mut rt);
        assert_eq!(result(&rt), "Nothing decided yet: press a button, or Escape.", "a claimed dock answers nothing");
    }

    #[test]
    fn gallery_chat_permission_the_dock_has_focus_so_enter_answers_nothing_and_escape_denies() {
        let mut rt = opened();
        assert!(of(&rt, "permission-live-face").focused, "the dock has focus as it appears");
        press(&mut rt, Key::Enter);
        assert_eq!(result(&rt), "Nothing decided yet: press a button, or Escape.", "a stray Enter allows nothing");
        press(&mut rt, Key::Tab);
        press(&mut rt, Key::Enter);
        assert_eq!(result(&rt), "Allowed once.", "Tab reaches Allow once first, and Enter presses it");
        click(&mut rt, "permission-reset");
        settle(&mut rt);
        press(&mut rt, Key::Escape);
        assert_eq!(result(&rt), "Denied.", "Escape in the dock is Deny");
    }

    #[test]
    fn gallery_chat_permission_the_request_is_in_the_face() {
        let rt = opened();
        assert_eq!(of(&rt, "permission-live-tool").text.as_deref(), Some("bash"));
        assert_eq!(of(&rt, "permission-live-message").text.as_deref(), Some("Run `rm -rf build`"));
        assert_eq!(of(&rt, "permission-live-patterns-text").text.as_deref(), Some("build/**\ntarget/debug/**"));
        assert!(of(&rt, "permission-live-args-text").text.unwrap_or_default().contains("rm -rf build"));
    }
}
