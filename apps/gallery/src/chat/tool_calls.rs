//! Tool calls.
//!
//! A tool call's row and what it opens to, and a failed call's card. The five phases of a
//! [`ToolCall`] (Pending and Running shimmer the title; Stopped, Completed and Errored never do),
//! a row with every part (a code subject, arguments, a count, a tag, a `×N` badge), one call
//! open over a body, one shut, and two [`ToolError`]s: one open over its whole error and Copy,
//! one shut.
//!
//! The state sits in a kernel slot (`TOOLS`) that the first press fills: until then the page
//! draws its start values (the read call and the first failure open, the rest shut, nothing
//! copied). The arrows wait for the pointer or Tab, so a still of the page, its golden, shows
//! everything at rest. Nothing times Copied out (an app clears it after about a second and a
//! half; here Reset does).

use std::collections::BTreeSet;

use rune::{Cx, El, Tx, col, row};
use sleipnir_chat::tool::{Phase, ToolCall, ToolError};
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme, Tone};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// How wide the page's column of demos is.
const COLUMN_W: f32 = 560.0;
/// The calls and cards that open, by key.
const READ: &str = "tools-read";
const CLOSED: &str = "tools-closed";
const FAILED: &str = "tools-failed";
const FAILED_SHUT: &str = "tools-failed-shut";
/// What starts open.
const OPEN_AT_START: [&str; 2] = [READ, FAILED];
/// The lines a read call opens to.
const LISTING: [&str; 4] = ["use sleipnir_ui::foundations::Theme;", "", "pub fn page_view(s: &App) -> El {", "    // …"];
/// What a failed call says: a line for the trigger, a stack under it.
const FAILURE: &str = "Error: ENOENT: no such file or directory, open 'src/missing.rs'\n  at open (node:fs:573:3)\n  at read (tools/read.js:41:9)";

/// The page's state: which calls are open, and whether the failure's Copy shows its check.
pub struct ToolsState {
    open: BTreeSet<&'static str>,
    copied: bool,
}

impl Default for ToolsState {
    fn default() -> Self {
        Self { open: OPEN_AT_START.into_iter().collect(), copied: false }
    }
}

impl ToolsState {
    fn set_open(&mut self, key: &'static str, open: bool) {
        if open {
            self.open.insert(key);
        } else {
            self.open.remove(key);
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// The page's state, put in the kernel's slots by the first press.
static TOOLS: Slot<ToolsState> = Slot::new();

/// Runs `f` on the page's state, creating it on the first press.
fn with_state(s: &mut App, f: impl FnOnce(&mut ToolsState)) {
    f(s.kernel.slots.get_or_default(&TOOLS));
}

/// A call's toggle: the app holds its `open`.
fn toggled(call: ToolCall, key: &'static str) -> ToolCall {
    call.on_toggle(move |s: &mut App, open, _: &mut Tx| with_state(s, |n| n.set_open(key, open)))
}

fn listing(t: Theme) -> El {
    col().key("tools-listing").gap(SPACE.xxs).children(LISTING.map(|line| t.typeset(TextRole::Code, line)))
}

fn phases(t: Theme) -> El {
    let calls = [
        ("tools-pending", "Read", "src/lib.rs", Phase::Pending),
        ("tools-running", "Search", "TODO", Phase::Running),
        ("tools-stopped", "Run", "cargo build", Phase::Stopped),
        ("tools-completed", "Read", "src/main.rs", Phase::Completed),
        ("tools-errored", "Edit", "src/gone.rs", Phase::Errored),
    ];
    col()
        .key("tools-phases")
        .w(COLUMN_W)
        .children(calls.map(|(key, title, subject, phase)| ToolCall::new(key, title).subject(subject).phase(phase).build(t)))
}

fn parts(t: Theme) -> El {
    let search = ToolCall::new("tools-search", "Search").subject("src/").args(["glob=*.rs".to_owned(), "limit=50".to_owned()]).count(12).build(t);
    let shell =
        ToolCall::new("tools-shell", "Run command").subject("cargo test -p sleipnir-chat").code(true).tag("Exit 1", Tone::Danger).repeat(3).build(t);
    let one = ToolCall::new("tools-one", "Search").subject("fn main").count(1).build(t);
    col().key("tools-parts").w(COLUMN_W).child(search).child(shell).child(one)
}

fn calls(t: Theme, state: &ToolsState, reduced: bool) -> El {
    let read =
        toggled(ToolCall::new(READ, "Read").subject("src/lib.rs"), READ).open(state.open.contains(READ)).body(listing(t)).reduced_motion(reduced);
    let closed = toggled(ToolCall::new(CLOSED, "Read").subject("src/main.rs"), CLOSED)
        .open(state.open.contains(CLOSED))
        .body(listing(t))
        .reduced_motion(reduced);
    col().key("tools-calls").w(COLUMN_W).child(read.build(t)).child(closed.build(t))
}

fn failures(t: Theme, state: &ToolsState, reduced: bool) -> El {
    let card = |key: &'static str, copies: bool| {
        let card = ToolError::new(key, "Read")
            .subject("src/missing.rs")
            .error(FAILURE)
            .open(state.open.contains(key))
            .reduced_motion(reduced)
            .on_toggle(move |s: &mut App, open, _: &mut Tx| with_state(s, |n| n.set_open(key, open)));
        let card = if copies { card.copied(state.copied).on_copy(|s: &mut App, _: &mut Tx| with_state(s, |n| n.copied = true)) } else { card };
        card.build(t)
    };
    col().key("tools-failures").w(COLUMN_W).child(card(FAILED, true)).child(card(FAILED_SHUT, false))
}

fn controls(t: Theme) -> El {
    let reset = Button::new("Reset")
        .variant(ButtonVariant::Neutral)
        .on_press(|s: &mut App, _: &mut Tx| with_state(s, ToolsState::reset))
        .build(t.k)
        .key("tools-reset");
    row().key("tools-controls").gap(SPACE.sm).child(reset)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let start;
    let state = match s.kernel.slots.try_get(&TOOLS) {
        Some(state) => state,
        None => {
            start = ToolsState::default();
            &start
        }
    };
    let reduced = cx.is_reduced_motion();
    page(
        t,
        "chat-tool-calls",
        "Tool calls",
        "A tool call's row and what it opens to, and a failed call's card.",
        vec![
            section(t, "section-controls", "Controls: Reset puts the start values back", controls(t)),
            section(t, "section-phases", "Phases: Pending and Running shimmer, Stopped never does", phases(t)),
            section(t, "section-parts", "Parts: a subject, arguments, a count, a tag, a repeat badge", parts(t)),
            section(t, "section-calls", "Open and shut: the app holds each call's state", calls(t, state, reduced)),
            section(t, "section-failures", "Failed: the first line shut, the whole error and Copy open", failures(t, state, reduced)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Runtime;
    use sleipnir_chat::tool::matches_label;
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    /// Frames for the page's rows to lay out, and for a fade to rest.
    const SETTLE: usize = 120;
    const FRAME: f64 = 1.0 / 60.0;

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&crate::DEF), true);
        rt.update(|s, _| views::open(s, "chat-tool-calls"));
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

    #[test]
    fn gallery_chat_tool_calls_shows_every_phase_at_rest() {
        let rt = opened();
        for key in ["pending", "running", "stopped", "completed", "errored"] {
            assert!(shown(&rt, &format!("tools-{key}-trigger")), "{key}");
        }
        assert_eq!(of(&rt, "tools-pending-title").role, "status", "Pending shimmers");
        assert_eq!(of(&rt, "tools-running-title").role, "status", "Running shimmers");
        for still in ["stopped", "completed", "errored"] {
            assert_ne!(of(&rt, &format!("tools-{still}-title")).role, "status", "{still} never shimmers");
        }
        assert_eq!(of(&rt, "tools-errored-tag").label.as_deref(), Some("Failed"));
        assert!(rt.state.kernel.slots.try_get(&TOOLS).is_none(), "no slot until the first press");
    }

    #[test]
    fn gallery_chat_tool_calls_shows_every_part_of_a_row() {
        let rt = opened();
        assert_eq!(of(&rt, "tools-search-count").text.as_deref(), Some(format!("· {}", matches_label(12)).as_str()));
        assert_eq!(of(&rt, "tools-one-count").text.as_deref(), Some("· 1 match"));
        assert_eq!(of(&rt, "tools-search-arg-0").text.as_deref(), Some("glob=*.rs"));
        assert_eq!(of(&rt, "tools-shell-tag").label.as_deref(), Some("Exit 1"));
        assert_eq!(of(&rt, "tools-shell-repeat").label.as_deref(), Some("Repeated 3 times"));
        assert_eq!(of(&rt, "tools-shell-trigger").label.as_deref(), Some("Run command cargo test -p sleipnir-chat"));
    }

    #[test]
    fn gallery_chat_tool_calls_starts_with_one_call_and_one_failure_open_and_one_of_each_shut() {
        let rt = opened();
        assert_eq!(of(&rt, "tools-read-trigger").expanded, Some(true));
        assert!(shown(&rt, "tools-listing"), "the open call shows its body");
        assert_eq!(of(&rt, "tools-closed-trigger").expanded, Some(false));
        assert_eq!(of(&rt, "tools-failed-trigger").expanded, Some(true));
        assert!(shown(&rt, "tools-failed-error") && shown(&rt, "tools-failed-copy"));
        assert_eq!(of(&rt, "tools-failed-shut-trigger").expanded, Some(false));
        assert!(shown(&rt, "tools-failed-shut-gist") && !shown(&rt, "tools-failed-shut-error"));
        assert_eq!(of(&rt, "tools-failed-error").text.as_deref(), Some(FAILURE.strip_prefix("Error: ").unwrap_or(FAILURE)));
    }

    #[test]
    fn gallery_chat_tool_calls_a_press_opens_and_shuts_a_call_through_the_slot() {
        let mut rt = opened();
        click(&mut rt, "tools-closed-trigger");
        settle(&mut rt);
        assert_eq!(of(&rt, "tools-closed-trigger").expanded, Some(true));
        assert!(rt.state.kernel.slots.get_or_default(&TOOLS).open.contains(CLOSED));
        click(&mut rt, "tools-read-trigger");
        settle(&mut rt);
        assert_eq!(of(&rt, "tools-read-trigger").expanded, Some(false));
        assert!(!rt.state.kernel.slots.get_or_default(&TOOLS).open.contains(READ));
        click(&mut rt, "tools-failed-trigger");
        settle(&mut rt);
        assert_eq!(of(&rt, "tools-failed-trigger").expanded, Some(false));
        assert!(!shown(&rt, "tools-failed-error") && shown(&rt, "tools-failed-gist"), "a shut card shows its first line, not its error");
    }

    #[test]
    fn gallery_chat_tool_calls_copy_shows_copied_until_reset() {
        let mut rt = opened();
        assert_eq!(of(&rt, "tools-failed-copy").label.as_deref(), Some("Copy error"));
        click(&mut rt, "tools-failed-copy");
        settle(&mut rt);
        assert!(rt.state.kernel.slots.get_or_default(&TOOLS).copied);
        assert_eq!(of(&rt, "tools-failed-copy").label.as_deref(), Some("Copied"));
        click(&mut rt, "tools-reset");
        settle(&mut rt);
        assert_eq!(of(&rt, "tools-failed-copy").label.as_deref(), Some("Copy error"));
    }

    #[test]
    fn gallery_chat_tool_calls_reset_puts_the_start_values_back() {
        let mut rt = opened();
        click(&mut rt, "tools-closed-trigger");
        click(&mut rt, "tools-read-trigger");
        settle(&mut rt);
        click(&mut rt, "tools-reset");
        settle(&mut rt);
        assert_eq!(of(&rt, "tools-read-trigger").expanded, Some(true));
        assert_eq!(of(&rt, "tools-closed-trigger").expanded, Some(false));
    }
}
