//! A line's spans: its syntax colours with the find matches' washes under them.
//!
//! Ported from opencode-rune's `opencode-code-view` (`CodeLook::spans`, `layer_spans`, MIT, see
//! `NOTICE`): the foreground colours and the grounds are cut at each other's edges, so a match
//! inside a string keeps the string's colour on its wash. The matches are the app's, as byte
//! ranges of the doc's whole text ([`Matches`]); a line takes the ones that touch it.

use std::ops::Range;

use rune::{Color, Span};
use rune_kit::syntax::Highlight;

use crate::look::CodeLook;

/// The app's find matches: byte ranges of the doc's text in order, and the active one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Matches {
    /// Each range with whether it is the active match, in order of their start.
    items: Vec<(Range<usize>, bool)>,
}

impl Matches {
    /// `ranges` (empty ones dropped; put in order if they are not; one that overlaps a match
    /// before it dropped, so each line finds its matches by a binary search), `active` the index
    /// among the ranges as given. [`Find`](crate::find::Find) gives them so already.
    pub fn new(ranges: Vec<Range<usize>>, active: Option<usize>) -> Matches {
        let mut items: Vec<(Range<usize>, bool)> =
            ranges.into_iter().enumerate().filter(|(_, r)| r.start < r.end).map(|(i, r)| (r, Some(i) == active)).collect();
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
        Matches { items }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The matches that touch the line at byte range `line` of the text, as byte ranges of the
    /// line (a match across the line's end is cut at it), each with whether it is the active one.
    pub fn in_line(&self, line: (usize, usize)) -> Vec<(Range<usize>, bool)> {
        let (a, b) = line;
        let from = self.items.partition_point(|(r, _)| r.end <= a);
        let mut out = Vec::new();
        for (r, active) in &self.items[from..] {
            if r.start >= b {
                break;
            }
            let (s, e) = (r.start.max(a) - a, r.end.min(b) - a);
            if s < e {
                out.push((s..e, *active));
            }
        }
        out
    }
}

/// `fg` (coloured spans of a line of `len` bytes) with the washes `bgs` under them: the line cut
/// at every edge of either, each piece taking the colour and weight of the span over it and the
/// last wash over it. Pieces with neither are left out. With no washes, `fg` as it is.
pub fn layer(len: usize, fg: &[Span], bgs: &[(Range<usize>, Color)]) -> Vec<Span> {
    if bgs.is_empty() {
        return fg.to_vec();
    }
    let mut cuts: Vec<usize> = fg
        .iter()
        .flat_map(|s| [s.start as usize, s.end as usize])
        .chain(bgs.iter().flat_map(|(r, _)| [r.start, r.end]))
        .map(|c| c.min(len))
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    let mut out = Vec::new();
    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let over = fg.iter().find(|s| s.start as usize <= a && b <= s.end as usize);
        let bg = bgs.iter().rfind(|(r, _)| r.start <= a && b <= r.end).map(|(_, c)| *c);
        if over.is_some() || bg.is_some() {
            out.push(Span { color: over.and_then(|s| s.color), weight: over.and_then(|s| s.weight), bg, ..Span::new(a, b) });
        }
    }
    out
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
