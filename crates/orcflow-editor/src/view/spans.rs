//! A line's spans: its syntax colours with the find matches' washes under them.
//!
//! Ported from opencode-rune's `opencode-code-view` (`CodeLook::spans`, `layer_spans`, MIT, see
//! `NOTICE`): the foreground colours and the grounds are cut at each other's edges, so a match
//! inside a string keeps the string's colour on its wash. The matches are the app's, as byte
//! ranges of the doc's whole text ([`Matches`]); a line takes the ones that touch it.

use std::collections::BTreeSet;
use std::ops::Range;
use std::rc::Rc;

use rune::{Color, Span};
use rune_kit::syntax::Highlight;

use crate::look::CodeLook;

/// The app's find matches: byte ranges of the doc's text in order, and the active one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Matches {
    /// The ranges, in order of their start, none empty, none overlapping.
    pub(crate) ranges: Rc<[Range<usize>]>,
    /// The index of the active one in `ranges`.
    active: Option<usize>,
}

impl Matches {
    /// `ranges` (empty ones dropped; put in order if they are not; one that overlaps a match
    /// before it dropped, so each line finds its matches by a binary search), `active` the index
    /// among the ranges as given. [`Find`](crate::find::Find) gives them so already, and its
    /// [`shared`](crate::find::Find::shared) list is then kept as it is, not copied.
    pub fn new(ranges: impl Into<Rc<[Range<usize>]>>, active: Option<usize>) -> Matches {
        let ranges = ranges.into();
        if ranges.iter().all(|r| r.start < r.end) && ranges.windows(2).all(|w| w[0].end <= w[1].start) {
            let active = active.filter(|&i| i < ranges.len());
            return Matches { ranges, active };
        }
        let mut items: Vec<(Range<usize>, bool)> =
            ranges.iter().cloned().enumerate().filter(|(_, r)| r.start < r.end).map(|(i, r)| (r, Some(i) == active)).collect();
        if !items.windows(2).all(|w| w[0].0.start <= w[1].0.start) {
            items.sort_by_key(|(r, _)| r.start);
        }
        let mut end = 0;
        items.retain(|(r, _)| {
            let keep = r.start >= end;
            if keep {
                end = r.end;
            }
            keep
        });
        let active = items.iter().position(|(_, a)| *a);
        Matches { ranges: items.into_iter().map(|(r, _)| r).collect(), active }
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    /// The matches that touch the line at byte range `line` of the text, as byte ranges of the
    /// line (a match across the line's end is cut at it), each with whether it is the active one.
    pub fn in_line(&self, line: (usize, usize)) -> Vec<(Range<usize>, bool)> {
        let (a, b) = line;
        let from = self.ranges.partition_point(|r| r.end <= a);
        let mut out = Vec::new();
        for (i, r) in self.ranges.iter().enumerate().skip(from) {
            if r.start >= b {
                break;
            }
            let (s, e) = (r.start.max(a) - a, r.end.min(b) - a);
            if s < e {
                out.push((s..e, self.active == Some(i)));
            }
        }
        out
    }
}

/// `fg` (coloured spans of a line of `len` bytes) with the washes `bgs` under them: the line cut
/// at every edge of either, each piece taking the colour and weight of the first span over it
/// and the last wash over it. Pieces with neither are left out. With no washes, `fg` as it is.
///
/// One sweep over the edges in order, keeping which spans and washes are open, so a minified
/// line with thousands of spans and matches costs about as much as it has edges.
pub fn layer(len: usize, fg: &[Span], bgs: &[(Range<usize>, Color)]) -> Vec<Span> {
    if bgs.is_empty() {
        return fg.to_vec();
    }
    // Each edge, where it is on the line, and which span (`fg`) or wash (`bgs`) opens or closes.
    let fgs = fg.iter().enumerate().map(|(i, s)| (Over::Fg(i), s.start as usize, s.end as usize));
    let washes = bgs.iter().enumerate().map(|(i, (r, _))| (Over::Bg(i), r.start, r.end));
    let mut edges: Vec<(usize, bool, Over)> = Vec::with_capacity(2 * (fg.len() + bgs.len()));
    for (over, start, end) in fgs.chain(washes) {
        edges.push((start.min(len), true, over));
        edges.push((end.min(len), false, over));
    }
    edges.sort_unstable_by_key(|&(at, ..)| at);
    let (mut open_fg, mut open_bg) = (BTreeSet::new(), BTreeSet::new());
    let mut out = Vec::new();
    let mut from = None;
    for (at, opens, over) in edges {
        if let Some(a) = from.filter(|&a| a < at) {
            let over = open_fg.first().map(|&i: &usize| &fg[i]);
            let bg = open_bg.last().map(|&i: &usize| bgs[i].1);
            if over.is_some() || bg.is_some() {
                out.push(Span { color: over.and_then(|s| s.color), weight: over.and_then(|s| s.weight), bg, ..Span::new(a, at) });
            }
        }
        from = Some(at);
        // A piece is covered by what spans the whole of it: an empty or reversed one covers none.
        let (set, i) = match over {
            Over::Fg(i) => (&mut open_fg, i),
            Over::Bg(i) => (&mut open_bg, i),
        };
        let (start, end) = match over {
            Over::Fg(i) => (fg[i].start as usize, fg[i].end as usize),
            Over::Bg(i) => (bgs[i].0.start, bgs[i].0.end),
        };
        if start < end.min(len) {
            if opens {
                set.insert(i);
            } else {
                set.remove(&i);
            }
        }
    }
    out
}

/// What an edge in [`layer`] belongs to: a span of the foreground or a wash, by its index.
#[derive(Clone, Copy)]
enum Over {
    Fg(usize),
    Bg(usize),
}

/// The spans of a line of `len` bytes: its syntax `highlights` coloured in `look`'s theme, and
/// the washes of its find `matches` (the active one stronger) under them.
pub fn line_spans(look: &CodeLook, len: usize, highlights: &[Highlight], matches: &[(Range<usize>, bool)]) -> Vec<Span> {
    let fg = look.syntax.spans(highlights, 0);
    let bgs: Vec<_> = matches.iter().map(|(r, active)| (r.clone(), if *active { look.found_active } else { look.found })).collect();
    layer(len, &fg, &bgs)
}

#[cfg(test)]
mod tests;
