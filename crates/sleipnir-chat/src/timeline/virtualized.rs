//! VirtualTimeline: the conversation's scroll for a long transcript.
//!
//! [`Timeline`](super::Timeline) with its rows built from the app's state, by index, only those
//! in and near the view (Rune's `virtual_rows`): a commit costs one key per row and the rows it
//! mounts, however long the conversation runs. Everything else is the timeline's: the viewport,
//! the reading width, following and holding still, the end and far reports, the empty slot, the
//! element over the bottom edge, and [`disclose`](super::follow::disclose) and
//! [`jump_to_end`](super::jump_to_end), keyed the same (`<key>`, `<key>-scroll`, `<key>-rows`,
//! `<key>-empty`, `<key>-over`).
//!
//! ```ignore
//! VirtualTimeline::new("chat", s.messages.len(),
//!     |s: &App, i| s.messages[i].id.as_str().into(),
//!     |s: &App, i, t| {
//!         let m = &s.messages[i];
//!         // The row's handlers find their message by id, never by `i` (see below).
//!         memo(&m.id, m.rev, || message(m, t))
//!     })
//!     .estimate(80.0)
//!     .append_only()
//!     .version(s.resets)
//!     .label("Conversation")
//!     .following(s.follow.following())
//!     .on_event(|s: &mut App, ev| s.follow = follow::step(take(&mut s.follow), ev).0)
//!     .build(t)
//! ```
//!
//! - **Rows** come from `row(s, i, t)`, with the theme the timeline is built with, keyed
//!   `row_key(s, i)` (whatever key the row's element has).
//!   A row keeps its measured height while its key stays; one not yet drawn counts as
//!   [`estimate`](VirtualTimeline::estimate) points, so the bar and a glide to the end settle as
//!   rows are drawn.
//! - **Which rows changed**: [`append_only`](VirtualTimeline::append_only) promises that a
//!   longer count only adds rows at the end (a conversation's usual change), so only the new
//!   keys are read; bump [`version`](VirtualTimeline::version) whenever rows are inserted above,
//!   removed, reordered or rekeyed.
//! - **A row's handlers find their item by key or id, never by `i`**: a row kept by `memo` keeps
//!   its handlers while rows land above it.
//! - **Only built rows exist**: rows away from the view have no elements, so assistive
//!   technology, Tab and text selection see the built ones. With a
//!   [`label`](VirtualTimeline::label) (which makes the viewport focusable), a focused control
//!   whose row scrolls away or goes hands focus to the viewport, so the scroll keys keep
//!   working; without one, Rune's fallback picks the next control on.
//! - **Spacing** between rows (`turn::rhythm`) is the app's, from row `i - 1` in its state, and
//!   is padding at a row's top, not a margin: the rows stack by their heights (Rune's growth
//!   stack), so a margin outside them takes no room.
//!
//! For a short conversation, or rows that aren't in the app's state, [`Timeline`](super::Timeline)
//! takes them built.

use std::borrow::Cow;

use rune::{El, GrowthSpec};
use sleipnir_ui::foundations::Theme;

use super::follow::Event;
use super::frame::Frame;
use super::scroll::scroll_key;

/// What a row not yet drawn counts as, by default: a short reply.
pub const ESTIMATE: f32 = 80.0;

type RowKey<S> = Box<dyn for<'a> Fn(&'a S, usize) -> Cow<'a, str>>;
type Row<S> = Box<dyn Fn(&S, usize, Theme) -> El>;

/// `VirtualTimeline::new("chat", count, row_key, row).following(true).on_event(..).build(t)`.
pub struct VirtualTimeline<S> {
    frame: Frame,
    count: usize,
    row_key: RowKey<S>,
    row: Row<S>,
    estimate: f32,
    version: Option<u64>,
    append_only: bool,
}

impl<S: 'static> VirtualTimeline<S> {
    /// `count` rows, row `i` keyed `row_key(s, i)` and built by `row(s, i, t)` when it is near
    /// the view.
    pub fn new(
        key: impl Into<String>,
        count: usize,
        row_key: impl for<'a> Fn(&'a S, usize) -> Cow<'a, str> + 'static,
        row: impl Fn(&S, usize, Theme) -> El + 'static,
    ) -> Self {
        Self {
            frame: Frame::new(key.into()),
            count,
            row_key: Box::new(row_key),
            row: Box::new(row),
            estimate: ESTIMATE,
            version: None,
            append_only: false,
        }
    }

    /// What a row not yet drawn counts as, in points ([`ESTIMATE`] by default).
    pub fn estimate(mut self, points: f32) -> Self {
        self.estimate = points;
        self
    }

    /// The rows' keys are those of the last build with the same `version`, so they aren't read
    /// again. Bump it whenever rows are inserted above, removed, reordered or rekeyed.
    pub fn version(mut self, version: u64) -> Self {
        self.version = Some(version);
        self
    }

    /// A longer count only adds rows at the end, the rest keeping their keys in order: only the
    /// new keys are read. A shorter count or a new [`version`](Self::version) reads them all.
    pub fn append_only(mut self) -> Self {
        self.append_only = true;
        self
    }

    /// As [`Timeline::following`](super::Timeline::following).
    pub fn following(mut self, following: bool) -> Self {
        self.frame.following = following;
        self
    }

    /// As [`Timeline::label`](super::Timeline::label).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.frame.label = Some(label.into());
        self
    }

    /// As [`Timeline::empty`](super::Timeline::empty): it shows while `count` is 0.
    pub fn empty(mut self, empty: El) -> Self {
        self.frame.empty = Some(empty);
        self
    }

    /// As [`Timeline::over`](super::Timeline::over).
    pub fn over(mut self, over: El) -> Self {
        self.frame.over = Some(over);
        self
    }

    /// As [`Timeline::on_event`](super::Timeline::on_event).
    pub fn on_event(mut self, f: impl Fn(&mut S, Event) + 'static) -> Self {
        self.frame.on_event(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let (row_key, row) = (self.row_key, self.row);
        // Rows build during layout, after this returns: they get a theme over their own copy of
        // the palette.
        let (pal, k, hair, density) = (*t.p, t.k, t.hair, t.density);
        // A focused control whose row leaves the built window hands focus to the viewport, whose
        // scroll keys then keep working; Rune's own fallback would pick the next control on, out
        // of the conversation. Only a labelled viewport can take it.
        let viewport = self.frame.label.is_some().then(|| scroll_key(&self.frame.key));
        let build = move |s: &S, i| {
            let row = row(s, i, Theme { p: &pal, k, hair, density });
            match &viewport {
                Some(viewport) => row.focus_return(viewport.clone()),
                None => row,
            }
        };
        let mut rows = self.frame.rows().growth(GrowthSpec::default()).virtual_rows(self.count, self.estimate, move |s: &S, i| row_key(s, i), build);
        if let Some(version) = self.version {
            rows = rows.virtual_rows_version(version);
        }
        if self.append_only {
            rows = rows.virtual_rows_append_only();
        }
        self.frame.build(t, rows, self.count == 0)
    }
}

#[cfg(test)]
mod tests;
