//! Terminals in the session view (S12, T14): the two header buttons, a terminal over the
//! transcript, its row (transcript, tabs, Close), the note while one opens or when it could not.
//! Headless: nothing is opened on a server (`terminal` is a canned scene).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::Runtime;
use sleipnir_devflow::session::hub::Action;
use sleipnir_devflow::session::scenes;
use sleipnir_devflow::terminal::scenes::{BYTES, shell};
use sleipnir_devflow::terminal::{Kind, Pty, Term, Terminals};
use sleipnir_devflow::{DEF, STATE};
use sleipnir_shell::App;
use sleipnir_shell::testing::{click, has_text, runtime_for, shown};
use sleipnir_terminal::Terminal;

const FRAME: f64 = 1.0 / 60.0;

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..90 {
        rt.frame(FRAME);
    }
}

fn scene(f: fn(&mut App)) -> Runtime<App> {
    let mut rt = runtime_for(App::new(&DEF), true);
    rt.update(move |s, _| f(s));
    settle(&mut rt);
    rt
}

fn terminals(rt: &Runtime<App>) -> &Terminals {
    &rt.state.kernel.slots.get(&STATE).terminals
}

fn with_terminals(rt: &mut Runtime<App>, f: impl FnOnce(&mut Terminals) + 'static) {
    rt.update(move |s, _| f(&mut s.kernel.slots.get_mut(&STATE).terminals));
    settle(rt);
}

fn canned(session: &str, pty: Option<Pty>) -> Term {
    Term::new(Kind::Shell, session, pty, Terminal::canned(b"$ ", 80, 24))
}

#[test]
fn devflow_terminals_view_the_session_head_offers_open_terminal_and_raw_view() {
    let mut rt = scene(scenes::done);
    assert!(shown(&rt, "devflow-session-terminal") && shown(&rt, "devflow-session-raw"));
    assert!(has_text(&rt, "Open terminal") && has_text(&rt, "Raw view"));
    click(&mut rt, "devflow-session-terminal");
    click(&mut rt, "devflow-session-raw");
    let actions = rt.state.kernel.slots.get(&STATE).sessions.actions.clone();
    assert_eq!(actions, [Action::OpenTerminal { session: "scene".into() }, Action::RawView { session: "scene".into() }]);
    assert!(terminals(&rt).list.is_empty(), "nothing opens on the UI thread");
}

#[test]
fn devflow_terminals_view_a_terminal_takes_the_transcripts_place_and_gives_it_back() {
    let mut rt = scene(shell);
    for key in ["devflow-session-term", "devflow-session-term-screen", "devflow-session-terms", "devflow-session-terms-tab-0"] {
        assert!(shown(&rt, key), "{key}");
    }
    assert!(!shown(&rt, "devflow-session-timeline") && !shown(&rt, "devflow-session-composer"));
    // The canned bytes are on the screen: the shell the scene shows ran nothing.
    let snap = terminals(&rt).current_for("scene").unwrap().pane.snapshot();
    let screen: Vec<String> = (0..usize::from(snap.rows)).map(|r| snap.row_text(r)).collect();
    assert!(screen.iter().any(|row| row.contains("cargo test export")), "{screen:?}");
    assert!(BYTES.contains("cargo test export"));
    click(&mut rt, "devflow-session-terms-transcript");
    assert!(shown(&rt, "devflow-session-timeline") && !shown(&rt, "devflow-session-term-screen"));
    assert!(shown(&rt, "devflow-session-composer"), "the transcript is whole again");
}

#[test]
fn devflow_terminals_view_close_ends_the_terminal_and_queues_its_pty_for_removal() {
    let mut rt = scene(scenes::done);
    let pty = Pty { dir: "/work/t01".into(), id: "pty_1".into() };
    let given = pty.clone();
    with_terminals(&mut rt, move |t| t.add(canned("scene", Some(given))));
    assert!(shown(&rt, "devflow-session-term-screen"));
    click(&mut rt, "devflow-session-terms-close");
    let t = terminals(&rt);
    assert!(t.list.is_empty() && t.shown.is_none());
    assert_eq!(t.removals, [pty]);
    assert!(shown(&rt, "devflow-session-timeline") && !shown(&rt, "devflow-session-terms"));
}

#[test]
fn devflow_terminals_view_several_terminals_have_a_tab_each_and_close_keeps_the_others() {
    let mut rt = scene(scenes::done);
    let (one, two) = (Pty { dir: "/p".into(), id: "pty_1".into() }, Pty { dir: "/p".into(), id: "pty_2".into() });
    with_terminals(&mut rt, move |t| {
        t.add(canned("scene", Some(one)));
        t.add(Term::new(Kind::Raw, "scene", Some(two), Terminal::canned(b"opencode", 80, 24)));
    });
    assert!(has_text(&rt, "Terminal") && has_text(&rt, "Raw view"));
    assert_eq!(terminals(&rt).shown, Some(1), "the newest is shown");
    click(&mut rt, "devflow-session-terms-tab-0");
    assert_eq!(terminals(&rt).shown, Some(0));
    click(&mut rt, "devflow-session-terms-close");
    let t = terminals(&rt);
    assert_eq!((t.list.len(), t.shown, t.removals.len()), (1, Some(0), 1), "the raw view is the one left, and shown; the shell's PTY is queued");
    assert_eq!(t.list[0].kind, Kind::Raw);
}

#[test]
fn devflow_terminals_view_says_it_is_opening_and_why_one_could_not_be() {
    let mut rt = scene(scenes::done);
    assert!(!shown(&rt, "devflow-session-terms-note"));
    with_terminals(&mut rt, |t| t.pending = 1);
    assert!(shown(&rt, "devflow-session-terms-note") && has_text(&rt, "Opening a terminal…"));
    with_terminals(&mut rt, |t| t.failed("opencode answered 500: no shell".into()));
    assert!(has_text(&rt, "Could not open the terminal: opencode answered 500: no shell"));
    assert!(!has_text(&rt, "Opening a terminal…"));
    click(&mut rt, "devflow-session-terms-note-dismiss");
    assert!(!shown(&rt, "devflow-session-terms-note"));
}

#[test]
fn devflow_terminals_view_another_sessions_terminal_is_not_shown_here() {
    let mut rt = scene(scenes::done);
    with_terminals(&mut rt, |t| t.add(canned("another", None)));
    assert!(shown(&rt, "devflow-session-timeline") && !shown(&rt, "devflow-session-term-screen"));
}

#[test]
fn devflow_terminals_view_a_permission_request_still_shows_under_a_terminal() {
    let mut rt = scene(scenes::permission);
    with_terminals(&mut rt, |t| t.add(canned("scene", None)));
    assert!(shown(&rt, "devflow-session-term-screen"));
    assert!(shown(&rt, "devflow-session-permission"), "an approval can't wait unseen behind a terminal");
}

#[test]
fn devflow_terminals_view_a_question_still_shows_under_a_terminal() {
    let mut rt = scene(scenes::question);
    with_terminals(&mut rt, |t| t.add(canned("scene", None)));
    assert!(shown(&rt, "devflow-session-term-screen"));
    assert!(shown(&rt, "devflow-session-question"), "a question can't wait unseen behind a terminal");
    assert!(!shown(&rt, "devflow-session-composer"));
}
