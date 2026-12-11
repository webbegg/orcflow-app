//! Diffs.
//!
//! What changed in a file: [`DiffStat`]'s `+N −M` in the diff inks, a [`DiffFileHeader`] for each
//! status (A, D, M, R, one pressable and folded), and a live [`diff_view`] over a small two-file
//! diff in unified mode. The view's state is a rune-kit `DiffState` in a kernel slot ([`DIFFS`])
//! its [`Diffs`] feature registers, so the page is live: a file's header folds it, a line's
//! number selects it.

use rune::{Cx, El, col, el, row};
use sleipnir_kernel::{Feature, KernelBuilder, Slot};
use sleipnir_shell::App;
use sleipnir_ui::content::diff::{DiffFileHeader, DiffStat, DiffState, FileDiff, FileStatus, diff_view};
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section, tiles};

/// The cards' width, and the live diff's height.
const CARD_W: f32 = 560.0;
const DIFF_H: f32 = 420.0;

/// The file the diff changes, before and after.
const OLD: &str = "fn main() {\n    let name = \"world\";\n    println!(\"hello, {name}\");\n}\n";
const NEW: &str = "fn main() {\n    let name = \"Sleipnir\";\n    println!(\"hello, {name}\");\n    run();\n}\n";
/// A file the diff adds.
const ADDED: &str = "pub fn run() {\n    // nothing yet\n}\n";

/// The page's state: the diff the live view draws (both files, unified).
pub struct DiffsState {
    diff: DiffState,
}

impl Default for DiffsState {
    fn default() -> Self {
        let files = vec![FileDiff::from_texts("src/main.rs", OLD, NEW), FileDiff::between(None, Some("src/run.rs".into()), "", ADDED)];
        Self { diff: DiffState::new(files) }
    }
}

pub static DIFFS: Slot<DiffsState> = Slot::new();

/// The page's feature: its state's slot.
pub struct Diffs;

impl Feature<App> for Diffs {
    fn id(&self) -> &'static str {
        "gallery.diffs"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&DIFFS);
    }
}

fn state(s: &App) -> &DiffsState {
    s.kernel.slots.get(&DIFFS)
}

fn state_mut(s: &mut App) -> &mut DiffsState {
    s.kernel.slots.get_mut(&DIFFS)
}

/// A mock panel the piece sits in: the page's surface with a hairline edge.
fn card(t: Theme, key: &str, content: El) -> El {
    el().key(key.to_owned()).w(CARD_W).radius(RADIUS.lg).fill(t.k.c.bg_base).border(t.hair, t.border_muted()).clip_rounded(RADIUS.lg).child(content)
}

/// A piece under its caption.
fn captioned(t: Theme, key: &str, caption: &str, piece: El) -> El {
    col().key(key.to_owned()).gap(SPACE.xs).child(t.typeset(TextRole::Description, caption).key(format!("{key}-caption"))).child(piece)
}

fn stats(t: Theme) -> El {
    let sample = |key: &str, caption: &str, added, removed| captioned(t, key, caption, DiffStat::new(format!("{key}-stat"), added, removed).build(t));
    tiles(
        "diffs-stats",
        vec![
            sample("diffs-both", "Both sides", 12, 3),
            sample("diffs-added", "Only added", 48, 0),
            sample("diffs-removed", "Only removed", 0, 7),
            sample("diffs-none", "Nothing changed", 0, 0),
        ],
    )
}

fn headers(t: Theme) -> El {
    let status = |status: FileStatus, key: &str, path: &str, added, removed| DiffFileHeader::new(key, path, status).lines(added, removed);
    let list = col()
        .key("diffs-headers-list")
        .w_full()
        .child(status(FileStatus::Added, "diffs-head-added", "src/diff.rs", 64, 0).build(t))
        .child(status(FileStatus::Deleted, "diffs-head-deleted", "src/old/legacy.rs", 0, 120).build(t))
        .child(status(FileStatus::Modified, "diffs-head-modified", "crates/sleipnir-ui/src/content/diff.rs", 12, 3).build(t))
        .child(status(FileStatus::Renamed, "diffs-head-renamed", "docs/guide/intro.md", 1, 1).build(t))
        .child(status(FileStatus::Modified, "diffs-head-open", "src/lib.rs", 5, 2).expanded(true).on_press(|_: &mut App, _| {}).build(t))
        .child(status(FileStatus::Modified, "diffs-head-shut", "src/lib.rs", 5, 2).expanded(false).on_press(|_: &mut App, _| {}).build(t));
    row().key("diffs-headers").w_full().child(card(t, "diffs-headers-card", list))
}

fn live(s: &App, t: Theme) -> El {
    let view = diff_view(t, "diffs-view", |s: &App| &state(s).diff, |s: &mut App| &mut state_mut(s).diff);
    row().key("diffs-live").w_full().child(card(t, "diffs-live-card", view.build(s, t.k).h(DIFF_H)))
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "diffs",
        "Diffs",
        "What changed in a file: its header and line counts over the diff.",
        vec![
            section(t, "section-stats", "Line counts", stats(t)),
            section(t, "section-headers", "File headers: added, deleted, modified, renamed; the last two fold", headers(t)),
            section(t, "section-view", "Diff view: press a header to fold its file", live(s, t)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEF;
    use rune::Runtime;
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    /// Enough frames for the page's rows to lay out and rest.
    const SETTLE: usize = 3;

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(1.0 / 60.0);
        }
    }

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&DEF), true);
        rt.update(|s, _| views::open(s, "diffs"));
        settle(&mut rt);
        rt
    }

    fn lines(rt: &Runtime<App>, key: &str) -> Option<String> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.text)
    }

    #[test]
    fn gallery_diffs_page_shows_counts_headers_and_the_diff() {
        let rt = opened();
        for key in ["diffs-both-stat", "diffs-head-added", "diffs-head-deleted", "diffs-head-modified", "diffs-head-renamed", "diffs-view"] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        assert_eq!(lines(&rt, "diffs-both-stat-added").as_deref(), Some("+12"));
        assert_eq!(lines(&rt, "diffs-both-stat-removed").as_deref(), Some("\u{2212}3"));
    }

    #[test]
    fn gallery_diffs_view_draws_both_files_with_our_headers() {
        let rt = opened();
        assert!(shown(&rt, "diffs-view-file-0"), "the first file's header");
        assert_eq!(lines(&rt, "diffs-view-file-0-letter").as_deref(), Some("M"));
        assert_eq!(lines(&rt, "diffs-view-file-0-name").as_deref(), Some("main.rs"));
        let diff = &rt.state.kernel.slots.get(&DIFFS).diff;
        assert_eq!(diff.files().len(), 2);
        assert_eq!((diff.files()[0].additions(), diff.files()[0].deletions()), (2, 1));
    }

    #[test]
    fn gallery_diffs_a_header_press_folds_its_file() {
        let mut rt = opened();
        assert!(!rt.state.kernel.slots.get(&DIFFS).diff.collapsed(0));
        click(&mut rt, "diffs-view-file-0");
        settle(&mut rt);
        let diff = &rt.state.kernel.slots.get(&DIFFS).diff;
        assert!(diff.collapsed(0) && !diff.collapsed(1), "the first file folded, the second open");
        click(&mut rt, "diffs-view-file-0");
        assert!(!rt.state.kernel.slots.get(&DIFFS).diff.collapsed(0), "pressed again, it opens");
    }
}
