//! Diff.
//!
//! What changed, to review: a three-file diff (a modified file whose unchanged stretches fold,
//! an added file and a renamed one) in [`DiffViewer`], with [`DiffToolbar`] above it (Unified
//! or Split, wrap, which file is in sight with Previous and Next, collapse or expand every file)
//! and line comments: "+" by a hovered line's numbers opens a [`CommentComposer`] under it, and
//! a saved comment shows as a [`CommentCard`]. The page starts with one comment saved, so its
//! still (the golden) shows a card. The primary modifier with F opens a [`FindBar`] over the
//! diff, under its pinned header: a [`DiffFind`] searches the hunks' lines, the viewer washes
//! the matches and each step scrolls to the active one (the scene `editor-diff-find` draws it
//! open on `port`).
//!
//! The state is in a kernel slot ([`DIFF`]) its [`DiffDemo`] feature registers: rune-kit builds
//! the diff's rows from the app's state as they scroll in, so the slot is there from the start.
//!
//! Keys: the toolbar `diff-bar` (its parts `diff-bar-unified`, `-split`, `-wrap`, `-position`,
//! `-previous`, `-next`, `-fold`), the viewer `diff-view` (its rows `diff-view-rows`, its file
//! headers `diff-view-file-<i>`, the active match `diff-view-found`), a saved comment
//! `diff-comment-<id>`, the composer `diff-composer` and the find bar `diff-find`.

use rune::{Cx, El, KeyEvent, TextEdit, Tx, col, el};
use sleipnir_editor::diff::comments::{CommentCard, CommentComposer, Comments, is_draft};
use sleipnir_editor::diff::find::DiffFind;
use sleipnir_editor::diff::toolbar::{DiffToolbar, FileInSight, all_collapsed, set_all_collapsed, step_file};
use sleipnir_editor::diff::viewer::DiffViewer;
use sleipnir_editor::diff::{Annotation, DiffState, FileDiff, LineRange, LineRef, Side};
use sleipnir_editor::find::{FindBar, opens};
use sleipnir_kernel::{Feature, KernelBuilder, Slot};
use sleipnir_shell::App;
use sleipnir_ui::foundations::{RADIUS, SPACE, Theme};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// The demo's width, and the diff's height under its toolbar.
const DEMO_W: f32 = 720.0;
const DIFF_H: f32 = 520.0;
/// The viewer's key: its focus stop.
const VIEW: &str = "diff-view";
/// The find bar's key.
const FIND_BAR: &str = "diff-find";
/// How far below the diff's pinned header the find bar floats.
const FIND_GAP: f32 = SPACE.xs;
/// The line of the modified file the starting comment is on.
const COMMENTED_LINE: u32 = 12;
/// The starting comment.
const COMMENT: &str = "Keep the default port in one place: the config reads it too.";

/// The modified file, before and after: changes near the top and the bottom, a long unchanged
/// stretch between them that folds.
fn server(after: bool) -> String {
    let mut lines = vec![
        "use std::net::SocketAddr;".to_owned(),
        String::new(),
        "/// Where the server listens.".to_owned(),
        if after { "pub struct Server { addr: SocketAddr, workers: usize }" } else { "pub struct Server { addr: SocketAddr }" }.to_owned(),
        String::new(),
        "impl Server {".to_owned(),
        "    pub fn new(addr: SocketAddr) -> Self {".to_owned(),
        if after { "        Self { addr, workers: 4 }" } else { "        Self { addr }" }.to_owned(),
        "    }".to_owned(),
        String::new(),
        "    pub fn port(&self) -> u16 {".to_owned(),
        if after { "        self.addr.port().max(DEFAULT_PORT)" } else { "        self.addr.port()" }.to_owned(),
        "    }".to_owned(),
    ];
    lines.extend((1..=40).map(|i| format!("    // route {i}: handled by the router")));
    lines.push(
        if after {
            "    pub fn run(&self) -> std::io::Result<()> { self.serve(self.workers) }"
        } else {
            "    pub fn run(&self) -> std::io::Result<()> { self.serve(1) }"
        }
        .to_owned(),
    );
    lines.push("}".to_owned());
    if after {
        lines.push(String::new());
        lines.push("const DEFAULT_PORT: u16 = 8080;".to_owned());
    }
    lines.join("\n") + "\n"
}

/// The added file.
const ROUTES: &str = "pub fn routes() -> Vec<&'static str> {\n    vec![\"/\", \"/health\"]\n}\n";
/// The renamed file, before and after.
const CONFIG_OLD: &str = "[server]\nport = 8080\n";
const CONFIG_NEW: &str = "[server]\nport = 8080\nworkers = 4\n";

/// The page's state: the diff, its comments and the composer's text, the file in sight, and
/// the find bar (whether it is open, its query and what it finds).
pub struct DiffPage {
    diff: DiffState,
    comments: Comments,
    draft: TextEdit,
    visible: FileInSight,
    finding: bool,
    query: TextEdit,
    find: DiffFind,
}

impl Default for DiffPage {
    fn default() -> Self {
        let files = vec![
            FileDiff::from_texts("src/server.rs", &server(false), &server(true)),
            FileDiff::between(None, Some("src/routes.rs".into()), "", ROUTES),
            FileDiff::between(Some("server.toml".into()), Some("config/server.toml".into()), CONFIG_OLD, CONFIG_NEW),
        ];
        let mut page = Self {
            diff: DiffState::new(files),
            comments: Comments::new(),
            draft: TextEdit::default(),
            visible: FileInSight::default(),
            finding: false,
            query: TextEdit::default(),
            find: DiffFind::default(),
        };
        let line = LineRef::new(Side::New, COMMENTED_LINE);
        page.comments.add(LineRange::line(0, line), COMMENT);
        page.sync();
        page
    }
}

impl DiffPage {
    /// Hands the diff the comments' annotations, after any change to them.
    fn sync(&mut self) {
        self.comments.annotate(&mut self.diff);
    }

    /// Searches the diff for the query in the bar's field.
    fn search(&mut self) {
        self.find.set_query(&self.query.text, &self.diff);
    }

    /// Scrolls to the active match, opening its file if it is folded.
    fn reveal(&mut self, tx: &mut Tx) {
        if let Some((file, at)) = self.find.active_line() {
            self.visible.jump(file);
            self.diff.scroll_to_line(file, at, tx);
        }
    }
}

/// Opens the find bar searching for `query`, its first match from the file in sight active: the
/// scene `editor-diff-find`.
pub fn open_find(s: &mut App, query: &str) {
    let st = state_mut(s);
    st.finding = true;
    st.query = TextEdit::new(query);
    st.search();
    st.find.near(st.visible.file());
}

/// The primary modifier with F, over the diff or its bar: opens the bar, or with it open selects
/// its query and gives its field focus again.
fn find_keys(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !opens(ev) {
        return false;
    }
    let st = state_mut(s);
    if st.finding {
        let end = st.query.text.len();
        st.query.set_selection(0, end);
        FindBar::focus(tx, FIND_BAR);
    } else {
        // A query kept from the last time finds again, from the file in sight.
        st.finding = true;
        st.search();
        st.find.near(st.visible.file());
        st.reveal(tx);
    }
    true
}

/// The find bar, while open, floating under the diff's pinned header.
fn find_bar(t: Theme, st: &DiffPage) -> El {
    FindBar::new(FIND_BAR, &st.query)
        .top(sleipnir_ui::content::diff::HEIGHT + FIND_GAP)
        .found(st.find.find())
        .on_edit(|s: &mut App| &mut state_mut(s).query)
        .on_change(|s: &mut App, tx: &mut Tx| {
            let st = state_mut(s);
            st.search();
            st.reveal(tx);
        })
        .on_step(|s: &mut App, forward: bool, tx: &mut Tx| {
            let st = state_mut(s);
            st.find.step(forward);
            st.reveal(tx);
        })
        .on_close(|s: &mut App, tx: &mut Tx| {
            state_mut(s).finding = false;
            tx.focus(VIEW, true);
        })
        .build(t)
}

pub static DIFF: Slot<DiffPage> = Slot::new();

/// The page's feature: its state's slot.
pub struct DiffDemo;

impl Feature<App> for DiffDemo {
    fn id(&self) -> &'static str {
        "gallery.editor-diff"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&DIFF);
    }
}

fn state(s: &App) -> &DiffPage {
    s.kernel.slots.get(&DIFF)
}

fn state_mut(s: &mut App) -> &mut DiffPage {
    s.kernel.slots.get_mut(&DIFF)
}

fn toolbar(t: Theme, st: &DiffPage) -> El {
    DiffToolbar::new("diff-bar")
        .mode(st.diff.mode())
        .wrap(st.diff.wrap())
        .file(st.visible.file(), st.diff.files().len())
        .all_collapsed(all_collapsed(&st.diff))
        .on_mode(|s: &mut App, mode, _: &mut Tx| state_mut(s).diff.set_mode(mode))
        .on_wrap(|s: &mut App, wrap, _: &mut Tx| state_mut(s).diff.set_wrap(wrap))
        .on_file(|s: &mut App, forward, tx: &mut Tx| {
            let st = state_mut(s);
            if let Some(to) = step_file(st.visible.file(), st.diff.files().len(), forward) {
                st.visible.jump(to);
                st.diff.scroll_to_file(to, tx);
            }
        })
        .on_fold_all(|s: &mut App, collapse, _: &mut Tx| set_all_collapsed(&mut state_mut(s).diff, collapse))
        .build(t)
}

/// Focus goes back to the diff's stop once the composer or a card it was in has gone.
fn back_to_diff(tx: &mut Tx) {
    tx.focus_when_shown(VIEW, false);
}

/// What the diff shows under an annotated line: the draft's composer, or a saved comment.
fn annotation(t: Theme, s: &App, a: &Annotation) -> El {
    let st = state(s);
    if let Some(draft) = st.comments.draft().filter(|_| is_draft(&a.id)) {
        return CommentComposer::new("diff-composer", draft.range, &st.draft)
            .on_edit(|s: &mut App| &mut state_mut(s).draft)
            .on_save(|s: &mut App, tx: &mut Tx| {
                let st = state_mut(s);
                if let Some(draft) = st.comments.draft() {
                    st.comments.add(draft.range, &st.draft.text);
                }
                st.comments.close();
                st.sync();
                back_to_diff(tx);
            })
            .on_cancel(|s: &mut App, tx: &mut Tx| {
                let st = state_mut(s);
                st.comments.close();
                st.sync();
                back_to_diff(tx);
            })
            .build(t);
    }
    match st.comments.get(&a.id) {
        Some(comment) => CommentCard::new(format!("diff-comment-{}", a.id), comment)
            .on_delete(|s: &mut App, id: &str, tx: &mut Tx| {
                let st = state_mut(s);
                st.comments.remove(id);
                st.sync();
                back_to_diff(tx);
            })
            .build(t),
        None => el(),
    }
}

fn review(s: &App, t: Theme) -> El {
    // The annotation closure outlives `t`: it keeps the palette by value (a `Pal` is `Copy`).
    let (p, k, hair, density) = (*t.p, t.k, t.hair, t.density);
    let viewer = DiffViewer::new(VIEW, |s: &App| &state(s).diff, |s: &mut App| &mut state_mut(s).diff)
        .on_comment(|s: &mut App, range: LineRange, _: &mut Tx| {
            let st = state_mut(s);
            // A draft already open keeps what was typed in it, moved to the new lines.
            if st.comments.draft().is_none() {
                st.draft = TextEdit::default();
            }
            st.comments.open(range);
            st.sync();
        })
        .on_visible_file(|s: &mut App, file| state_mut(s).visible.seen(file))
        .annotation(move |s: &App, a: &Annotation| annotation(Theme { p: &p, k, hair, density }, s, a));
    let st = state(s);
    let viewer = if st.finding { viewer.find(|s: &App| &state(s).find) } else { viewer };
    let mut frame = el()
        .key("diff-frame")
        .w_full()
        .h(DIFF_H)
        .radius(RADIUS.lg)
        .border(t.hair, t.border_muted())
        .clip_rounded(RADIUS.lg)
        .on_key(find_keys)
        .child(viewer.build(s, t));
    if st.finding {
        frame = frame.child(find_bar(t, st));
    }
    col().key("diff-demo").w(DEMO_W).gap(SPACE.sm).child(toolbar(t, st)).child(frame)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "editor-diff",
        "Diff",
        "What changed, to review: lay it out, step through its files and comment on its lines.",
        vec![section(
            t,
            "section-review",
            "Live: + by a line's numbers comments; j, k, ] and [ step through hunks and files; ⌘F or Ctrl+F finds",
            review(s, t),
        )],
    )
}

#[cfg(test)]
mod tests;
