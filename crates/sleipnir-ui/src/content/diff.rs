//! Diffs: a file's line counts ([`DiffStat`]), its header ([`DiffFileHeader`]) and rune-kit's
//! diff view on our tokens ([`diff_view`]).
//!
//! ```ignore
//! DiffStat::new("stat", 12, 3).build(t);                    // +12 −3
//! DiffFileHeader::new("head", "src/lib.rs", FileStatus::Modified)
//!     .lines(12, 3)
//!     .expanded(open)                                        // folds the diff: arrow first
//!     .on_press(|s: &mut App, _| s.fold())
//!     .build(t);
//! diff_view(t, "review", |s: &App| &s.diff, |s: &mut App| &mut s.diff).build(s, t.k)
//! ```
//!
//! # DiffStat
//!
//! `+N` in the Pal's diff add ink (`diff_add`) and `−M` (U+2212, a true minus) in its delete ink
//! (`diff_del`), in the code face with tabular digits at [`TextRole::Code`]'s size, kept
//! left-to-right in a right-to-left window. A side that is zero is left out; when both are zero
//! the pair shows in the faint ink, so an empty or binary file still has a count. Read as one
//! `group` named `t!("content.diff.lines")` ("12 lines added, 3 removed"); the texts are hidden.
//! Keyed `<key>`, `<key>-added`, `<key>-removed`.
//!
//! # DiffFileHeader
//!
//! A [`HEIGHT`] row across its width: an optional [`DisclosureArrow`] (when
//! [`expanded`](DiffFileHeader::expanded) is set: the header folds its diff), a status letter
//! (A, D, M, R, from [`FileStatus`]) in its [`Tone`]'s ink, the file's name in the strong role,
//! its folder muted and truncated (the name keeps its room first), and the [`DiffStat`] at the
//! end. With [`on_press`](DiffFileHeader::on_press) it is a `button` (one focus stop, hover and
//! press fills, expanded or collapsed when `expanded` is set); without, a `group`. Either is
//! named `<status word> <path>, <lines>` ("Added src/lib.rs, 12 lines added, 3 removed"), the
//! status word from `t!("content.diff.added" | "deleted" | "modified" | "renamed")`; every part
//! is hidden from the tree. The header has no fill of its own: it takes its surface's.
//! Keyed `<key>`, parts `<key>-arrow`, `<key>-status` (the letter's box, its text
//! `<key>-letter`), `<key>-name`, `<key>-dir`, `<key>-stat`.
//!
//! # diff_view
//!
//! [`diff_view`] is rune-kit's [`DiffView`] with [`DiffFileHeader`] drawing each file's header: its
//! status from the file's, its counts, an arrow that shows whether the file is folded, and a
//! press that folds it (`DiffState::set_collapsed`). The kit follows the theme through
//! `t.k`, so build it with `.build(s, t.k)`. It fills the height it is given and scrolls;
//! headers are keyed `<key>-file-<i>` by the view's key and the file's index in the state, so
//! two diffs in one window keep theirs apart. The view's header row is the header's own
//! [`HEIGHT`] (`DiffView::header_height`), a band keyed `<key>-file-<i>-band`: the layer fill,
//! opaque so the header pinned at the top hides the code under it, a hairline over its top edge
//! for every file but the first and one over its bottom edge. Its rows are in our colours
//! ([`diff_look`], through `DiffView::look`) and our syntax colours.
//!
//! ## Building the state
//!
//! The app keeps a [`DiffState`] in its own state; the kit parses and diffs:
//!
//! - `FileDiff::from_texts("src/lib.rs", old, new)`: two texts of one file; three lines of
//!   context around each change, both texts kept so the unchanged ranges between hunks can be
//!   expanded. `FileDiff::from_texts_with(path, old, new, DiffOptions::new().context(4))`
//!   changes the context or ignores edge whitespace.
//! - `FileDiff::between(Some(old_path), Some(new_path), old, new)` for a renamed file;
//!   `between(None, Some(path), "", new)` an added one; `between(Some(path), None, old, "")`
//!   a deleted one.
//! - [`parse_patch`] reads a unified patch (`git diff`) into its files.
//! - `DiffState::new(vec![file, ..])`, then `set_mode(DiffMode::Unified | Split)`,
//!   `set_wrap(bool)`, `set_collapsed(file, bool)`, `set_files(..)` as the app needs.
//!
//! Keys: Cmd-C copies the selected lines, `j`/`k` and `]`/`[` move between lines and files, once
//! the app routes its key events to `DiffState::key`.

use std::rc::Rc;

use rune::{Direction, El, Tx, col, el, row, text};
use rune_kit::Acts;
use rune_kit::diff::FileStatus as KitStatus;
pub use rune_kit::diff::{DiffLook, DiffMode, DiffOptions, DiffState, DiffView, FileDiff, parse as parse_patch};

use crate::elements::disclosure::DisclosureArrow;
use crate::focus::FocusExt;
use crate::foundations::{SPACE, TextRole, Theme, Tone};

/// A file header's height (opencode's `session-review-v2-file-header`).
pub const HEIGHT: f32 = 33.0;
/// The status letter's box: a control glyph's size.
const LETTER_BOX: f32 = SPACE.lg;
/// A header's sides, and the gap between its parts.
const PAD_X: f32 = SPACE.lg;
const GAP: f32 = SPACE.sm;
/// Between the two counts of a [`DiffStat`].
const STAT_GAP: f32 = SPACE.sm;
/// The true minus the removed count starts with.
const MINUS: char = '\u{2212}';
/// What follows the view's key in the keys of the headers [`diff_view`] draws.
const FILE_KEY: &str = "file";
/// The part a file header's band is keyed by: `<key>-file-<i>-band`.
const BAND_KEY: &str = "band";

/// What happened to a file: the letter, the word and the tone it is shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileStatus {
    Added,
    Deleted,
    Modified,
    Renamed,
}

impl FileStatus {
    pub const ALL: [FileStatus; 4] = [FileStatus::Added, FileStatus::Deleted, FileStatus::Modified, FileStatus::Renamed];

    /// The one letter in the header: A, D, M or R.
    pub const fn letter(self) -> &'static str {
        match self {
            FileStatus::Added => "A",
            FileStatus::Deleted => "D",
            FileStatus::Modified => "M",
            FileStatus::Renamed => "R",
        }
    }

    /// The word assistive technology reads, in the app's language.
    pub fn word(self) -> &'static str {
        match self {
            FileStatus::Added => sleipnir_i18n::t!("content.diff.added"),
            FileStatus::Deleted => sleipnir_i18n::t!("content.diff.deleted"),
            FileStatus::Modified => sleipnir_i18n::t!("content.diff.modified"),
            FileStatus::Renamed => sleipnir_i18n::t!("content.diff.renamed"),
        }
    }

    /// The tone of its letter: added success, deleted danger, modified warning, renamed info.
    pub const fn tone(self) -> Tone {
        match self {
            FileStatus::Added => Tone::Success,
            FileStatus::Deleted => Tone::Danger,
            FileStatus::Modified => Tone::Warning,
            FileStatus::Renamed => Tone::Info,
        }
    }

    /// The kit's status as ours: a copy is a new file, so it reads as added.
    pub const fn from_kit(status: KitStatus) -> Self {
        match status {
            KitStatus::Added | KitStatus::Copied => FileStatus::Added,
            KitStatus::Deleted => FileStatus::Deleted,
            KitStatus::Modified => FileStatus::Modified,
            KitStatus::Renamed => FileStatus::Renamed,
        }
    }
}

/// A path as its folder and its file name: `"src/ui/mod.rs"` is `("src/ui", "mod.rs")`, a bare
/// name has no folder.
pub fn split_path(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

/// `DiffStat::new("stat", 12, 3).build(t)`: `+12 −3` in the diff inks (see the module).
pub struct DiffStat {
    key: String,
    added: usize,
    removed: usize,
}

impl DiffStat {
    pub fn new(key: impl Into<String>, added: usize, removed: usize) -> Self {
        Self { key: key.into(), added, removed }
    }

    /// What assistive technology reads: "12 lines added, 3 removed".
    pub fn name(&self) -> String {
        sleipnir_i18n::t!("content.diff.lines", added = self.added, removed = self.removed)
    }

    pub fn build(self, t: Theme) -> El {
        let font = t.tabular(t.font(TextRole::Code));
        let empty = self.added == 0 && self.removed == 0;
        let side = |key: &str, label: String, ink| {
            text(label).key(format!("{}-{key}", self.key)).dir(Direction::Ltr).font(font).color(if empty { t.faint() } else { ink }).a11y_hidden()
        };
        let mut stat = row().key(self.key.clone()).role("group").label(self.name()).gap(STAT_GAP).center_y();
        if self.added > 0 || empty {
            stat = stat.child(side("added", format!("+{}", self.added), t.p.diff_add));
        }
        if self.removed > 0 || empty {
            stat = stat.child(side("removed", format!("{MINUS}{}", self.removed), t.p.diff_del));
        }
        stat
    }
}

/// `DiffFileHeader::new("head", "src/lib.rs", FileStatus::Modified).lines(12, 3).build(t)`.
pub struct DiffFileHeader {
    key: String,
    path: String,
    status: FileStatus,
    added: usize,
    removed: usize,
    expanded: Option<bool>,
    acts: Acts,
    pressable: bool,
}

impl DiffFileHeader {
    pub fn new(key: impl Into<String>, path: impl Into<String>, status: FileStatus) -> Self {
        Self { key: key.into(), path: path.into(), status, added: 0, removed: 0, expanded: None, acts: Acts::new(), pressable: false }
    }

    /// The lines added and removed in the file.
    pub fn lines(mut self, added: usize, removed: usize) -> Self {
        self.added = added;
        self.removed = removed;
        self
    }

    /// The header folds the file's diff: an arrow comes first, and the header reads as expanded
    /// (`true`) or collapsed.
    pub fn expanded(mut self, open: bool) -> Self {
        self.expanded = Some(open);
        self
    }

    /// What pressing the header does (fold the file, jump to it), over the app's state `S`. It
    /// makes the header a button.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self.pressable = true;
        self
    }

    /// What assistive technology reads: "Added src/lib.rs, 12 lines added, 3 removed".
    pub fn name(&self) -> String {
        format!("{} {}, {}", self.status.word(), self.path, DiffStat::new("", self.added, self.removed).name())
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let key = self.key.clone();
        let part = |name: &str| format!("{key}-{name}");
        let (dir, name) = split_path(&self.path);
        let ink = t.tone(self.status.tone()).fg;
        let mut title = row().key(part("title")).grow(1.0).shrink().min_w(0.0).gap(GAP).center_y();
        if let Some(open) = self.expanded {
            title = title.child(DisclosureArrow::new(open).build(t).key(part("arrow")));
        }
        title = title
            .child(
                el().key(part("status"))
                    .size(LETTER_BOX, LETTER_BOX)
                    .center()
                    .child(t.typeset(TextRole::Group, self.status.letter()).key(part("letter")).color(ink).a11y_hidden()),
            )
            .child(t.typeset(TextRole::Strong, name).key(part("name")).a11y_hidden());
        if !dir.is_empty() {
            title = title.child(t.typeset(TextRole::Row, dir).key(part("dir")).color(t.muted()).truncate_fade().shrink().min_w(0.0).a11y_hidden());
        }
        let stat = DiffStat::new(part("stat"), self.added, self.removed).build(t).a11y_hidden();
        let mut head = row()
            .key(key)
            .label(self.name())
            .role(if self.pressable { "button" } else { "group" })
            .w_full()
            .h(HEIGHT)
            .px(PAD_X)
            .gap(GAP)
            .center_y()
            .child(title)
            .child(stat);
        if let Some(open) = self.expanded {
            head = head.expanded(open);
        }
        if self.pressable {
            head = self.acts.apply(t.k.interactive_with(head.focusable(true).focus_inset(t.p), c.hover, c.pressed), true);
        }
        head
    }
}

/// rune-kit's diff colours from our tokens: the code ground, the Pal's [`DiffInk`] for changed
/// lines (opaque rows, so a line and its number cell match), their words, bars and numbers,
/// the quiet rows between hunks, a split row's empty side, the selected lines, the hover
/// overlay, the text roles' inks, the muted border and the layer the headers sit on (the counts
/// colour only rune-kit's own header, which [`diff_view`] replaces). The comment button is
/// the accent with the kit's white glyph. What rune-kit can't take stays its own: a changed
/// word's text colour (`DiffInk::add_word_text`), the bar's 3 pt width, a selected number's ink.
///
/// [`DiffInk`]: crate::palette::DiffInk
pub fn diff_look(t: Theme) -> DiffLook {
    let d = t.p.diff;
    DiffLook::from_kit(t.k)
        .bg(t.p.code_bg)
        .text(t.text())
        .muted(t.muted())
        .faint(t.faint())
        .border(t.border_muted())
        .header(t.k.c.layer_01)
        // An overlay over the row's own fill, so a changed line stays its colour under it: not
        // `DiffInk::hover`, which is opaque.
        .hover(t.p.hover)
        .added(d.add_row, d.add_row, d.add_word)
        .added_bar(d.add_bar)
        .added_number(d.add_bar)
        .added_count(d.add_text)
        .removed(d.del_row, d.del_row, d.del_word)
        .removed_bar(d.del_bar)
        .removed_number(d.del_bar)
        .removed_count(d.del_text)
        .gap(d.separator)
        .separator(d.separator)
        .empty(d.empty)
        .selected(d.selected, d.selected)
        .selection(t.p.timeline_selection)
        .accent(t.p.accent, t.k.c.white)
}

type Get<S> = Rc<dyn Fn(&S) -> &DiffState>;
type GetMut<S> = Rc<dyn Fn(&mut S) -> &mut DiffState>;

/// rune-kit's [`DiffView`] keyed `key` over the [`DiffState`] `get` finds, each file's header
/// drawn by [`DiffFileHeader`] keyed `<key>-file-<i>` (see the module). The caller sets what is
/// its own (`.on_select(..)`, `.annotation(..)`, `.scroll_bar(true)`) and builds with
/// `.build(s, t.k)`.
pub fn diff_view<S: 'static>(
    t: Theme,
    key: impl Into<String>,
    get: impl Fn(&S) -> &DiffState + 'static,
    get_mut: impl Fn(&mut S) -> &mut DiffState + 'static,
) -> DiffView<S> {
    // The header closure outlives `t`: it keeps the palette by value (a `Pal` is `Copy`).
    let (p, k, hair, density) = (*t.p, t.k, t.hair, t.density);
    let (get, get_mut): (Get<S>, GetMut<S>) = (Rc::new(get), Rc::new(get_mut));
    let (read, write, fold) = (get.clone(), get_mut.clone(), get_mut.clone());
    let key: String = key.into();
    let heads = key.clone();
    let view = DiffView::new(move |s| read(s), move |s| write(s))
        .key(key)
        .header_height(HEIGHT)
        .look(diff_look(t))
        .syntax_theme(crate::content::prose::syntax_theme(t));
    view.file_header(move |s: &S, file, collapsed| {
        let t = Theme { p: &p, k, hair, density };
        let Some(diff) = get(s).files().get(file) else { return el() };
        let fold = fold.clone();
        let head = DiffFileHeader::new(format!("{heads}-{FILE_KEY}-{file}"), diff.path(), FileStatus::from_kit(diff.status))
            .lines(diff.additions(), diff.deletions())
            .expanded(!collapsed)
            .on_press(move |s: &mut S, _| {
                let state = fold(s);
                let now = state.collapsed(file);
                state.set_collapsed(file, !now);
            })
            .build(t);
        band(t, format!("{heads}-{FILE_KEY}-{file}-{BAND_KEY}"), file > 0, head)
    })
}

/// A file's header row in the view, [`HEIGHT`] tall (`DiffView::header_height`): the header on
/// the layer fill (opaque, so the header pinned at the top hides the code scrolling under it),
/// with a hairline over its top edge for every file but the first and one over its bottom edge.
/// rune-kit builds the pinned copy with the same callback, so a later file's pinned header keeps
/// its top hairline at the view's top edge (rune-kit's own header drops it there).
fn band(t: Theme, key: String, rule_above: bool, head: El) -> El {
    let line = |part: &str| el().key(format!("{key}-{part}")).h(t.hair).fill(t.border_muted()).a11y_hidden();
    let mut band = col().key(key.clone()).w_full().h(HEIGHT).fill(t.k.c.layer_01).child(head);
    if rule_above {
        band = band.child(line("above").pin(Some(0.0), Some(0.0), Some(0.0), None));
    }
    band.child(line("below").pin(Some(0.0), None, Some(0.0), Some(0.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount};
    use rune::{Cx, Env, Runtime, col};

    fn stats(t: Theme<'static>) -> El {
        col()
            .gap(SPACE.sm)
            .child(DiffStat::new("both", 12, 3).build(t))
            .child(DiffStat::new("added", 4, 0).build(t))
            .child(DiffStat::new("removed", 0, 7).build(t))
            .child(DiffStat::new("none", 0, 0).build(t))
    }

    fn headers(t: Theme<'static>) -> El {
        let mut list = col().w(400.0);
        for status in FileStatus::ALL {
            list = list.child(DiffFileHeader::new(status.letter(), "src/ui/mod.rs", status).lines(12, 3).build(t));
        }
        list.child(DiffFileHeader::new("plain", "Cargo.toml", FileStatus::Modified).build(t))
            .child(
                DiffFileHeader::new("press", "src/lib.rs", FileStatus::Added)
                    .lines(5, 0)
                    .expanded(true)
                    .on_press(|s: &mut Mounted, _| s.log.push("pressed"))
                    .build(t),
            )
            .child(DiffFileHeader::new("shut", "src/lib.rs", FileStatus::Added).expanded(false).build(t))
            .child(
                DiffFileHeader::new("narrow", "a/very/long/folder/name/that/does/not/fit/in/the/row/file_name.rs", FileStatus::Modified)
                    .lines(1, 1)
                    .build(t)
                    .w(240.0),
            )
    }

    #[test]
    fn content_diff_split_path_is_the_folder_and_the_name() {
        assert_eq!(split_path("src/ui/mod.rs"), ("src/ui", "mod.rs"));
        assert_eq!(split_path("Cargo.toml"), ("", "Cargo.toml"));
        assert_eq!(split_path("/etc"), ("", "etc"));
    }

    #[test]
    fn content_diff_status_has_a_letter_a_tone_and_the_kits_status_maps_onto_it() {
        let got: Vec<_> = FileStatus::ALL.iter().map(|s| (s.letter(), s.tone())).collect();
        assert_eq!(got, [("A", Tone::Success), ("D", Tone::Danger), ("M", Tone::Warning), ("R", Tone::Info)]);
        assert_eq!(FileStatus::from_kit(KitStatus::Copied), FileStatus::Added);
        assert_eq!(FileStatus::from_kit(KitStatus::Renamed), FileStatus::Renamed);
        assert_eq!(FileStatus::Added.word(), "Added");
    }

    #[test]
    fn content_diff_stat_is_plus_and_a_true_minus_in_the_diff_inks_in_the_code_face() {
        for t in both() {
            let rt = mount(t, stats);
            let (added, removed) = (info(&rt, "both-added"), info(&rt, "both-removed"));
            assert_eq!((added.text.as_deref(), removed.text.as_deref()), (Some("+12"), Some("\u{2212}3")));
            assert_eq!((added.text_color, removed.text_color), (Some(t.p.diff_add), Some(t.p.diff_del)));
            let code = t.font(TextRole::Code);
            assert_eq!(added.text_style.map(|s| (s.size, s.weight)), Some((code.size, code.weight)));
            let width = |s: &str| rune::text::measure(s, &[], t.tabular(code), None).0;
            assert_eq!(width("1111"), width("8888"), "tabular digits");
            assert!(added.rect[0] < removed.rect[0], "the added count first");
        }
    }

    #[test]
    fn content_diff_stat_leaves_a_zero_side_out_and_shows_both_faint_when_nothing_changed() {
        for t in both() {
            let rt = mount(t, stats);
            let shown = |key: &str| rt.elements().iter().any(|e| e.key.as_deref() == Some(key));
            assert!(shown("added-added") && !shown("added-removed"), "only the added side");
            assert!(!shown("removed-added") && shown("removed-removed"), "only the removed side");
            for key in ["none-added", "none-removed"] {
                assert_eq!(info(&rt, key).text_color, Some(t.faint()), "{key}");
            }
            assert_eq!(info(&rt, "none-added").text.as_deref(), Some("+0"));
        }
    }

    #[test]
    fn content_diff_stat_reads_as_one_text_and_hides_its_parts() {
        let rt = mount(both()[0], stats);
        let n = a11y(&rt, "both").unwrap_or_default();
        assert_eq!((n["role"].as_str(), n["name"].as_str()), (Some("group"), Some("12 lines added, 3 removed")), "{n}");
        assert!(a11y(&rt, "both-added").is_none() && a11y(&rt, "both-removed").is_none());
        assert_eq!(a11y(&rt, "none").unwrap_or_default()["name"], "0 lines added, 0 removed");
    }

    #[test]
    fn content_diff_header_is_33_tall_with_the_letter_in_its_tone_and_the_stat_at_the_end() {
        for t in both() {
            let rt = mount(t, headers);
            for status in FileStatus::ALL {
                let key = status.letter();
                assert_eq!(info(&rt, key).rect[3], HEIGHT, "{key}");
                let letter = inside(&rt, key, &format!("{key}-letter"));
                assert_eq!((letter.text.as_deref(), letter.text_color), (Some(key), Some(t.tone(status.tone()).fg)), "{key}");
                let (name, dir, stat) =
                    (inside(&rt, key, &format!("{key}-name")), inside(&rt, key, &format!("{key}-dir")), inside(&rt, key, &format!("{key}-stat")));
                assert_eq!((name.text.as_deref(), dir.text.as_deref()), (Some("mod.rs"), Some("src/ui")));
                assert_eq!((name.text_color, dir.text_color), (Some(t.text()), Some(t.muted())));
                assert_eq!(name.text_style.map(|s| s.weight), Some(t.font(TextRole::Strong).weight));
                assert!(name.rect[0] < dir.rect[0] && dir.rect[0] < stat.rect[0], "name, folder, then counts");
                let (head, end) = (info(&rt, key).rect, stat.rect[0] + stat.rect[2]);
                assert!((head[0] + head[2] - PAD_X - end).abs() < 1.0, "the counts end at the padding: {end} in {head:?}");
            }
            let plain = info(&rt, "plain");
            assert_eq!(plain.rect[3], HEIGHT);
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("plain-dir")), "no folder, no folder text");
        }
    }

    #[test]
    fn content_diff_header_truncates_the_folder_before_the_name() {
        let rt = mount(both()[0], headers);
        let (head, name, stat) = (info(&rt, "narrow"), inside(&rt, "narrow", "narrow-name"), inside(&rt, "narrow", "narrow-stat"));
        let dir = inside(&rt, "narrow", "narrow-dir");
        assert_eq!(head.rect[2], 240.0);
        assert!(dir.rect[2] < 240.0 - name.rect[2] - stat.rect[2], "the folder gave way: {dir:?}");
        assert!(stat.rect[0] + stat.rect[2] <= head.rect[0] + head.rect[2], "the counts stay inside");
        assert!(name.rect[2] > 0.0 && name.text.as_deref() == Some("file_name.rs"));
    }

    #[test]
    fn content_diff_header_is_named_by_status_path_and_lines() {
        let rt = mount(both()[0], headers);
        let want = [
            ("A", "Added src/ui/mod.rs, 12 lines added, 3 removed"),
            ("D", "Deleted src/ui/mod.rs, 12 lines added, 3 removed"),
            ("M", "Modified src/ui/mod.rs, 12 lines added, 3 removed"),
            ("R", "Renamed src/ui/mod.rs, 12 lines added, 3 removed"),
            ("plain", "Modified Cargo.toml, 0 lines added, 0 removed"),
        ];
        for (key, name) in want {
            let n = a11y(&rt, key).unwrap_or_default();
            assert_eq!((n["role"].as_str(), n["name"].as_str()), (Some("group"), Some(name)), "{n}");
            for part in ["letter", "name", "dir", "stat"] {
                assert!(a11y(&rt, &format!("{key}-{part}")).is_none(), "{key}-{part} is hidden");
            }
        }
        assert_eq!(info(&rt, "A").role, "group");
        assert!(!info(&rt, "A").focusable, "not pressable: no focus stop");
    }

    #[test]
    fn content_diff_header_press_makes_it_a_button_that_reads_expanded_or_collapsed() {
        for t in both() {
            let mut rt = mount(t, headers);
            let b = info(&rt, "press");
            assert_eq!((b.role, b.expanded, b.focusable), ("button", Some(true), true));
            assert_eq!(b.label.as_deref(), Some("Added src/lib.rs, 5 lines added, 0 removed"));
            assert_eq!(info(&rt, "shut").expanded, Some(false));
            assert!(info(&rt, "plain").expanded.is_none());
            assert!(inside(&rt, "press", "press-arrow").rect[2] > 0.0, "an arrow when it folds");
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("plain-arrow")), "none when it doesn't");
            click(&mut rt, "press");
            assert_eq!(rt.state.log, ["pressed"]);
        }
    }

    // --- diff_view ---

    const ROOM: (f32, f32) = (560.0, 420.0);

    struct Demo {
        t: Theme<'static>,
        diff: DiffState,
    }

    fn demo_view(s: &Demo, _: &mut Cx<Demo>) -> El {
        col().size(ROOM.0, ROOM.1).child(diff_view(s.t, "diff", |s: &Demo| &s.diff, |s: &mut Demo| &mut s.diff).build(s, s.t.k).h(ROOM.1))
    }

    /// Two views of one diff side by side, as a window showing two diffs would.
    fn twin_view(s: &Demo, _: &mut Cx<Demo>) -> El {
        let view = |key: &str| diff_view(s.t, key, |s: &Demo| &s.diff, |s: &mut Demo| &mut s.diff).build(s, s.t.k).w(ROOM.0 / 2.0).h(ROOM.1);
        row().size(ROOM.0, ROOM.1).child(view("left")).child(view("right"))
    }

    #[test]
    fn content_diff_view_two_in_a_window_key_their_headers_apart() {
        let t = both()[0];
        let files = vec![FileDiff::from_texts("a.rs", "a\n", "b\n")];
        let mut rt = Runtime::new(Demo { t, diff: DiffState::new(files) }, twin_view, ROOM, Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        for key in ["left", "right"] {
            assert_eq!(rt.elements().iter().filter(|e| e.key.as_deref() == Some(&format!("{key}-file-0"))).count(), 1, "{key}'s header, once");
        }
    }

    fn demo(t: Theme<'static>) -> Runtime<Demo> {
        let old = "fn main() {\n    println!(\"hi\");\n}\n";
        let new = "fn main() {\n    println!(\"hello\");\n    run();\n}\n";
        let files = vec![FileDiff::from_texts("src/main.rs", old, new), FileDiff::between(None, Some("src/run.rs".into()), "", "pub fn run() {}\n")];
        let mut rt = Runtime::new(Demo { t, diff: DiffState::new(files) }, demo_view, ROOM, Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    #[test]
    fn content_diff_view_draws_our_header_for_every_file() {
        for t in both() {
            let rt = demo(t);
            let first = a11y(&rt, "diff-file-0").unwrap_or_default();
            assert_eq!(
                (first["role"].as_str(), first["name"].as_str()),
                (Some("button"), Some("Modified src/main.rs, 2 lines added, 1 removed")),
                "{first}"
            );
            let letter = info(&rt, "diff-file-0-letter");
            assert_eq!((letter.text.as_deref(), letter.text_color), (Some("M"), Some(t.tone(Tone::Warning).fg)));
            assert_eq!(info(&rt, "diff-file-0").rect[3], HEIGHT);
            assert_eq!(info(&rt, "diff-file-0-stat-added").text_color, Some(t.p.diff_add));
        }
    }

    /// The rect instances painted in `fill`. The test runtime paints for a gamma-space target:
    /// sRGB-encoded, premultiplied.
    fn painted(rt: &Runtime<Demo>, fill: rune::Color) -> usize {
        let want = fill.premul_srgb(1.0);
        rt.instances.iter().filter(|i| i.params[1] == rune::render::KIND_RECT && (0..4).all(|c| (i.fill[c] - want[c]).abs() < 1e-3)).count()
    }

    /// A word's tint as rune-kit paints it: flattened onto its line's fill, opaque (since
    /// anomalyco/rune#5018 every diff change fill is).
    fn on_row(word: rune::Color, row: rune::Color) -> rune::Color {
        rune::Color { a: 1.0, ..row.mix(word, word.a) }
    }

    #[test]
    fn content_diff_view_paints_its_rows_in_our_diff_tokens() {
        for t in both() {
            let rt = demo(t);
            let d = t.p.diff;
            for (what, fill) in [
                ("the code ground", t.p.code_bg),
                ("an added line", d.add_row),
                ("a removed line", d.del_row),
                ("an added line's bar", d.add_bar),
                ("a removed line's bar", d.del_bar),
                ("a changed word", on_row(d.add_word, d.add_row)),
            ] {
                assert!(painted(&rt, fill) > 0, "{what}: {fill:?}, dark {}", t.dark());
            }
            let kit = DiffLook::from_kit(t.k);
            assert_ne!(diff_look(t), kit, "not the kit's own");
            let mut rt = rt;
            rt.update(|s, _| s.diff.set_mode(DiffMode::Split));
            rt.frame(2.0 / 60.0);
            rt.frame(3.0 / 60.0);
            assert!(painted(&rt, d.empty) > 0, "a split row's empty side, dark {}", t.dark());
            assert!(painted(&rt, on_row(d.del_word, d.del_row)) > 0, "a removed word, dark {}", t.dark());
        }
    }

    #[test]
    fn content_diff_view_a_hovered_changed_line_keeps_its_fill_under_the_hover_overlay() {
        for t in both() {
            let mut rt = demo(t);
            let items: Vec<_> = rt.elements().into_iter().filter(|e| e.role == "listitem").map(|e| (e.label, e.rect)).collect();
            let added = items.iter().find(|(l, _)| l.as_deref().is_some_and(|l| l.contains("dded")));
            let Some((_, rect)) = added else { panic!("an added line in {items:?}") };
            let [x, y, w, h] = *rect;
            rt.pointer_move(x + w / 2.0, y + h / 2.0);
            for i in 0..30 {
                rt.frame(f64::from(i + 2) / 60.0);
            }
            assert_eq!(painted(&rt, t.p.diff.hover), 0, "no opaque hover over the added line, dark {}", t.dark());
            // rune paints the hover into the row's own fill: the overlay over the added line's.
            let [hover, row] = [t.p.hover.premul_srgb(1.0), t.p.diff.add_row.premul_srgb(1.0)];
            let want: [f32; 4] = std::array::from_fn(|c| hover[c] + row[c] * (1.0 - hover[3]));
            let hovered =
                rt.instances.iter().filter(|i| i.params[1] == rune::render::KIND_RECT && (0..4).all(|c| (i.fill[c] - want[c]).abs() < 2e-3)).count();
            assert!(hovered > 0, "the overlay over the added line, dark {}", t.dark());
        }
    }

    #[test]
    fn content_diff_view_a_header_press_folds_its_file_and_press_again_opens_it() {
        let mut rt = demo(both()[0]);
        assert!(!rt.state.diff.collapsed(0) && info(&rt, "diff-file-0").expanded == Some(true));
        click(&mut rt, "diff-file-0");
        assert!(rt.state.diff.collapsed(0) && !rt.state.diff.collapsed(1));
        assert_eq!(info(&rt, "diff-file-0").expanded, Some(false), "the header reads collapsed");
        click(&mut rt, "diff-file-0");
        assert!(!rt.state.diff.collapsed(0));
    }
}
