//! Code view.
//!
//! A file to read: `orcflow_editor::view::CodeView` over the `CodeDoc` the app holds.
//!
//! The first section is live: a Rust file (`queue.rs`, about 170 lines) with its numbers, its
//! syntax colours and a selection of lines already made (the imports). Press a number
//! to select its line (press it again to clear), drag over the numbers to select the lines
//! crossed, Escape while dragging puts back what was selected. Click a line and the keys move the
//! cursor line: Up, Down, Page Up, Page Down, Home and End, with Shift extending the selection,
//! Escape clearing it and the primary modifier with C copying the selected lines. A click on the
//! code selects no line: the text in it selects as text. The Wrap lines switch wraps long lines
//! anywhere (the numbers then scroll with their rows); unwrapped, the file scrolls sideways under
//! its numbers.
//!
//! The primary modifier with F (⌘F, Ctrl+F) anywhere in the live view opens the find bar over
//! its top trailing corner: what is typed is found in the file as it is typed, the matches washed
//! and the active one stronger; Enter and Shift+Enter (or the arrows) step through them, the
//! view scrolling the active one's line into sight; Escape or Close shuts the bar and puts focus
//! back on the view's line.
//!
//! The second shows what the view says in place of code, small: while the file loads, when it is
//! binary (the size the app gives), when it is not found and when reading it failed (what and why
//! as one line).
//!
//! The doc sits in a kernel slot (`CODE_VIEW`) that the view fills as it mounts (it reports the
//! lines in sight to the doc) or the first press, key or switch does: until then the page draws
//! the doc it would start with, so it needs no feature in `lib.rs`. Nothing
//! ticks by itself, so a still of the page, its golden, is at rest.
//!
//! Keys: the live view `code-view` in `code-view-host` (its parts `code-view-scroll`,
//! `code-view-rows`, `code-view-line-<n>`, `code-view-number-<n>`, `code-view-code-<n>`), the
//! switch `code-view-wrap`, the line saying what is selected `code-view-selection`, the find bar
//! `code-view-find` (its parts `code-view-find-field`, `-count`, `-previous`, `-next`, `-close`); the four
//! states `code-view-loading`, `code-view-binary`, `code-view-missing` and `code-view-failed`
//! (each in a `<key>-host`, its line `<key>-message`).

mod sample;

use orcflow_editor::doc::{CodeDoc, LineRange};
use orcflow_editor::find::{Find, FindBar, opens};
use orcflow_editor::look::CodeLook;
use orcflow_editor::view::{CodeView, row_key};
use orcflow_kernel::Slot;
use orcflow_shell::App;
use orcflow_ui::forms::Switch;
use orcflow_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use orcflow_ui::palette::Pal;
use rune::{Cx, El, KeyEvent, TextEdit, Tx, col, row};

use crate::page::{page, section, tiles};
use sample::SAMPLE;

/// The live view's height; its width is the page's text column.
const LIVE_H: f32 = 360.0;
/// A small state's size.
const STATE_W: f32 = 280.0;
const STATE_H: f32 = 88.0;
/// The file the live view shows, its name and the line its selection starts at (the imports,
/// in sight as the page opens).
const FILE: &str = "queue.rs";
const SELECTED_FROM: &str = "use std::collections";
/// How many lines the starting selection holds: the three imports.
const SELECTED_LINES: u32 = 3;
/// What the states say, as an app gives it.
const BINARY_SIZE: &str = "2.4 MB";
const FAILED_WHAT: &str = "Could not read queue.rs";
const FAILED_WHY: &str = "Permission denied";

/// The live view's key and its find bar's.
const VIEW: &str = "code-view";
const FIND_BAR: &str = "code-view-find";

/// The page's state: the doc the live view shows, and finding in it.
pub struct CodeViewPage {
    doc: CodeDoc,
    /// Whether the find bar is open, what is typed in it and what it found.
    finding: bool,
    query: TextEdit,
    find: Find,
}

impl CodeViewPage {
    /// Finds what is typed in the doc's text.
    fn search(&mut self) {
        self.find.set_query(&self.query.text, self.doc.text());
    }

    /// Scrolls the view to the active match's line, which becomes the cursor's.
    fn reveal(&mut self, tx: &mut Tx) {
        let line = self.find.active_range().zip(self.doc.lines()).map(|(m, lines)| lines.line_of(m.start));
        if let Some(line) = line {
            self.doc.scroll_to_line(VIEW, line, false, tx);
        }
    }
}

impl Default for CodeViewPage {
    fn default() -> Self {
        let mut doc = CodeDoc::with_text(FILE, SAMPLE);
        if let Some(from) = line_of(SAMPLE, SELECTED_FROM) {
            doc.set_selection(Some(LineRange { start: from, end: from + SELECTED_LINES - 1 }));
            doc.set_cursor(from);
        }
        Self { doc, finding: false, query: TextEdit::new(""), find: Find::default() }
    }
}

/// The first line (1-based) of `text` that holds `needle`.
fn line_of(text: &str, needle: &str) -> Option<u32> {
    text.lines().position(|line| line.contains(needle)).map(|i| i as u32 + 1)
}

/// The page's state, put in the kernel's slots by the first press, key or switch.
static CODE_VIEW: Slot<CodeViewPage> = Slot::new();

fn state(s: &mut App) -> &mut CodeViewPage {
    s.kernel.slots.get_or_default(&CODE_VIEW)
}

fn doc_of(s: &mut App) -> &mut CodeDoc {
    &mut state(s).doc
}

/// The live view's keys: the primary modifier with F opens the find bar, or with it open selects
/// what it holds and takes focus back to it.
fn keys(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !opens(ev) {
        return false;
    }
    let st = state(s);
    if st.finding {
        let end = st.query.text.len();
        st.query.set_selection(0, end);
        FindBar::focus(tx, FIND_BAR);
    } else {
        st.finding = true;
    }
    true
}

/// The find bar over the view's top trailing corner.
fn find_bar(t: Theme, st: &CodeViewPage) -> El {
    FindBar::new(FIND_BAR, &st.query)
        .found(&st.find)
        .on_edit(|s: &mut App| &mut state(s).query)
        .on_change(|s: &mut App, tx: &mut Tx| {
            let st = state(s);
            st.search();
            st.reveal(tx);
        })
        .on_step(|s: &mut App, forward: bool, tx: &mut Tx| {
            let st = state(s);
            st.find.step(forward);
            st.reveal(tx);
        })
        .on_close(|s: &mut App, tx: &mut Tx| {
            let st = state(s);
            st.finding = false;
            tx.focus(row_key(VIEW, st.doc.cursor()), false);
        })
        .build(t)
}

/// What the line over the view says of the selection.
fn verdict(doc: &CodeDoc) -> String {
    match doc.selection().map(|s| s.ordered()) {
        None => "No lines selected".to_owned(),
        Some((a, b)) if a == b => format!("Line {a} selected"),
        Some((a, b)) => format!("Lines {a} to {b} selected ({})", b - a + 1),
    }
}

/// The live view with its switch and its line saying what is selected, and the find bar while
/// it is open.
fn live(t: Theme, look: &CodeLook, st: &CodeViewPage) -> El {
    let doc = &st.doc;
    let wrap = Switch::new(doc.wrap())
        .label("Wrap lines")
        .on_toggle(|s: &mut App| {
            let doc = doc_of(s);
            doc.set_wrap(!doc.wrap());
        })
        .build(t.k)
        .key("code-view-wrap");
    let bar = row()
        .key("code-view-bar")
        .gap(SPACE.lg)
        .center_y()
        .child(wrap)
        .child(t.typeset(TextRole::Description, verdict(doc)).key("code-view-selection"));
    let mut view = CodeView::new(VIEW, doc).on_doc(doc_of);
    if st.finding {
        view = view.matches(st.find.matches().to_vec(), st.find.active());
    }
    let mut host = col()
        .key("code-view-host")
        .w_full()
        .h(LIVE_H)
        .radius(RADIUS.lg)
        .clip_rounded(RADIUS.lg)
        .fill(look.ground)
        .border(t.hair, t.border_muted())
        .on_key(keys)
        .child(view.build(t));
    if st.finding {
        host = host.child(find_bar(t, st));
    }
    col().key("code-view-live").w_full().gap(SPACE.sm).child(bar).child(host)
}

/// One state in its small host, over a caption.
fn small(t: Theme, look: &CodeLook, key: &str, caption: &str, doc: &CodeDoc) -> El {
    let host = col()
        .key(format!("{key}-host"))
        .w(STATE_W)
        .h(STATE_H)
        .radius(RADIUS.lg)
        .clip_rounded(RADIUS.lg)
        .fill(look.ground)
        .border(t.hair, t.border_muted())
        .child(CodeView::new(key, doc).build(t));
    col().key(format!("{key}-tile")).gap(SPACE.xs).child(t.typeset(TextRole::Label, caption).key(format!("{key}-caption"))).child(host)
}

/// The four states a doc without text shows.
fn states(t: Theme, look: &CodeLook) -> El {
    let mut loading = CodeDoc::new(FILE);
    loading.set_loading();
    let mut binary = CodeDoc::new("queue.bin");
    binary.set_binary(BINARY_SIZE);
    let mut missing = CodeDoc::new(FILE);
    missing.set_missing();
    let mut failed = CodeDoc::new(FILE);
    failed.set_failed(FAILED_WHAT, FAILED_WHY);
    tiles(
        "code-view-states",
        vec![
            small(t, look, "code-view-loading", "Loading", &loading),
            small(t, look, "code-view-binary", "Binary", &binary),
            small(t, look, "code-view-missing", "Missing", &missing),
            small(t, look, "code-view-failed", "Failed", &failed),
        ],
    )
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let look = CodeLook::new(t);
    let fresh;
    let st = match s.kernel.slots.try_get(&CODE_VIEW) {
        Some(st) => st,
        None => {
            fresh = CodeViewPage::default();
            &fresh
        }
    };
    page(
        t,
        "editor-code-view",
        "Code view",
        "A file to read: numbered lines, coloured code, a selection of lines.",
        vec![
            section(
                t,
                "section-live",
                "Live: press or drag over the numbers to select lines; click a line, then use the arrow keys",
                live(t, &look, st),
            ),
            section(t, "section-states", "In place of code: loading, binary, missing, failed", states(t, &look)),
        ],
    )
}

#[cfg(test)]
mod tests;
