//! What a terminal shows, as plain data: an immutable [`Snapshot`] of the visible rows.
//!
//! Nothing here names the VT engine behind it (D2), so another engine can fill the same shape.
//! Rows are held as `Arc` and a rebuilt snapshot shares every row that did not change with the
//! one before it (`Arc::ptr_eq`), so a view can skip what it already drew.

use std::sync::Arc;

/// A cell's colour as the program set it. The view resolves it against its theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Color {
    /// The theme's foreground (for `fg`) or background (for `bg`).
    #[default]
    Default,
    /// The 256-colour palette: 0..=7 the normal colours, 8..=15 the bright ones, then the cube
    /// and the greys.
    Indexed(u8),
    /// A 24-bit colour.
    Rgb(u8, u8, u8),
    /// The dim variant of a normal colour (0..=7).
    Dim(u8),
    /// The theme's bright foreground (bold text in the default colour).
    BrightForeground,
    /// The theme's dim foreground.
    DimForeground,
    /// The cursor's own colour.
    Cursor,
}

/// A cell's text attributes, as a bit set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CellFlags(u8);

impl CellFlags {
    pub const BOLD: CellFlags = CellFlags(1);
    pub const ITALIC: CellFlags = CellFlags(1 << 1);
    /// Any underline style.
    pub const UNDERLINE: CellFlags = CellFlags(1 << 2);
    /// Foreground and background are swapped.
    pub const INVERSE: CellFlags = CellFlags(1 << 3);
    pub const DIM: CellFlags = CellFlags(1 << 4);
    pub const STRIKEOUT: CellFlags = CellFlags(1 << 5);
    /// Drawn blank (SGR 8).
    pub const HIDDEN: CellFlags = CellFlags(1 << 6);

    pub const EMPTY: CellFlags = CellFlags(0);

    /// Whether every flag of `other` is set.
    pub const fn contains(self, other: CellFlags) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub(crate) fn set(&mut self, other: CellFlags) {
        self.0 |= other.0;
    }
}

impl std::ops::BitOr for CellFlags {
    type Output = CellFlags;

    fn bitor(self, rhs: CellFlags) -> CellFlags {
        CellFlags(self.0 | rhs.0)
    }
}

/// How many columns a cell takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CellWidth {
    #[default]
    Normal,
    /// The first cell of a wide character (CJK, emoji): it holds the character.
    WideLead,
    /// The second cell of a wide character: empty, drawn by the lead.
    WideSpacer,
}

/// One grid cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    /// The character; a space for an empty cell and for a spacer.
    pub ch: char,
    /// Zero-width and combining characters that follow `ch` (empty for most cells).
    pub zerowidth: Vec<char>,
    pub fg: Color,
    pub bg: Color,
    pub flags: CellFlags,
    pub width: CellWidth,
}

impl Default for Cell {
    fn default() -> Cell {
        Cell { ch: ' ', zerowidth: Vec::new(), fg: Color::Default, bg: Color::Default, flags: CellFlags::EMPTY, width: CellWidth::Normal }
    }
}

impl Cell {
    /// The cell's text: its character and combining characters, or nothing for a spacer.
    pub fn push_text(&self, out: &mut String) {
        if self.width == CellWidth::WideSpacer {
            return;
        }
        out.push(self.ch);
        out.extend(self.zerowidth.iter());
    }
}

/// One screen row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub cells: Vec<Cell>,
    /// The line continues on the next row (it was wrapped, not ended).
    pub wrapped: bool,
}

impl Row {
    /// The row's text without its trailing spaces (a spacer adds nothing).
    pub fn text(&self) -> String {
        let mut out = String::new();
        for cell in &self.cells {
            cell.push_text(&mut out);
        }
        out.truncate(out.trim_end_matches(' ').len());
        out
    }
}

/// The cursor's shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CursorShape {
    #[default]
    Block,
    Underline,
    Bar,
    /// An outline, as an unfocused block cursor.
    HollowBlock,
}

/// Where the cursor is in the visible rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    /// The column (of a wide character, its lead cell).
    pub col: u16,
    pub row: u16,
    pub shape: CursorShape,
    /// False when the program hid it, or when scrollback hides its row.
    pub visible: bool,
}

/// The terminal modes a view needs to encode input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modes {
    /// Mode 2004: paste is wrapped in `ESC [200~` / `ESC [201~`.
    pub bracketed_paste: bool,
    /// Mode 1000: report button presses and releases.
    pub mouse_click: bool,
    /// Mode 1002: also report motion while a button is down.
    pub mouse_drag: bool,
    /// Mode 1003: report all motion.
    pub mouse_motion: bool,
    /// Mode 1006: reports use the SGR encoding.
    pub mouse_sgr: bool,
    /// Mode 1: arrow keys send `ESC O` instead of `ESC [`.
    pub app_cursor: bool,
    /// The alternate screen is shown (it has no scrollback).
    pub alt_screen: bool,
}

impl Modes {
    /// Whether the program asked for mouse reports (1000, 1002 or 1003).
    pub fn mouse_reporting(&self) -> bool {
        self.mouse_click || self.mouse_drag || self.mouse_motion
    }
}

/// A place in the whole text of the terminal, scrollback included: `line` counts from the oldest
/// row of the history (0), so it stays put while the view scrolls and while output pushes lines
/// into the history. Ordered by line, then column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    /// The row, from the oldest of the history.
    pub line: usize,
    pub col: u16,
}

/// An immutable picture of the terminal.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub cols: u16,
    pub rows: u16,
    /// The visible rows, top to bottom (`rows` of them, each `cols` cells), shared with the
    /// previous snapshot when unchanged.
    pub lines: Vec<Arc<Row>>,
    pub cursor: Cursor,
    pub title: String,
    pub modes: Modes,
    /// How many rows the view is scrolled up into the history (0 is the bottom).
    pub display_offset: usize,
    /// How many rows of scrollback there are above the screen.
    pub history: usize,
    /// Counts the snapshots built: it changes whenever the picture may have.
    pub generation: u64,
}

impl Snapshot {
    /// An empty screen, before any output.
    pub fn blank(cols: u16, rows: u16) -> Snapshot {
        let row = Arc::new(Row { cells: vec![Cell::default(); usize::from(cols)], wrapped: false });
        Snapshot {
            cols,
            rows,
            lines: vec![row; usize::from(rows)],
            cursor: Cursor { col: 0, row: 0, shape: CursorShape::Block, visible: true },
            title: String::new(),
            modes: Modes::default(),
            display_offset: 0,
            history: 0,
            generation: 0,
        }
    }

    /// The line number (see [`Pos`]) of the visible row `row`.
    pub fn line_of(&self, row: usize) -> usize {
        (self.history + row).saturating_sub(self.display_offset)
    }

    /// The visible row that shows `line`, if it is in view.
    pub fn row_of(&self, line: usize) -> Option<usize> {
        let row = (line + self.display_offset).checked_sub(self.history)?;
        (row < usize::from(self.rows)).then_some(row)
    }

    /// Row `row`'s text without trailing spaces (empty when out of range).
    pub fn row_text(&self, row: usize) -> String {
        self.lines.get(row).map(|r| r.text()).unwrap_or_default()
    }

    /// The visible text, one line per row, without trailing blank rows.
    pub fn text(&self) -> String {
        let mut lines: Vec<String> = self.lines.iter().map(|r| r.text()).collect();
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        lines.join("\n")
    }

    /// The cell at `col`, `row`.
    pub fn cell(&self, col: usize, row: usize) -> Option<&Cell> {
        self.lines.get(row)?.cells.get(col)
    }
}
