//! Code view.
//!
//! A file to read: `orcflow_editor::view::CodeView` over the `CodeDoc` the app holds.
//!
//! The first section is live: a Rust file (`queue.rs`, about 170 lines) with its numbers, its
//! syntax colours and a selection of lines already made (the function `backoff`). Press a number
//! to select its line (press it again to clear), drag over the numbers to select the lines
//! crossed, Escape while dragging puts back what was selected. Click a line and the keys move the
//! cursor line: Up, Down, Page Up, Page Down, Home and End, with Shift extending the selection,
//! Escape clearing it and the primary modifier with C copying the selected lines. A click on the
//! code selects no line: the text in it selects as text. The Wrap lines switch wraps long lines
//! anywhere (the numbers then scroll with their rows); unwrapped, the file scrolls sideways under
//! its numbers.
//!
//! The second shows what the view says in place of code, small: while the file loads, when it is
//! binary (the size the app gives), when it is not found and when reading it failed (what and why
//! as one line).
//!
//! The doc sits in a kernel slot (`CODE_VIEW`) that the first press, key or switch fills: until
//! then the page draws the doc it would start with, so it needs no feature in `lib.rs`. Nothing
//! ticks by itself, so a still of the page, its golden, is at rest.
//!
//! Keys: the live view `code-view` in `code-view-host` (its parts `code-view-scroll`,
//! `code-view-rows`, `code-view-line-<n>`, `code-view-number-<n>`, `code-view-code-<n>`), the
//! switch `code-view-wrap`, the line saying what is selected `code-view-selection`; the four
//! states `code-view-loading`, `code-view-binary`, `code-view-missing` and `code-view-failed`
//! (each in a `<key>-host`, its line `<key>-message`).

mod sample;

use orcflow_editor::doc::{CodeDoc, LineRange};
use orcflow_editor::look::CodeLook;
use orcflow_editor::view::CodeView;
use orcflow_kernel::Slot;
use orcflow_shell::App;
use orcflow_ui::forms::Switch;
use orcflow_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use orcflow_ui::palette::Pal;
use rune::{Cx, El, col, row};

use crate::page::{page, section, tiles};
use sample::SAMPLE;

/// The live view's height; its width is the page's text column.
const LIVE_H: f32 = 360.0;
/// A small state's size.
const STATE_W: f32 = 280.0;
const STATE_H: f32 = 88.0;
/// The file the live view shows, its name and the line its selection starts at (the function).
const FILE: &str = "queue.rs";
const SELECTED_FROM: &str = "pub fn backoff";
/// How many lines the starting selection holds: the function's four.
const SELECTED_LINES: u32 = 4;
/// What the states say, as an app gives it.
const BINARY_SIZE: &str = "2.4 MB";
const FAILED_WHAT: &str = "Could not read queue.rs";
const FAILED_WHY: &str = "Permission denied";

/// The page's state: the doc the live view shows.
pub struct CodeViewPage {
    doc: CodeDoc,
}

impl Default for CodeViewPage {
    fn default() -> Self {
        let mut doc = CodeDoc::with_text(FILE, SAMPLE);
        if let Some(from) = line_of(SAMPLE, SELECTED_FROM) {
            doc.set_selection(Some(LineRange { start: from, end: from + SELECTED_LINES - 1 }));
            doc.set_cursor(from);
        }
        Self { doc }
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

/// What the line over the view says of the selection.
fn verdict(doc: &CodeDoc) -> String {
    match doc.selection().map(|s| s.ordered()) {
        None => "No lines selected".to_owned(),
        Some((a, b)) if a == b => format!("Line {a} selected"),
        Some((a, b)) => format!("Lines {a} to {b} selected ({})", b - a + 1),
    }
}

/// The live view with its switch and its line saying what is selected.
fn live(t: Theme, look: &CodeLook, doc: &CodeDoc) -> El {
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
    let view = CodeView::new("code-view", doc).on_doc(doc_of).build(t);
    let host = col()
        .key("code-view-host")
        .w_full()
        .h(LIVE_H)
        .radius(RADIUS.lg)
        .clip_rounded(RADIUS.lg)
        .fill(look.ground)
        .border(t.hair, t.border_muted())
        .child(view);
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
                live(t, &look, &st.doc),
            ),
            section(t, "section-states", "In place of code: loading, binary, missing, failed", states(t, &look)),
        ],
    )
}

#[cfg(test)]
mod tests;
