//! [`Find`]: what a find bar searches for and where it has got to, as plain data.
//!
//! The app holds one per searched text, next to the `TextEdit` the bar types into. It owns no
//! text: each call that changes what is found (`set_query`, `set_text`) is handed the text, so a
//! file of 100,000 lines is searched once per change and never copied.
//!
//! - **Matching** is rune-kit's [`Fold`], the search every Rune app shares: Unicode case folding
//!   (`ß` is `ss`, `İ` is `i`), full-width and half-width forms, and accents asymmetrically (a
//!   query with none finds `Việt` from `viet`; a query with one finds only that). There is no
//!   smart case and no case toggle: a find always folds case, as Safari's and Chrome's do, and
//!   the fold decides the rest. The code view's find is for reading, not for refactoring.
//! - **Matches** are byte ranges of the text as given, in order and non-overlapping (`aa` in
//!   `aaa` is one match: the search resumes after each one). An empty query has none. At most
//!   [`FIND_MAX`] are kept; [`capped`](Find::capped) says more were found, so the count reads
//!   "N+". (The fold finds them all before the cap cuts them: the cap bounds what the view
//!   draws and the app holds, not the scan.)
//! - **The active match** is the one the bar is on. [`step`](Find::step) moves it, wrapping at
//!   both ends. When the query or the text changes it stays where the reader was: the match
//!   nearest the old active one's start, at or after it (or the last, when none follows), so
//!   typing a longer query narrows in place instead of jumping back to the top. With no old
//!   active match it is the first; [`near`](Find::near) moves it to the first at or after a
//!   byte (the top of the viewport, say) when the bar opens.
//!
//! The code view and the editor take [`shared`](Find::shared) and [`active`](Find::active) as
//! they are (`CodeView::matches(find.shared(), find.active())`): the list is one, handed out
//! without a copy however often the view is built.

use std::ops::Range;
use std::rc::Rc;

use rune_kit::search::Fold;

/// The most matches kept: a query of one common letter in a large file stops here and the count
/// reads "10,000+".
pub const FIND_MAX: usize = 10_000;

/// A query, its matches in a text and the active one.
#[derive(Clone, Debug)]
pub struct Find {
    fold: Fold,
    max: usize,
    query: String,
    matches: Rc<[Range<usize>]>,
    capped: bool,
    active: Option<usize>,
}

impl Default for Find {
    /// Finds as the root locale does: no Turkish dotted and dotless `i`.
    fn default() -> Self {
        Self::new(Fold::default())
    }
}

impl Find {
    /// A find with no query that folds as `fold` says.
    pub fn new(fold: Fold) -> Self {
        Self { fold, max: FIND_MAX, query: String::new(), matches: Rc::default(), capped: false, active: None }
    }

    /// A find that folds for the interface language `tag` (BCP 47: `tr` and `az` fold `I` to
    /// `ı`): `Find::for_language(sleipnir_i18n::locale().tag())`.
    pub fn for_language(tag: &str) -> Self {
        Self::new(Fold::for_language(tag))
    }

    /// Keeps at most `max` matches instead of [`FIND_MAX`].
    pub fn with_max(mut self, max: usize) -> Self {
        self.max = max;
        self
    }

    /// The query as last set.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The matches, byte ranges of the text, in order, none overlapping, at most [`FIND_MAX`].
    pub fn matches(&self) -> &[Range<usize>] {
        &self.matches
    }

    /// The [`matches`](Self::matches) as a list to hand to a view: the same one each time, not a
    /// copy, until the query or the text changes.
    pub fn shared(&self) -> Rc<[Range<usize>]> {
        self.matches.clone()
    }

    /// How many matches are kept.
    pub fn total(&self) -> usize {
        self.matches.len()
    }

    /// Whether the text holds more matches than were kept: show the count as "N+".
    pub fn capped(&self) -> bool {
        self.capped
    }

    /// The index in [`matches`](Self::matches) of the active match, if there are any.
    pub fn active(&self) -> Option<usize> {
        self.active
    }

    /// The active match's byte range: where the view scrolls to.
    pub fn active_range(&self) -> Option<Range<usize>> {
        self.matches.get(self.active?).cloned()
    }

    /// Searches for `query` in `text`. The active match stays nearest where it was.
    pub fn set_query(&mut self, query: &str, text: &str) {
        self.query.clear();
        self.query.push_str(query);
        self.search(text);
    }

    /// The text changed (a file reloaded, an edit): searches it again for the same query.
    pub fn set_text(&mut self, text: &str) {
        self.search(text);
    }

    /// Moves the active match to the first at or after byte `at` (the last, when none follows):
    /// where to start from when the bar opens over a text that has been scrolled. Nothing
    /// changes with no matches.
    pub fn near(&mut self, at: usize) {
        if !self.matches.is_empty() {
            self.active = Some(self.nearest(at));
        }
    }

    /// The next match (`forward`) or the previous one, wrapping at both ends; its byte range,
    /// or none when there are no matches.
    pub fn step(&mut self, forward: bool) -> Option<Range<usize>> {
        let n = self.matches.len();
        if n == 0 {
            return None;
        }
        let at = self.active.unwrap_or(if forward { n - 1 } else { 0 });
        self.active = Some(if forward { (at + 1) % n } else { (at + n - 1) % n });
        self.active_range()
    }

    /// The index of the first match starting at or after `at`, else the last.
    fn nearest(&self, at: usize) -> usize {
        self.matches.partition_point(|m| m.start < at).min(self.matches.len().saturating_sub(1))
    }

    fn search(&mut self, text: &str) {
        let from = self.active_range().map_or(0, |m| m.start);
        let mut found = self.fold.find(text, &self.query);
        self.capped = found.len() > self.max;
        found.truncate(self.max);
        self.matches = found.into();
        self.active = if self.matches.is_empty() { None } else { Some(self.nearest(from)) };
    }
}

#[cfg(test)]
mod tests;
