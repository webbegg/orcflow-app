//! Console: a command and what it printed, in one card.
//!
//! Ported from opencode-rune's session-view `tools/console.rs` (MIT, Copyright (c) 2026 Anomaly;
//! see `NOTICE`), with its session model, the shell polling, the large-output save card and the
//! tool trigger cut: the console takes the command and the output as text and draws them.
//!
//! ```ignore
//! Console::new("run", s.output.clone())             // an `Rc<str>` the app keeps: shared, not copied
//!     .command("cargo test -q")
//!     .running(s.running)
//!     .copied_output(s.copied == Some(Copy::Output))
//!     .on_copy_output(|s: &mut App, tx| s.copied = Some(Copy::Output)) // and wake to clear it
//!     .reduced_motion(cx.is_reduced_motion())
//!     .build(t)
//! ```
//!
//! - **Card**: a [`RADIUS`]`.lg` card with a hairline in the muted border. The command is its
//!   first section, on the base layer (`bg_base`); the output its second, on layer 1
//!   (`layer_01`), under a hairline. Both read in the code face ([`TextRole::Code`]), wrap
//!   anywhere, and can be selected; the command in the text ink, the output muted. A terminal
//!   reads left to right in any window, so the card runs LTR and its Copy buttons stay at the
//!   right. A command is held to [`log::head`] (its start, within the output's byte and line
//!   caps, a `…` after what was cut) and its name to [`plain::LINE_MAX`] characters.
//! - **Cost**: the text is an `Rc<str>` (any `Into<Rc<str>>`: a `String` is copied into one by
//!   `new`, an `Rc<str>` the app keeps is shared). A build scans the output once to clean it and
//!   copies it only when something had to change (an escape, a carriage return); the Copy
//!   buttons hold the same `Rc`, and copy from it when pressed, not on every build. What reaches
//!   the text shaper is the tail, never the whole.
//! - **One scroll**: the sections scroll together inside one viewport at most
//!   [`CONSOLE_MAX_H`] tall, with the overlay thumb. While [`running`](Console::running) the
//!   scroll follows its end (`stick_bottom`), so what arrives shows; finished, it stays where it
//!   is. A click focuses it so the scroll keys work; it is no Tab stop.
//! - **The output** goes through [`plain::clean`] (no ANSI escapes, `\n` line ends) and then
//!   [`log::tail`]: a long output shows its last lines, and a faint line above them says how
//!   many were left off ("7 earlier lines not shown"). With nothing to show the section says
//!   "Running" while the command runs and "No output" after it, and has no Copy.
//! - **Copy** (a [`CopiedTick`] per section, "Copy command" and "Copy output"): shown on hover or
//!   keyboard focus within its section (always where the pointer cannot hover). A press puts the
//!   command, or the whole cleaned output (not just its tail), on the clipboard, then calls
//!   [`on_copy_command`](Console::on_copy_command) or
//!   [`on_copy_output`](Console::on_copy_output), where the app sets
//!   [`copied_command`](Console::copied_command) or [`copied_output`](Console::copied_output)
//!   and clears it after [`SHOW_SECS`](sleipnir_ui::feedback::copied::SHOW_SECS). Without a
//!   handler a press still copies. The console puts the text on the clipboard itself, as
//!   [`CodeBlock`](sleipnir_ui::content::CodeBlock) does, and the callback only tells the app (the
//!   turn's tail, [`TurnTail`](crate::turn::TurnTail), leaves the copy to the app instead).
//! - **Accessibility**: the card is a `group` named "Console: ls -la" (the command on one line), or
//!   "Output" without a command; each section is a `group` named "Command" or "Output".
//! - **Reduce Motion**: Copy shows and hides at once instead of fading when the view says
//!   [`reduced_motion`](Console::reduced_motion).
//!
//! Keyed `<key>` (the card); parts `<key>-scroll` (the viewport), `<key>-body`, `<key>-command`
//! (its section, with `<key>-command-text` and `<key>-command-copy`), `<key>-rule`,
//! `<key>-output` (with `<key>-output-text`, `<key>-output-copy`, `<key>-output-cut` for the
//! cut line and `<key>-output-empty` for the empty line). Stateless: the output, what is running
//! and what shows Copied are the app's.

use std::borrow::Cow;
use std::rc::Rc;

use rune::{Anim, Color, Direction, El, Tx, TxHandler, col, el};
use sleipnir_i18n::t;
use sleipnir_ui::feedback::CopiedTick;
use sleipnir_ui::feedback::copied::SIZE as COPY_SIZE;
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme, motion};
use sleipnir_ui::scroller::{Bar, scroller};
use sleipnir_ui::style::hover_reveal;

use super::{log, plain};

/// The tallest a console stands: its scroll holds the rest.
pub const CONSOLE_MAX_H: f32 = 240.0;
/// A section's inset from the card's sides, and above and below its text.
const PAD_X: f32 = SPACE.md;
const PAD_Y: f32 = SPACE.sm;
/// Copy's inset from its section's top and end edges, and the room its text leaves for it.
const COPY_INSET: f32 = SPACE.xs;
const COPY_ROOM: f32 = COPY_SIZE + 2.0 * COPY_INSET;
/// Between the cut line and the output.
const CUT_GAP: f32 = SPACE.xs;

/// Called with the Copy button and the text a press puts on the clipboard.
type OnCopy = Box<dyn FnOnce(El, Rc<str>) -> El>;

/// `Console::new("run", output).command("ls").running(true).build(t)`.
pub struct Console {
    key: String,
    command: Option<Rc<str>>,
    output: Rc<str>,
    running: bool,
    copied: [bool; 2],
    on_copy: [Option<OnCopy>; 2],
    reduced: bool,
}

/// The sections, in the order they stand. Index into `copied` and `on_copy`.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Command = 0,
    Output = 1,
}

impl Console {
    /// A console keyed `key` over `output`, what the command printed, raw (escapes and carriage returns
    /// are cleaned in the build). An `Rc<str>` the app keeps is shared, not copied; a `String` or
    /// `&str` is copied into one here.
    pub fn new(key: impl Into<String>, output: impl Into<Rc<str>>) -> Self {
        Self { key: key.into(), command: None, output: output.into(), running: false, copied: [false; 2], on_copy: [None, None], reduced: false }
    }

    /// The command that printed it: the first section, and the card's name.
    pub fn command(mut self, command: impl Into<Rc<str>>) -> Self {
        self.command = Some(command.into()).filter(|c| !c.trim().is_empty());
        self
    }

    /// Whether the command is still running: the scroll follows its end, and an empty output says
    /// "Running".
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// Whether the command's Copy shows its check now.
    pub fn copied_command(mut self, copied: bool) -> Self {
        self.copied[Part::Command as usize] = copied;
        self
    }

    /// Whether the output's Copy shows its check now.
    pub fn copied_output(mut self, copied: bool) -> Self {
        self.copied[Part::Output as usize] = copied;
        self
    }

    /// The command was copied: it is on the clipboard already; set the `copied` flag here.
    pub fn on_copy_command<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_copy[Part::Command as usize] = Some(copy_with(f));
        self
    }

    /// The output was copied: it is on the clipboard already; set the `copied` flag here.
    pub fn on_copy_output<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_copy[Part::Output as usize] = Some(copy_with(f));
        self
    }

    /// Under Reduce Motion Copy shows and hides at once instead of fading: a view passes
    /// `cx.is_reduced_motion()`.
    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced = reduced;
        self
    }

    /// What assistive technology reads for the card: "Console: cargo test -q", or "Output".
    pub fn name(&self) -> String {
        match &self.command {
            Some(command) => t!("chat.card.console", command = plain::one_line_max(command, plain::LINE_MAX)),
            None => t!("chat.card.output").to_owned(),
        }
    }

    pub fn build(mut self, t: Theme) -> El {
        let name = self.name();
        let key = std::mem::take(&mut self.key);
        let reveal = if self.reduced { motion::INSTANT } else { motion::HOVER_REVEAL };
        let raw = std::mem::take(&mut self.output);
        // The cleaned text Copy holds: the app's own `Rc` unless something had to change.
        let changed = match plain::clean(&raw) {
            Cow::Owned(clean) => Some(clean),
            Cow::Borrowed(_) => None,
        };
        let output = changed.map_or(raw, Rc::from);
        let shown = log::tail(&output);

        let mut body = col().key(format!("{key}-body")).w_full();
        if let Some(command) = self.command.take() {
            let words = words(t, format!("{key}-command-text"), log::head(&command).into_owned(), t.text());
            body = body.child(self.section(t, &key, Part::Command, words, Some(command), reveal));
            body = body.child(el().key(format!("{key}-rule")).w_full().h(t.hair).fill(t.border_muted()).a11y_hidden());
        }
        let (words, copy_text) = if shown.text.is_empty() {
            let line = if self.running { t!("chat.card.running") } else { t!("chat.card.no_output") };
            (t.typeset(TextRole::Code, line).key(format!("{key}-output-empty")).color(t.faint()), None)
        } else {
            let text = words(t, format!("{key}-output-text"), shown.text.into_owned(), t.muted());
            let cut = log::cut_text(shown.cut).map(|line| t.typeset(TextRole::Meta, line).key(format!("{key}-output-cut")).color(t.faint()));
            (col().w_full().gap(CUT_GAP).children(cut).child(text), Some(Rc::clone(&output)))
        };
        body = body.child(self.section(t, &key, Part::Output, words, copy_text, reveal));

        // The sections scroll together, under one cap, with the overlay thumb.
        let viewport = col().w_full().max_h(CONSOLE_MAX_H).shrink().min_h(0.0).focusable(true).tab_index(-1).no_focus_ring();
        let mut scroll = scroller(format!("{key}-scroll")).bar(Bar::ScrollView);
        if self.running {
            scroll = scroll.stick_bottom();
        }
        col()
            .key(key)
            .role("group")
            .label(name)
            .dir(Direction::Ltr)
            .w_full()
            .radius(RADIUS.lg)
            .fill(t.k.c.bg_base)
            .border(t.hair, t.border_muted())
            .border_layout()
            .clip_rounded(RADIUS.lg)
            .child(scroll.build::<()>(t.p, viewport, body))
    }

    /// One section: `words` on its fill, and, with `copy` (the text a press puts on the
    /// clipboard), a Copy button that shows while the section is hovered or focused.
    fn section(&mut self, t: Theme, key: &str, part: Part, words: El, copy: Option<Rc<str>>, reveal: Anim) -> El {
        let (fill, label, part_key) = match part {
            Part::Command => (t.k.c.bg_base, t!("chat.card.command"), format!("{key}-command")),
            Part::Output => (t.k.c.layer_01, t!("chat.card.output"), format!("{key}-output")),
        };
        let room = if copy.is_some() { COPY_ROOM } else { PAD_X };
        let text = col().key(format!("{part_key}-inset")).w_full().pl(PAD_X).pr(room).py(PAD_Y).child(words);
        let mut section =
            col().key(part_key.clone()).role("group").label(label).w_full().fill(fill).hover_group().hover_motion(reveal, reveal).child(text);
        if let Some(copy) = copy {
            section = section.child(self.copy_button(t, &part_key, part, fill, copy));
        }
        section
    }

    /// Copy, pinned in the section's top end corner, shown on hover or focus.
    fn copy_button(&mut self, t: Theme, part_key: &str, part: Part, fill: Color, copy: Rc<str>) -> El {
        let label = match part {
            Part::Command => t!("chat.card.copy_command"),
            Part::Output => t!("chat.card.copy_output"),
        };
        let button = CopiedTick::new(format!("{part_key}-copy"), self.copied[part as usize]).labels(label, t!("chat.card.copied")).build(t);
        let button = match self.on_copy[part as usize].take() {
            Some(attach) => attach(button, copy),
            // Without a handler the press still copies: the app only needs to hear of it to show the tick.
            None => button.on_press(TxHandler::any(move |tx: &mut Tx| tx.copy(&*copy))),
        };
        // The holder is the section's fill behind the button, so text under it stays readable.
        hover_reveal(
            el().key(format!("{part_key}-copy-holder")).size(COPY_SIZE, COPY_SIZE).pin(None, Some(COPY_INSET), Some(COPY_INSET), None).fill(fill),
        )
        .child(button)
    }
}

/// A section's text in the code face and `ink`: wraps anywhere, can be selected.
fn words(t: Theme, key: String, text: String, ink: Color) -> El {
    t.typeset(TextRole::Code, text).key(key).color(ink).wrap_anywhere().selectable(true)
}

/// The press of Copy: put `text` on the clipboard, then tell the app.
fn copy_with<S: 'static>(f: impl Fn(&mut S, &mut Tx) + 'static) -> OnCopy {
    Box::new(move |button, text| {
        button.on_press(move |s: &mut S, tx: &mut Tx| {
            tx.copy(&*text);
            f(s, tx);
        })
    })
}

#[cfg(test)]
mod tests;
