//! Editor.
//!
//! A file to edit, with where the caret is and how it is indented.
//!
//! The first example is an editable Rust file in [`Editor`] (rune-kit's `CodeEditor` on our
//! tokens: the code face, line numbers, the active line, matching brackets) with its
//! [`StatusLine`] under it ("Ln 12, Col 4 · Rust · Spaces: 4 · LF"), which follows the caret as
//! you type and move. The second is a small read-only snippet: it takes focus and a selection and
//! Copy, and refuses every edit.
//!
//! The state sits in the kernel slot `EDIT`, which the first focus or keystroke fills: until then
//! the page draws its start values, so it needs no feature in `lib.rs`. At rest (its golden) the
//! caret is at the top of the file, which is not focused.
//!
//! Keys: the editor `edit-editor`, its status line `edit-status` (parts `edit-status-position`,
//! `-language`, `-indent`, `-ending`) and the read-only snippet `edit-small`.

use rune::{Cx, El, TextEdit, col};
use sleipnir_editor::editor::{Editor, Indent, StatusLine};
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_ui::foundations::{SPACE, Theme};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// The demo's width: a column as wide as a file reads comfortably.
const DEMO_W: f32 = 640.0;
/// The editable file's height: fourteen lines of code, scrolling inside past them.
const FILE_H: f32 = 14.0 * sleipnir_editor::look::LINE_H + 2.0 * PAD_Y;
/// The room the editor keeps above and below its lines, as rune-kit lays them out.
const PAD_Y: f32 = 8.0;
/// The snippet's lines.
const SNIPPET_ROWS: usize = 3;
/// How the file is indented, as the status line says.
const INDENT: usize = 4;
/// The status line's inset, so its words stand under the code's.
const STATUS_PX: f32 = SPACE.sm;

/// The file the first editor opens: about forty lines of Rust.
const FILE: &str = "//! A small inventory, to read and edit.

use std::collections::HashMap;

#[derive(Debug, Clone)]
struct Item {
    name: String,
    count: u32,
}

struct Inventory {
    items: HashMap<String, Item>,
}

impl Inventory {
    fn new() -> Self {
        Self { items: HashMap::new() }
    }

    fn add(&mut self, name: &str, count: u32) {
        let item = self.items.entry(name.to_owned()).or_insert(Item {
            name: name.to_owned(),
            count: 0,
        });
        item.count += count;
    }

    fn total(&self) -> u32 {
        self.items.values().map(|item| item.count).sum()
    }
}

fn main() {
    let mut stock = Inventory::new();
    stock.add(\"bolts\", 120);
    stock.add(\"nuts\", 80);
    stock.add(\"bolts\", 30);
    println!(\"{} parts\", stock.total());
}
";

/// The read-only snippet.
const SNIPPET: &str = "fn greet(name: &str) -> String {
    format!(\"Hello, {name}!\")
}";

/// The page's state: the file being edited and the snippet.
pub struct EditState {
    file: TextEdit,
    snippet: TextEdit,
}

impl Default for EditState {
    fn default() -> Self {
        let mut file = TextEdit::new(FILE);
        file.set_caret(0);
        Self { file, snippet: TextEdit::new(SNIPPET) }
    }
}

/// The page's state, put in the kernel's slots by the first focus or keystroke.
static EDIT: Slot<EditState> = Slot::new();

fn state(s: &mut App) -> &mut EditState {
    s.kernel.slots.get_or_default(&EDIT)
}

/// The editable file with its status line under it.
fn file(t: Theme, st: &EditState) -> El {
    let editor = Editor::new("edit-editor", &st.file)
        .language("rust")
        .label("Inventory source")
        .height(FILE_H)
        .on_edit(|s: &mut App| &mut state(s).file)
        .build(t);
    let status = StatusLine::of("edit-status", &st.file).language(Some("Rust")).indent(Indent::Spaces, INDENT).build(t);
    col().key("edit-demo").w_full().max_w(DEMO_W).gap(SPACE.xs).child(editor).child(col().w_full().px(STATUS_PX).child(status))
}

/// The read-only snippet.
fn snippet(t: Theme, st: &EditState) -> El {
    let editor = Editor::new("edit-small", &st.snippet)
        .language("rust")
        .label("Read-only snippet")
        .read_only(true)
        .rows(SNIPPET_ROWS)
        .on_edit(|s: &mut App| &mut state(s).snippet)
        .build(t);
    col().key("edit-snippet").w_full().max_w(DEMO_W).child(editor)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let start;
    let st = match s.kernel.slots.try_get(&EDIT) {
        Some(st) => st,
        None => {
            start = EditState::default();
            &start
        }
    };
    page(
        t,
        "editor-editor",
        "Editor",
        "A file to edit, with where the caret is and how it is indented.",
        vec![
            section(t, "section-file", "Live: type, move the caret or select, and the status line follows", file(t, st)),
            section(t, "section-snippet", "Read only: it takes focus and a selection, and refuses edits", snippet(t, st)),
        ],
    )
}

#[cfg(test)]
mod tests;
