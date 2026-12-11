//! Terminal.
//!
//! A terminal's screen: `sleipnir_terminal::TerminalView` over the `Pane` the app holds, which
//! wraps a `Terminal`. Here the terminal is `Terminal::canned`: bytes parsed on the spot, no
//! process, so the page is the same every time it is drawn.
//!
//! The first section is live. The terminal holds a `cargo test` run, then a showcase: the sixteen
//! base colours as text and as backgrounds, the 256-colour cube and a true-colour ramp, bold, dim,
//! italic, underlined, inverse and struck text, wide characters (Japanese and Korean), emoji and
//! combining accents, and a prompt with the cursor after it. "68 passed" is selected. The wheel
//! scrolls the run in the history (the bar beside the screen follows, and drags); a drag over the
//! text selects it (a double click a word, a triple click a line) and the primary modifier with C
//! (Ctrl+Shift+C off macOS) copies; click the screen to give it the keys. Nothing runs here, so
//! what the keys, a paste and the mouse would send to a program shows in the line under it.
//!
//! The second shows the cursor: an outline while the terminal has not the keyboard, a block with
//! it, and the bar and the underline a program can ask for.
//!
//! The terminal sits in a kernel slot (`TERMINAL`) the live view fills as it mounts: until then
//! the page draws the terminal it would start with, so it needs no feature in `lib.rs`. Nothing
//! ticks by itself (the cursor does not blink), so a still of the page, its golden, is at rest.
//!
//! Keys: the live view `term` in `term-host` (its parts `term-screen`, `term-cursor`,
//! `term-scrollbar`, `term-scrollbar-thumb`), the line under it `term-sent`; the cursors
//! `term-outline`, `term-block`, `term-bar` and `term-underline` (each in a `<key>-tile`, with
//! its `<key>-caption` and `<key>-host`).
//!
//! The host is the size of the terminal in cells with its padding, bar and border, so the
//! terminal is made exactly as many cells as the sample was written for, and the selection
//! made at the start holds.

mod sample;

use std::sync::{Arc, Mutex, PoisonError};

use rune::{Cx, El, col};
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_terminal::look::TermLook;
use sleipnir_terminal::view::PAD;
use sleipnir_terminal::{Control, Pane, Pos, Terminal, TerminalView};
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section, tiles};
use sample::{RESULT, SELECTED, bytes};

/// The live terminal's size in cells.
const COLS: u16 = 60;
const ROWS: u16 = 21;
/// A cursor tile's, and the width of the scroll bar the live view keeps beside its screen.
const TILE_COLS: u16 = 22;
const TILE_ROWS: u16 = 2;
const BAR_W: f32 = sleipnir_terminal::scrollbar::BAR_W;
/// What the line under the terminal says before anything is sent.
const NOTHING: &str = "Nothing sent yet: press keys, paste or click in the terminal";

/// Where the program's input goes here: kept, so the page can say what was sent.
struct Sent(Arc<Mutex<Vec<u8>>>);

impl Control for Sent {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        let mut sent = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // The last write only, and the end of it: the line under the terminal is one line.
        sent.clear();
        sent.extend_from_slice(&bytes[bytes.len().saturating_sub(24)..]);
        Ok(())
    }

    fn resize(&mut self, _cols: u16, _rows: u16) -> std::io::Result<()> {
        Ok(())
    }
}

/// The page's state: the live terminal's pane, and what was sent to its program.
pub struct TerminalPage {
    pane: Pane,
    sent: Arc<Mutex<Vec<u8>>>,
}

impl Default for TerminalPage {
    fn default() -> Self {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let mut pane = Pane::new(Terminal::canned_with_control(&bytes(), COLS, ROWS, Box::new(Sent(sent.clone()))));
        // "68 passed" in the line of the run that says how it went.
        let snap = pane.snapshot();
        if let Some(row) = (0..usize::from(snap.rows)).find(|&r| snap.row_text(r) == RESULT)
            && let Some(at) = RESULT.find(SELECTED)
        {
            let line = snap.line_of(row);
            pane.select(Pos { line, col: at as u16 }, Pos { line, col: (at + SELECTED.len() - 1) as u16 });
        }
        Self { pane, sent }
    }
}

/// The page's state, put in the kernel's slots by the live view as it mounts.
static TERMINAL: Slot<TerminalPage> = Slot::new();

fn pane_of(s: &mut App) -> &mut Pane {
    &mut s.kernel.slots.get_or_default(&TERMINAL).pane
}

/// What was last sent, as the line under the terminal says it: control characters by name
/// (`ESC [ A`, `CR`), the rest as typed.
fn said(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return NOTHING.to_owned();
    }
    let words: Vec<String> = String::from_utf8_lossy(bytes)
        .chars()
        .map(|c| match c {
            '\x1b' => "ESC".to_owned(),
            '\r' => "CR".to_owned(),
            '\t' => "TAB".to_owned(),
            '\x7f' => "DEL".to_owned(),
            c if c.is_control() => format!("^{}", (c as u8 + 64) as char),
            c => c.to_string(),
        })
        .collect();
    format!("Last sent: {}", words.join(" "))
}

/// A host the size of a terminal of `cols` by `rows` cells, with its padding, scroll bar and
/// border, on the code ground.
fn host(t: Theme, key: &str, cols: u16, rows: u16, view: El) -> El {
    let look = TermLook::new(t);
    col()
        .key(key)
        .w(f32::from(cols) * look.cell_w + 2.0 * PAD + BAR_W + 2.0 * t.hair)
        .h(f32::from(rows) * look.cell_h + 2.0 * PAD + 2.0 * t.hair)
        .radius(RADIUS.lg)
        .clip_rounded(RADIUS.lg)
        .fill(look.ground)
        .border(t.hair, t.border_muted())
        .child(view)
}

/// The live terminal, and under it what was sent to its program.
fn live(t: Theme, st: &TerminalPage) -> El {
    let view = TerminalView::new("term", &st.pane).on_pane(pane_of).label("Terminal").build(t);
    let sent = st.sent.lock().unwrap_or_else(PoisonError::into_inner).clone();
    col()
        .key("term-live")
        .gap(SPACE.sm)
        .child(host(t, "term-host", COLS, ROWS, view))
        .child(t.typeset(TextRole::Description, said(&sent)).key("term-sent"))
}

/// One cursor in a small terminal: a prompt, and the cursor `style` (a `CSI Ps SP q`).
fn cursor_tile(t: Theme, key: &str, caption: &str, style: u8, keyboard: bool) -> El {
    let mut pane = Pane::new(Terminal::canned(format!("\x1b[{style} q$ ls").as_bytes(), TILE_COLS, TILE_ROWS));
    pane.set_focused(keyboard);
    let view = TerminalView::new(key, &pane).build(t);
    col().key(format!("{key}-tile")).gap(SPACE.xs).child(t.typeset(TextRole::Label, caption).key(format!("{key}-caption"))).child(host(
        t,
        &format!("{key}-host"),
        TILE_COLS,
        TILE_ROWS,
        view,
    ))
}

fn cursors(t: Theme) -> El {
    tiles(
        "term-cursors",
        vec![
            cursor_tile(t, "term-outline", "Block, without the keyboard", 2, false),
            cursor_tile(t, "term-block", "Block, with the keyboard", 2, true),
            cursor_tile(t, "term-bar", "Bar", 6, false),
            cursor_tile(t, "term-underline", "Underline", 4, false),
        ],
    )
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let fresh;
    let st = match s.kernel.slots.try_get(&TERMINAL) {
        Some(st) => st,
        None => {
            fresh = TerminalPage::default();
            &fresh
        }
    };
    page(
        t,
        "terminal",
        "Terminal",
        "A terminal's screen: ANSI colours, wide and emoji cells, the cursor, selection and a scrollback with its bar.",
        vec![
            section(t, "section-live", "Live: scroll the run with the wheel, drag to select, click to type", live(t, st)),
            section(t, "section-cursors", "The cursor: an outline, a block, a bar, an underline", cursors(t)),
        ],
    )
}

#[cfg(test)]
mod tests;
