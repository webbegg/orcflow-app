//! When a search for the open list's query starts, and whether its answer still counts.
//!
//! Ported from opencode-rune's `features/mentions/src/search.rs` (`FILE_DEBOUNCE`, `word`,
//! `next_files`, `files_stale`; MIT, see `NOTICE`), cut to what the app needs when it runs the
//! search itself (D22): the crate keeps the timing and the stale rule, not the search.
//!
//! [`Debounce`] holds the clock of the app's own search: each keystroke in the query restarts
//! a [`MENTION_DEBOUNCE`] wait and starts a new *attempt*; when the wait is out ([`due`](Debounce::due))
//! the app asks [`fire`](Debounce::fire) for the attempt to search with, and hands the answer back
//! through [`accept`](Debounce::accept): an answer for an older attempt (the query moved on
//! while it ran) or for a list since closed ([`cancel`](Debounce::cancel)) is dropped.
//!
//! The clock is the app's seconds as an `f64`. A time that is not finite (NaN, infinity) is a
//! clock that cannot be trusted to come round, so nothing waits on it: a keystroke at such a
//! time is due at once, and so is any check made at one.
//!
//! The rest are the three rules the source applies to the query itself: [`searchable`] (an empty
//! query or one with a space searches nothing: a space means prose), [`word`] (the query's
//! first word, lowercased) and [`stale`] (rows that answer another query than the one typed
//! are shown, but cannot be picked).

/// The wait after the last keystroke before a file search starts, in seconds.
pub const MENTION_DEBOUNCE: f64 = 0.100;

/// A wait that ends this much early still counts as out: clocks add up in floats.
const EPSILON: f64 = 1e-9;

/// The clock and the attempt counter of one list's search.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Debounce {
    attempt: u64,
    /// The last keystroke's time, none for one at a time that is not finite.
    last: Option<f64>,
    /// Whether a keystroke is waiting to be searched.
    waiting: bool,
}

impl Debounce {
    pub fn new() -> Self {
        Self::default()
    }

    /// The query changed at `now`: the wait starts over under a new attempt, which is returned.
    pub fn keystroke(&mut self, now: f64) -> u64 {
        self.attempt = self.attempt.wrapping_add(1);
        self.last = now.is_finite().then_some(now);
        self.waiting = true;
        self.attempt
    }

    /// Whether a keystroke is waiting for its search to start.
    pub fn waiting(&self) -> bool {
        self.waiting
    }

    /// When the wait is out (what to wake the app at), none when nothing waits. A keystroke at a
    /// time that is not finite is due at once: `-inf`.
    pub fn due_at(&self) -> Option<f64> {
        self.waiting.then(|| self.last.map_or(f64::NEG_INFINITY, |last| last + MENTION_DEBOUNCE))
    }

    /// Whether the wait is out at `now`. A `now` that is not finite counts as out.
    pub fn due(&self, now: f64) -> bool {
        match self.due_at() {
            None => false,
            Some(at) => !now.is_finite() || now + EPSILON >= at,
        }
    }

    /// Takes the wait when it is out: the attempt to search with, and nothing waits after.
    pub fn fire(&mut self, now: f64) -> Option<u64> {
        let due = self.due(now);
        if due {
            self.waiting = false;
        }
        due.then_some(self.attempt)
    }

    /// Whether an answer to `attempt` is still wanted: it is the latest, and the list is open.
    pub fn accept(&self, attempt: u64) -> bool {
        attempt == self.attempt
    }

    /// The list closed: nothing waits, and every answer still on its way is dropped.
    pub fn cancel(&mut self) {
        self.attempt = self.attempt.wrapping_add(1);
        self.waiting = false;
    }
}

/// Whether `query` is one the app searches files for: some text and no space (a space means
/// prose, or a title the lists narrow by themselves).
pub fn searchable(query: &str) -> bool {
    !query.trim().is_empty() && !query.chars().any(char::is_whitespace)
}

/// The query's first word, lowercased: what a server narrows sessions by.
pub fn word(query: &str) -> String {
    query.to_lowercase().split(' ').next().unwrap_or_default().to_owned()
}

/// Whether rows found for `answered` no longer answer `typed`: they are listed (so the list
/// keeps its height while the next search runs) but must not be highlighted or picked.
pub fn stale(answered: Option<&str>, typed: &str) -> bool {
    answered.is_none_or(|answered| answered != typed)
}

#[cfg(test)]
mod tests;
