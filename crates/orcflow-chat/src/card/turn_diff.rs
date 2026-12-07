//! TurnDiff: the files a whole turn changed, under "N changed files" and their sums.
//!
//! Ported from opencode-rune's session-view `turn_diff.rs` (MIT, Copyright (c) 2026 Anomaly; see
//! `NOTICE`), with its host (the loading, failed and Retry states, the shutting fold and the
//! patch parsing) cut: the card takes the files the app has, as [`FileRow`]s.
//!
//! ```ignore
//! TurnDiff::new("turn-diff", rows)
//!     .show_all(s.show_all)
//!     .on_show_all(|s: &mut App, _| s.show_all = !s.show_all)
//!     .on_toggle(|s: &mut App, i, _| s.toggle(i))
//!     .build(t)
//! ```
//!
//! - **Header**: "7 changed files" (or "1 changed file") in the strong role, then the sums of the
//!   lines added and removed over every file ([`DiffStat`]), then, at the end, the link that
//!   shows more or fewer.
//! - **Files**: a [`FileChanges`] card of the first [`FILES_SHOWN`] files, or of all of them
//!   when the app holds [`show_all`](TurnDiff::show_all). Past [`FILES_SHOWN`] the link reads
//!   "Show all 7" and, shown, "Show less"; [`on_show_all`](TurnDiff::on_show_all) is its press
//!   and the app flips its flag. With up to [`FILES_SHOWN`] files there is no link.
//! - **Rows** are [`FileRow`]s as in [`FileChanges`]; [`on_toggle`](TurnDiff::on_toggle) is the
//!   same press, with the file's index among all of them. Only the files shown are drawn, so the
//!   diffs of the rest are never built into the tree.
//! - **Accessibility**: the whole is a `group` named by its title ("7 changed files"); the link
//!   is a `link` named by its words; the card and the rows are named as [`FileChanges`] names them.
//!
//! Keyed `<key>`; parts `<key>-title`, `<key>-stat` (the sums), `<key>-all` (the link) and
//! `<key>-files` (the card, keyed as a [`FileChanges`] is). With no files the card is empty and
//! says nothing. Stateless: the files, which are open and `show_all` are the app's.

use orcflow_i18n::t;
use orcflow_ui::content::DiffStat;
use orcflow_ui::elements::Link;
use orcflow_ui::foundations::{SPACE, TextRole, Theme};
use rune::{El, Tx, col, row, spacer};

use super::files::{FileChanges, FileRow, Press, toggle_press};

/// How many files show until the app asks for all of them.
pub const FILES_SHOWN: usize = 5;
/// The header's height-making gap to its card, and between its parts.
const HEAD_GAP: f32 = SPACE.sm;

type OnShowAll = Box<dyn FnOnce(El) -> El>;

/// `TurnDiff::new("turn-diff", rows).show_all(false).build(t)`.
pub struct TurnDiff {
    key: String,
    files: Vec<FileRow>,
    show_all: bool,
    press: Option<Press>,
    on_show_all: Option<OnShowAll>,
}

impl TurnDiff {
    /// How many of `total` files show: all of them, or the first [`FILES_SHOWN`].
    pub fn shown(total: usize, show_all: bool) -> usize {
        if show_all { total } else { total.min(FILES_SHOWN) }
    }

    /// Whether there are more files than the first [`FILES_SHOWN`], so the link has something to do.
    pub fn has_more(total: usize) -> bool {
        total > FILES_SHOWN
    }

    /// "7 changed files", "1 changed file".
    // TODO(parent): picked by `n == 1` (English): orcflow-i18n has no `plural!`; use the locale's
    // plural category once it has one.
    pub fn title(total: usize) -> String {
        if total == 1 { t!("chat.card.files_count.one", n = total) } else { t!("chat.card.files_count.other", n = total) }
    }

    pub fn new(key: impl Into<String>, files: Vec<FileRow>) -> Self {
        Self { key: key.into(), files, show_all: false, press: None, on_show_all: None }
    }

    /// Whether every file shows, not just the first [`FILES_SHOWN`] (the app's flag).
    pub fn show_all(mut self, all: bool) -> Self {
        self.show_all = all;
        self
    }

    /// The Show all or Show less link was pressed: the app flips its flag.
    pub fn on_show_all<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_show_all = Some(Box::new(move |link| link.on_press_tx(f)));
        self
    }

    /// A file's header was pressed: its index among all the files. See [`FileChanges::on_toggle`].
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        self.press = Some(toggle_press(f));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let total = self.files.len();
        if total == 0 {
            return col().key(key);
        }
        let name = Self::title(total);
        let (mut added, mut removed) = (0usize, 0usize);
        for file in &self.files {
            let (a, r) = file.counts();
            added = added.saturating_add(a);
            removed = removed.saturating_add(r);
        }
        let mut head = row().key(format!("{key}-head")).w_full().gap(HEAD_GAP).center_y();
        head = head.child(t.typeset(TextRole::Strong, name.clone()).key(format!("{key}-title")).a11y_hidden());
        head = head.child(DiffStat::new(format!("{key}-stat"), added, removed).build(t)).child(spacer());
        if Self::has_more(total) {
            let words = if self.show_all { t!("chat.card.show_less").to_owned() } else { t!("chat.card.show_all", n = total) };
            let link = Link::new(words).build(t).key(format!("{key}-all"));
            head = head.child(match self.on_show_all {
                Some(attach) => attach(link),
                None => link,
            });
        }
        let mut files = self.files;
        files.truncate(Self::shown(total, self.show_all));
        let card = FileChanges::new(format!("{key}-files"), files).press(self.press).build(t);
        col().key(key).role("group").label(name).w_full().gap(HEAD_GAP).child(head).child(card)
    }
}

#[cfg(test)]
mod tests;
