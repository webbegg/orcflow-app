//! [`Pane`]: what the app holds for one terminal on screen: the [`Terminal`], the selection, the
//! pointer's gesture and the rows it has shaped. The view reads it, and the view's handlers
//! change it through the app's state (`TerminalView::on_pane`).
//!
//! Everything a handler does is a method here taking plain values (a cell, a delta, the
//! modifiers), so the input rules are tested without a window, and through one for the wiring.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use rune::{KeyEvent, Mods};

use crate::input::{Action, Button, Report, encode_key, encode_mouse, encode_paste};
use crate::rows::RowCache;
use crate::select::{LINE_END, Selection, word_at};
use crate::snapshot::{Pos, Snapshot};
use crate::terminal::{Command, TermEvent, Terminal};

/// How far the pointer must travel with the button down before a press becomes a selection.
const DRAG_SLOP: f32 = 3.0;
/// The most reports one turn of the wheel sends, and the most arrow keys on the alternate screen.
const WHEEL_REPORTS: usize = 10;
const WHEEL_ARROWS: usize = 50;
/// How many lines a notch of a mouse wheel scrolls.
pub const LINES_PER_NOTCH: f32 = 3.0;

/// What the pointer's button is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    Idle,
    /// Down on a cell: a selection starts once it moves.
    Pending(Pos),
    /// Selecting: moving grows the selection.
    Selecting,
    /// The program has the mouse: this button is held, and moves are reported.
    Reporting(Button),
}

/// A pointer gesture's phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
}

/// One event of a pointer gesture over the grid.
#[derive(Clone, Copy, Debug)]
pub struct Gesture {
    pub phase: Phase,
    pub button: Button,
    /// The pointer in points from the grid's top left.
    pub x: f32,
    pub y: f32,
    /// How far the pointer has gone since the press, in points.
    pub travel: f32,
    /// Which click of a run this press is: 1, then 2 and 3.
    pub clicks: u32,
    pub mods: Mods,
}

/// A terminal on screen. Hold one in the app's state and give it to a
/// [`TerminalView`](crate::TerminalView).
pub struct Pane {
    term: Terminal,
    selection: Option<Selection>,
    press: Press,
    focused: bool,
    /// The wheel's fraction of a line not yet turned into one.
    wheel_rest: f32,
    /// One cell in points, as the view last drew it.
    cell: Rc<Cell<(f32, f32)>>,
    /// Whether Alt (Option) sends Escape and the key, as Meta does, rather than what the layout
    /// types with it. On by default.
    option_as_meta: bool,
    /// The size in cells the view last asked the terminal for.
    fitted: (u16, u16),
    rows: Rc<RefCell<RowCache>>,
}

impl Pane {
    pub fn new(term: Terminal) -> Pane {
        let snap = term.snapshot();
        Pane {
            fitted: (snap.cols, snap.rows),
            term,
            selection: None,
            press: Press::Idle,
            focused: false,
            wheel_rest: 0.0,
            cell: Rc::new(Cell::new((8.0, 16.0))),
            option_as_meta: true,
            rows: Rc::default(),
        }
    }

    pub fn terminal(&self) -> &Terminal {
        &self.term
    }

    /// The latest picture of the terminal.
    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.term.snapshot()
    }

    /// The title and bell events since the last call (and the end of the program's output).
    pub fn take_events(&self) -> Vec<TermEvent> {
        self.term.take_events()
    }

    /// Whether the terminal has the keyboard.
    pub fn focused(&self) -> bool {
        self.focused
    }

    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    pub(crate) fn rows(&self) -> Rc<RefCell<RowCache>> {
        self.rows.clone()
    }

    /// The cell size the view draws, shared so the view can say what it measured.
    pub(crate) fn cell_handle(&self) -> Rc<Cell<(f32, f32)>> {
        self.cell.clone()
    }

    /// Whether Option (Alt) is Meta: it sends Escape and the key, so Option+B is a word back in
    /// a shell. Off, it types what the layout makes of it. Matters on macOS only.
    pub fn set_option_as_meta(&mut self, on: bool) {
        self.option_as_meta = on;
    }

    pub fn option_as_meta(&self) -> bool {
        self.option_as_meta
    }

    pub(crate) fn selection(&self) -> Option<Selection> {
        self.selection
    }

    // --- size ---

    /// Makes the terminal as many cells as fit `w` by `h` points, the area the cells are drawn in.
    pub fn fit(&mut self, w: f32, h: f32) {
        let (cw, ch) = self.cell.get();
        // A hair over, so an area of exactly n cells (n times a width) does not come to n - 1.
        let cols = (w / cw + 1e-3).floor().clamp(2.0, 500.0) as u16;
        let rows = (h / ch + 1e-3).floor().clamp(1.0, 300.0) as u16;
        if (cols, rows) != self.fitted {
            // Lines reflow when the width changes, and a selection no longer names the same text;
            // with the same width only the rows move between the screen and the history, and it does.
            if cols != self.fitted.0 {
                self.selection = None;
            }
            self.fitted = (cols, rows);
            self.term.resize(cols, rows).ok();
        }
    }

    // --- keyboard ---

    /// Sends bytes the user typed: the selection goes, a view scrolled into the history comes back
    /// to the screen, as in every terminal.
    fn type_in(&mut self, bytes: &[u8]) {
        self.selection = None;
        if self.snapshot().display_offset > 0 {
            self.term.command(Command::ScrollToBottom);
        }
        self.term.write(bytes).ok();
    }

    /// Sends a key press to the program. False when the key is not one a program is sent.
    pub fn press_key(&mut self, ev: &KeyEvent) -> bool {
        match encode_key(ev, &self.snapshot().modes) {
            Some(bytes) => {
                self.type_in(&bytes);
                true
            }
            None => false,
        }
    }

    /// Pastes `text`: bracketed while the program has mode 2004 set.
    pub fn paste(&mut self, text: &str) {
        let bytes = encode_paste(text, self.snapshot().modes.bracketed_paste);
        if !bytes.is_empty() {
            self.type_in(&bytes);
        }
    }

    // --- scrolling ---

    /// Scrolls the view `lines` up into the history (negative: down).
    pub fn scroll(&mut self, lines: i32) {
        self.term.command(Command::Scroll(lines));
    }

    /// Scrolls the view to `offset` lines up in the history (0 is the screen).
    pub fn scroll_to(&mut self, offset: usize) {
        self.term.command(Command::ScrollTo(offset));
    }

    // --- selection ---

    /// The selected text, if anything is selected.
    pub fn selected_text(&self) -> Option<String> {
        let sel = self.selection?;
        let text = self.term.text_between(sel.start(), sel.end());
        (!text.is_empty()).then_some(text)
    }

    pub fn clear_selection(&mut self) {
        self.selection = None;
    }

    /// Selects from `from` to `to` (cells of the whole text, scrollback included).
    pub fn select(&mut self, from: Pos, to: Pos) {
        self.selection = Some(Selection::new(from, to));
    }

    // --- pointer ---

    /// The cell under a point of the grid, clamped to the screen, and its place in the text.
    fn cell_at(&self, snap: &Snapshot, x: f32, y: f32) -> (u16, u16, Pos) {
        let (cw, ch) = self.cell.get();
        let col = ((x / cw).floor().max(0.0) as usize).min(usize::from(snap.cols).saturating_sub(1)) as u16;
        let row = ((y / ch).floor().max(0.0) as usize).min(usize::from(snap.rows).saturating_sub(1));
        (col, row as u16, Pos { line: snap.line_of(row), col })
    }

    /// Tells the program of a mouse event, if it asked to hear it. True when it was sent.
    fn report(&self, snap: &Snapshot, action: Action, button: Button, cell: (u16, u16), mods: Mods) -> bool {
        let report = Report { action, button, col: cell.0, row: cell.1, alt: mods.alt, ctrl: mods.ctrl };
        match encode_mouse(&report, &snap.modes) {
            Some(bytes) => {
                self.term.write(&bytes).ok();
                true
            }
            None => false,
        }
    }

    /// A press, a move with it held, or its release. While the program asks for the mouse it
    /// gets the event (Shift keeps it for selecting); otherwise the left button selects, a
    /// double click a word and a triple one a line.
    pub fn drag(&mut self, g: Gesture) {
        let Gesture { phase, button, x, y, travel, clicks, mods } = g;
        let snap = self.snapshot();
        let (col, row, at) = self.cell_at(&snap, x, y);
        let reporting = snap.modes.mouse_reporting() && !mods.shift;
        match (phase, self.press) {
            (Phase::Down, _) if reporting => {
                self.press = Press::Reporting(button);
                self.report(&snap, Action::Press, button, (col, row), mods);
            }
            (Phase::Down, _) if button == Button::Left => {
                self.selection = None;
                self.press = Press::Pending(at);
                if clicks >= 2 {
                    let line = &snap.lines[usize::from(row)];
                    let (from, to) = if clicks == 2 { word_at(line, col) } else { (0, LINE_END) };
                    self.selection = Some(Selection::new(Pos { col: from, ..at }, Pos { col: to, ..at }));
                    self.press = Press::Selecting;
                }
            }
            (Phase::Move, Press::Reporting(held)) => {
                self.report(&snap, Action::Motion, held, (col, row), mods);
            }
            (Phase::Move, Press::Pending(from)) if travel > DRAG_SLOP || from != at => {
                self.selection = Some(Selection::new(from, at));
                self.press = Press::Selecting;
            }
            (Phase::Move, Press::Selecting) => {
                if let Some(sel) = &mut self.selection {
                    sel.extend_to(at);
                }
            }
            (Phase::Up, Press::Reporting(held)) => {
                self.report(&snap, Action::Release, held, (col, row), mods);
                self.press = Press::Idle;
            }
            (Phase::Up, _) => self.press = Press::Idle,
            _ => {}
        }
    }

    /// The pointer moved over the grid with no button down: reported only to a program that
    /// asked for all motion (mode 1003).
    pub fn hover(&mut self, x: f32, y: f32, mods: Mods) {
        let snap = self.snapshot();
        if snap.modes.mouse_motion && !mods.shift {
            let (col, row, _) = self.cell_at(&snap, x, y);
            self.report(&snap, Action::Motion, Button::None, (col, row), mods);
        }
    }

    /// The secondary button went down and up at `x`, `y`: the program hears both, if it listens.
    /// True when it did.
    pub fn secondary(&mut self, x: f32, y: f32, mods: Mods) -> bool {
        let snap = self.snapshot();
        if !snap.modes.mouse_reporting() || mods.shift {
            return false;
        }
        let (col, row, _) = self.cell_at(&snap, x, y);
        self.report(&snap, Action::Press, Button::Right, (col, row), mods);
        self.report(&snap, Action::Release, Button::Right, (col, row), mods);
        true
    }

    /// The wheel turned `lines` lines (positive: content moves down, older lines come into
    /// view) at `x`, `y`. A program that asked for the mouse hears it as button 4 and 5 presses
    /// (Shift keeps the wheel for scrolling); on the alternate screen, which has no history,
    /// it is arrow keys; else the view scrolls into the history. True when the wheel was used.
    pub fn wheel(&mut self, lines: f32, x: f32, y: f32, mods: Mods) -> bool {
        self.wheel_rest += lines;
        let whole = self.wheel_rest.trunc();
        self.wheel_rest -= whole;
        let n = whole as i32;
        if n == 0 {
            return true;
        }
        let snap = self.snapshot();
        let count = n.unsigned_abs() as usize;
        if snap.modes.mouse_reporting() && !mods.shift {
            let (col, row, _) = self.cell_at(&snap, x, y);
            let button = if n > 0 { Button::WheelUp } else { Button::WheelDown };
            for _ in 0..count.min(WHEEL_REPORTS) {
                self.report(&snap, Action::Press, button, (col, row), mods);
            }
        } else if snap.modes.alt_screen {
            let key = if n > 0 { rune::Key::Up } else { rune::Key::Down };
            let ev = KeyEvent { key, mods: Mods::default() };
            if let Some(bytes) = encode_key(&ev, &snap.modes) {
                self.term.write(&bytes.repeat(count.min(WHEEL_ARROWS))).ok();
            }
        } else {
            self.term.command(Command::Scroll(n));
        }
        true
    }
}
