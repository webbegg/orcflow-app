//! A session's terminals in the session view (S12): the shown terminal on `sleipnir-terminal`'s
//! widget takes the transcript's place, under a row with a button for the transcript, one for each
//! of the session's terminals, and Close, which ends the terminal and removes its PTY from the
//! server. A note under the header says that a terminal is being opened, or why it could not be.
//!
//! The terminals live in [`Terminals`], which the session view reads.
//!
//! Keys: the row `devflow-session-terms` (`-transcript`, `-tab-<i>`, `-exited`, `-close`), the
//! screen `devflow-session-term` (its parts `devflow-session-term-screen`, …), the note
//! `devflow-session-terms-note` (`-dismiss`).

use rune::{Tx, col, row};
use sleipnir_shell::App;
use sleipnir_terminal::{Pane, TerminalView};
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};

use super::hub::{Kind, Term, Terminals};
use crate::state::STATE;
use crate::t;

const ROW: &str = "devflow-session-terms";

fn terminals(s: &mut App) -> &mut Terminals {
    &mut s.kernel.slots.get_mut(&STATE).terminals
}

/// The pane the widget's handlers change.
fn pane_of(s: &mut App) -> &mut Pane {
    terminals(s).pane_mut()
}

/// What a terminal's button says.
pub fn tab_text(term: &Term) -> String {
    match term.kind {
        Kind::Shell => t!("terminal.tab.shell").to_owned(),
        Kind::Raw => t!("terminal.tab.raw").to_owned(),
    }
}

/// The terminal `session` shows, if one is: its row and its screen.
pub fn body(t: Theme, terms: &Terminals, session: &str) -> Option<rune::El> {
    let shown = terms.current_for(session)?;
    let screen = TerminalView::new("devflow-session-term", &shown.pane)
        .on_pane(pane_of)
        .label(t!("terminal.screen"))
        .scroll_label(t!("terminal.scroll"))
        .build(t);
    Some(col().key("devflow-session-terminal-body").w_full().grow(1.0).shrink().child(tabs(t, terms, session, shown)).child(screen))
}

fn tabs(t: Theme, terms: &Terminals, session: &str, shown: &Term) -> rune::El {
    let transcript = Button::new(t!("terminal.transcript"))
        .variant(ButtonVariant::Outline)
        .on_press(|s: &mut App, _: &mut Tx| terminals(s).shown = None)
        .build(t.k)
        .key(format!("{ROW}-transcript"));
    let tab = |i: usize, term: &Term| {
        let variant = if Some(i) == terms.shown { ButtonVariant::Contrast } else { ButtonVariant::Outline };
        Button::new(tab_text(term))
            .variant(variant)
            .on_press(move |s: &mut App, _: &mut Tx| terminals(s).show(i))
            .build(t.k)
            .key(format!("{ROW}-tab-{i}"))
    };
    let tabs = terms.list.iter().enumerate().filter(|(_, term)| term.session == session).map(|(i, term)| tab(i, term));
    let exited = shown.exited.then(|| t.typeset(TextRole::Description, t!("terminal.exited")).key(format!("{ROW}-exited")).color(t.faint()));
    let close = Button::new(t!("terminal.close"))
        .variant(ButtonVariant::Neutral)
        .on_press(|s: &mut App, _: &mut Tx| {
            let terms = terminals(s);
            if let Some(i) = terms.shown {
                terms.close(i);
            }
        })
        .build(t.k)
        .key(format!("{ROW}-close"));
    row()
        .key(ROW)
        .w_full()
        .px(SPACE.lg)
        .py(SPACE.sm)
        .gap(SPACE.sm)
        .center_y()
        .child(transcript)
        .children(tabs)
        .child(rune::spacer())
        .children(exited)
        .child(close)
}

/// The line under the header while a terminal is being opened, or when it could not be.
pub fn note(t: Theme, terms: &Terminals) -> Option<rune::El> {
    let key = format!("{ROW}-note");
    if let Some(why) = &terms.error {
        let dismiss = Button::new(t!("terminal.dismiss"))
            .variant(ButtonVariant::Neutral)
            .on_press(|s: &mut App, _: &mut Tx| terminals(s).error = None)
            .build(t.k)
            .key(format!("{key}-dismiss"));
        let text = t.typeset(TextRole::Description, t!("terminal.failed", why = why)).color(t.faint()).grow(1.0);
        return Some(row().key(key).w_full().px(SPACE.lg).py(SPACE.sm).gap(SPACE.md).center_y().child(text).child(dismiss));
    }
    (terms.pending > 0).then(|| {
        let text = t.typeset(TextRole::Description, t!("terminal.opening")).color(t.faint());
        row().key(key).w_full().px(SPACE.lg).py(SPACE.sm).child(text)
    })
}
