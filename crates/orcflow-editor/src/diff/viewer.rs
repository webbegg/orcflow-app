//! `DiffViewer`: rune-kit's diff view on our tokens, one focus stop (T89).
//!
//! ```ignore
//! DiffViewer::new("review", |s: &App| &s.diff, |s: &mut App| &mut s.diff)
//!     .on_comment(|s: &mut App, lines, _| s.compose(lines))
//!     .annotation(|s: &App, a| comment_card(s, &a.id))
//!     .build(s, t)
//! ```
//!
//! The app keeps a [`DiffState`] (the files, the mode, wrap, which are folded, the selection);
//! this draws it. It is `orcflow_ui::content::diff::diff_view` (our `DiffFileHeader` for each
//! file) with what an app that reviews changes wants on top:
//!
//! - the folded unchanged lines as [`FoldRow::LineInfo`] rows ("12 unmodified lines");
//! - every [`DiffLabel`] rune-kit names on screen or for assistive technology in the app's
//!   language ([`label`], `editor.diff.view.*`); a label rune-kit adds later is `None` there, so
//!   its English shows until a string is added;
//! - our scroll bar, the one [`CodeView`](crate::view::CodeView) has;
//! - one focus stop, and the keys of rune-kit's [`DiffState::key`] on it;
//! - with [`find`](DiffViewer::find), a [`DiffFind`]'s matches washed in the code view's
//!   [`CodeLook`] colours (the active one stronger, and keyed `<key>-found`), through rune-kit's
//!   `DiffView::text_highlights` (anomalyco/rune#4319). The app opens a `FindBar` over the
//!   viewer and scrolls to each match (`DiffState::scroll_to_line`; see `crate::diff::find`).
//!
//! # Why it takes the state's type
//!
//! Like `diff_view`, `DiffViewer<S>` is generic over the app's state `S`: rune-kit builds the
//! rows lazily from that state as they scroll into view (`DiffView::build(&S)`), so the viewer
//! needs the two accessors, and `.build(s, t)` takes the app's state, not a snapshot. This is
//! the one exception to the components' stateless `.build(t)`; the diff state itself stays
//! the app's.
//!
//! # The focus stop
//!
//! The whole viewer is one Tab stop: a `group` named `t!("editor.diff.view.label")` ("Changes")
//! around the list, keyed `<key>`, focusable, with the library's focus ring inside its edge.
//! Keys on it go to [`DiffState::key`]: `j` and `k` move between hunks, `]` and `[` between
//! files, Escape clears the line selection and the primary modifier with C copies the selected
//! lines. rune-kit scopes them: they also work from a control inside the diff that passes them
//! on (a file's header), but not from a text field or from inside an annotation (a comment's
//! card or composer), where only the copy does. What is not taken bubbles to the app's own
//! handlers. The header rows, the fold rows' buttons and the "+" keep their own stops, as
//! rune-kit makes them.
//!
//! Keyed `<key>` (the stop), `<key>-rows` (rune-kit's view: its list is `<key>-rows/rows`, its
//! scroll `<key>-rows/scroll`) and `<key>-file-<i>` for file `i`'s header (from `diff_view`; the
//! sticky copy of the top file's header is keyed `sticky` inside `<key>-rows`). Two diffs in a
//! window need two keys. Code reads left to right whatever the locale: rune-kit forces it, and
//! so does the stop.
//!
//! The rows are rune-kit's in our colours (`diff_look`, through `DiffView::look`,
//! anomalyco/rune#4320) and syntax colours, at its 20 pt height. It has no arrow keys (#4322).

use std::rc::Rc;

use orcflow_i18n::t;

use super::find::DiffFind;
use crate::look::CodeLook;
use orcflow_ui::content::diff::{DiffState, DiffView, diff_view};
use orcflow_ui::focus::FocusExt;
use orcflow_ui::foundations::Theme;
use rune::{Direction, El, KeyEvent, TextHighlight, Tx, col};
use rune_kit::ScrollBarStyle;
use rune_kit::diff::{Annotation, DiffLabel, FileStatus, FoldRow, LineKind, LineRange, LineRef};

type Get<S> = Rc<dyn Fn(&S) -> &DiffState>;
type GetMut<S> = Rc<dyn Fn(&mut S) -> &mut DiffState>;
/// A setter of the rune-kit view, kept until the view is built (its header needs the theme).
type Setter<S> = Box<dyn FnOnce(DiffView<S>) -> DiffView<S>>;
type GetFind<S> = Rc<dyn Fn(&S) -> &DiffFind>;

/// What follows the viewer's key in the key of rune-kit's view.
const ROWS: &str = "rows";
/// What follows the viewer's key in the key of the active find match.
const FOUND: &str = "found";

/// `DiffViewer::new("review", |s| &s.diff, |s| &mut s.diff).build(s, t)` (see the module).
pub struct DiffViewer<S: 'static> {
    key: String,
    get: Get<S>,
    get_mut: GetMut<S>,
    setters: Vec<Setter<S>>,
    find: Option<GetFind<S>>,
}

impl<S: 'static> DiffViewer<S> {
    /// A viewer keyed `key` over the [`DiffState`] `get` finds in the app's state (and `get_mut`
    /// for what the view changes: folding, selecting, expanding).
    pub fn new(key: impl Into<String>, get: impl Fn(&S) -> &DiffState + 'static, get_mut: impl Fn(&mut S) -> &mut DiffState + 'static) -> Self {
        Self { key: key.into(), get: Rc::new(get), get_mut: Rc::new(get_mut), setters: Vec::new(), find: None }
    }

    fn set(mut self, f: impl FnOnce(DiffView<S>) -> DiffView<S> + 'static) -> Self {
        self.setters.push(Box::new(f));
        self
    }

    /// Called when a click, Shift+click or drag on the line numbers ends, with the selection
    /// (rune-kit's `DiffView::on_select`).
    pub fn on_select(self, f: impl Fn(&mut S, Option<LineRange>, &mut Tx) + 'static) -> Self {
        self.set(|v| v.on_select(f))
    }

    /// Shows a "+" by the hovered line's numbers and calls `f` with the lines it stands for when
    /// pressed: the selection when the line is in it, else that line (`DiffView::on_comment`).
    pub fn on_comment(self, f: impl Fn(&mut S, LineRange, &mut Tx) + 'static) -> Self {
        self.set(|v| v.on_comment(f))
    }

    /// Which lines show the "+" and can use it: the file's index and the line
    /// (`DiffView::comment_filter`).
    pub fn comment_filter(self, f: impl Fn(usize, LineRef) -> bool + 'static) -> Self {
        self.set(|v| v.comment_filter(f))
    }

    /// What is drawn under an annotated line, built on every commit so it may read the app's
    /// state (`DiffView::annotation`).
    pub fn annotation(self, f: impl Fn(&S, &Annotation) -> El + 'static) -> Self {
        self.set(|v| v.annotation(f))
    }

    /// Called when the file at the top changes as the list scrolls, to follow it in a file list
    /// (`DiffView::on_visible_file`).
    pub fn on_visible_file(self, f: impl Fn(&mut S, usize) + 'static) -> Self {
        self.set(|v| v.on_visible_file(f))
    }

    /// Washes the matches of the [`DiffFind`] `get` finds in the app's state, the active one
    /// stronger and keyed `<key>-found`. Leave it out (or the query empty) to wash none: the app
    /// sets it while its find bar is open.
    pub fn find(mut self, get: impl Fn(&S) -> &DiffFind + 'static) -> Self {
        self.find = Some(Rc::new(get));
        self
    }

    /// The viewer over the app's state `s`, in `t`'s tokens.
    pub fn build(self, s: &S, t: Theme) -> El {
        let Self { key, get, get_mut, setters, find } = self;
        let (read, write, keys) = (get, get_mut.clone(), get_mut);
        let mut view = diff_view(t, key.clone(), move |s: &S| read(s), move |s: &mut S| write(s))
            // `diff_view` keys the headers by the key it is given; the view takes another.
            .key(format!("{key}-{ROWS}"))
            .fold_row(FoldRow::LineInfo)
            .labels(label)
            .scroll_bar_styled(ScrollBarStyle::scroll_view(t.k));
        if let Some(find) = find {
            view = view.text_highlights(washes(t, &key, find));
        }
        for set in setters {
            view = set(view);
        }
        col()
            .key(key)
            .dir(Direction::Ltr)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .role("group")
            .label(t!("editor.diff.view.label"))
            .focusable(true)
            .focus_inset(t.p)
            .on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| keys(s).key(ev, tx))
            .child(view.build(s, t.k))
    }
}

/// What a line shows of a [`DiffFind`]'s matches: each washed in the code view's colours, the
/// active one stronger and keyed `<key>-found`. An unchanged line in split view is asked for by
/// both its sides; only the side the find names keys it, so the key stays unique.
fn washes<S: 'static>(t: Theme, key: &str, find: GetFind<S>) -> impl Fn(&S, usize, LineRef) -> Vec<TextHighlight> + 'static {
    let look = CodeLook::new(t);
    let (found, active) = (look.found, look.found_active);
    let mark = format!("{key}-{FOUND}");
    move |s: &S, file, at| {
        let find = find(s);
        let here = find.active_line() == Some((file, at));
        find.on_line(file, at)
            .into_iter()
            .map(|(range, on)| match on {
                true if here => TextHighlight::new(range, active).key(mark.clone()),
                true => TextHighlight::new(range, active),
                false => TextHighlight::new(range, found),
            })
            .collect()
    }
}

/// The app's text for what rune-kit's diff view names, or `None` for a label it does not know
/// yet (rune-kit's English shows). Counts pick `.one` or `.other`: `orcflow-i18n` has no plural
/// rules yet.
pub fn label(label: DiffLabel<'_>) -> Option<String> {
    Some(match label {
        DiffLabel::List => t!("editor.diff.view.list").into(),
        DiffLabel::Line { kind, number, text } => match kind {
            LineKind::Added => t!("editor.diff.view.line.added", n = number, text = text),
            LineKind::Removed => t!("editor.diff.view.line.removed", n = number, text = text),
            LineKind::Context => t!("editor.diff.view.line.unchanged", n = number, text = text),
        },
        DiffLabel::CommentLine => t!("editor.diff.view.comment_line").into(),
        DiffLabel::NoNewlineAtEndOfFile => t!("editor.diff.view.no_newline").into(),
        DiffLabel::UnchangedLines(n) => {
            one_or_other(n, || t!("editor.diff.view.unchanged.one", n = n), || t!("editor.diff.view.unchanged.other", n = n))
        }
        DiffLabel::UnmodifiedLines(n) => {
            one_or_other(n, || t!("editor.diff.view.unmodified.one", n = n), || t!("editor.diff.view.unmodified.other", n = n))
        }
        DiffLabel::UnchangedLinesBefore { count, header } => one_or_other(
            count,
            || t!("editor.diff.view.unchanged_before.one", n = count, header = header),
            || t!("editor.diff.view.unchanged_before.other", n = count, header = header),
        ),
        DiffLabel::ShowHiddenLines(n) => {
            one_or_other(n, || t!("editor.diff.view.show_hidden.one", n = n), || t!("editor.diff.view.show_hidden.other", n = n))
        }
        DiffLabel::ShowMoreLinesAbove(n) => {
            one_or_other(n, || t!("editor.diff.view.show_more_above.one", n = n), || t!("editor.diff.view.show_more_above.other", n = n))
        }
        DiffLabel::ShowMoreLinesBelow(n) => {
            one_or_other(n, || t!("editor.diff.view.show_more_below.one", n = n), || t!("editor.diff.view.show_more_below.other", n = n))
        }
        DiffLabel::ShowAllLines(n) => one_or_other(n, || t!("editor.diff.view.show_all.one", n = n), || t!("editor.diff.view.show_all.other", n = n)),
        DiffLabel::ExpandFile => t!("editor.diff.view.expand_file").into(),
        DiffLabel::CollapseFile => t!("editor.diff.view.collapse_file").into(),
        DiffLabel::FileStatus(status) => match status {
            FileStatus::Added => t!("editor.diff.view.status.added"),
            FileStatus::Deleted => t!("editor.diff.view.status.deleted"),
            FileStatus::Renamed => t!("editor.diff.view.status.renamed"),
            FileStatus::Copied => t!("editor.diff.view.status.copied"),
            FileStatus::Modified => t!("editor.diff.view.status.modified"),
        }
        .into(),
        DiffLabel::FileSummary { path, renamed_from, additions, deletions } => match renamed_from {
            Some(from) => t!("editor.diff.view.file_summary_renamed", path = path, from = from, additions = additions, deletions = deletions),
            None => t!("editor.diff.view.file_summary", path = path, additions = additions, deletions = deletions),
        },
        DiffLabel::BinaryFile => t!("editor.diff.view.binary").into(),
        DiffLabel::MovedWithoutChanges => t!("editor.diff.view.moved").into(),
        DiffLabel::ModeChanged => t!("editor.diff.view.mode_changed").into(),
        DiffLabel::EmptyFile => t!("editor.diff.view.empty_file").into(),
        DiffLabel::NoChanges => t!("editor.diff.view.no_changes").into(),
        // `DiffLabel` is non-exhaustive: one rune-kit adds later keeps its English until it
        // has a string here.
        _ => return None,
    })
}

/// `one` when `n` is 1, else `other`; only the form chosen is built. The chat crate has the
/// same helper: this crate does not depend on it.
fn one_or_other(n: impl Into<u64>, one: impl FnOnce() -> String, other: impl FnOnce() -> String) -> String {
    if n.into() == 1 { one() } else { other() }
}

#[cfg(test)]
mod tests;
