use rune_kit::syntax::{Paint, Syntax};
use sleipnir_ui::elements::testing::both;

use super::*;

fn red() -> Color {
    Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 }
}

fn blue() -> Color {
    Color { r: 0.0, g: 0.0, b: 1.0, a: 1.0 }
}

fn ranges(m: &Matches, line: (usize, usize)) -> Vec<(usize, usize, bool)> {
    m.in_line(line).into_iter().map(|(r, a)| (r.start, r.end, a)).collect()
}

#[test]
fn editor_view_matches_are_laid_against_each_line_of_the_text() {
    // "ab\ncd ab\nab": lines are 0..2, 3..8, 9..11.
    let m = Matches::new(vec![0..2, 6..8, 9..11], Some(1));
    assert_eq!(ranges(&m, (0, 2)), [(0, 2, false)]);
    assert_eq!(ranges(&m, (3, 8)), [(3, 5, true)], "the second is the active one, in its line's bytes");
    assert_eq!(ranges(&m, (9, 11)), [(0, 2, false)]);
    assert!(ranges(&m, (2, 2)).is_empty(), "an empty line has no match");
}

#[test]
fn editor_view_overlapping_matches_keep_the_first_so_none_is_lost_from_a_line() {
    let m = Matches::new(vec![2..9, 4..6, 12..14], Some(2));
    assert_eq!(ranges(&m, (0, 20)), [(2, 9, false), (12, 14, true)], "the one inside the first is dropped; the active one keeps its mark");
    let m = Matches::new(vec![10..12, 0..30, 40..41], None);
    assert_eq!(ranges(&m, (35, 45)), [(5, 6, false)], "a long one does not hide the one after it");
}

#[test]
fn editor_view_a_match_across_a_lines_end_is_cut_at_it() {
    let m = Matches::new(vec![4..14, 30..31], None);
    assert_eq!(ranges(&m, (0, 6)), [(4, 6, false)]);
    assert_eq!(ranges(&m, (7, 12)), [(0, 5, false)], "a line it covers whole");
    assert_eq!(ranges(&m, (13, 20)), [(0, 1, false)]);
    assert!(ranges(&m, (14, 20)).is_empty(), "a match ends before the byte it ends at");
    assert!(ranges(&m, (0, 4)).is_empty());
}

#[test]
fn editor_view_matches_drop_empty_ranges_and_keep_their_active_one_when_put_in_order() {
    let m = Matches::new(vec![10..12, 3..3, 0..2], Some(2));
    assert!(!m.is_empty());
    assert_eq!(ranges(&m, (0, 20)), [(0, 2, true), (10, 12, false)], "in order, the active still the one at index 2");
    let none = Matches::new(vec![5..5, 7..7], Some(0));
    assert!(none.is_empty(), "an empty match is no match");
    assert!(Matches::default().in_line((0, 9)).is_empty());
    assert_eq!(ranges(&Matches::new(vec![0..1, 2..3], Some(9)), (0, 5)), [(0, 1, false), (2, 3, false)], "an active index past the end is none");
}

fn spans(of: &[Span]) -> Vec<(u32, u32, Option<Color>, Option<Color>)> {
    of.iter().map(|s| (s.start, s.end, s.color, s.bg)).collect()
}

#[test]
fn editor_view_layering_cuts_at_every_edge_and_keeps_the_foreground_under_a_wash() {
    let fg = [Span { color: Some(red()), ..Span::new(0, 6) }];
    let out = layer(10, &fg, &[(2..4, blue())]);
    assert_eq!(
        spans(&out),
        [(0, 2, Some(red()), None), (2, 4, Some(red()), Some(blue())), (4, 6, Some(red()), None)],
        "a wash inside a coloured span splits it, the colour carrying on"
    );
}

#[test]
fn editor_view_layering_a_wash_alone_and_across_two_spans() {
    let fg = [Span { color: Some(red()), ..Span::new(0, 3) }, Span { color: Some(blue()), weight: Some(700.0), ..Span::new(3, 6) }];
    let out = layer(10, &fg, &[(2..8, blue())]);
    assert_eq!(
        spans(&out),
        [(0, 2, Some(red()), None), (2, 3, Some(red()), Some(blue())), (3, 6, Some(blue()), Some(blue())), (6, 8, None, Some(blue()))]
    );
    assert_eq!(out[2].weight, Some(700.0), "a span's weight goes with it");
    assert_eq!(out[3].weight, None);
}

#[test]
fn editor_view_layering_with_no_washes_is_the_foreground_and_clamps_to_the_line() {
    let fg = vec![Span { color: Some(red()), ..Span::new(1, 4) }];
    assert_eq!(layer(10, &fg, &[]), fg);
    assert!(layer(10, &[], &[]).is_empty());
    let out = layer(5, &[], &[(3..99, red())]);
    assert_eq!(spans(&out), [(3, 5, None, Some(red()))], "a wash past the line's end stops at it");
    let later = layer(9, &[], &[(0..6, red()), (2..4, blue())]);
    assert_eq!(later[1].bg, Some(blue()), "the later wash is over the earlier");
}

/// `layer` as first written: each piece looks through every span and every wash. The sweep must
/// give the same pieces.
fn layer_by_search(len: usize, fg: &[Span], bgs: &[(Range<usize>, Color)]) -> Vec<Span> {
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

#[test]
fn editor_view_layering_gives_the_pieces_a_search_of_every_span_gives() {
    // A small generator, so the cases are the same on every run.
    let mut seed = 0x2545_f491_u64;
    let mut next = |below: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % below
    };
    let colours = [red(), blue(), Color { r: 0.0, g: 1.0, b: 0.0, a: 0.5 }];
    for case in 0..500 {
        let len = next(40);
        let mut at = 0;
        let mut fg = Vec::new();
        // Syntax spans: mostly in order and apart, some past the line's end, some overlapping the
        // one before (the first over a piece wins), some empty or reversed.
        while at < len + 5 && fg.len() < 8 {
            let start = if next(4) == 0 { at.saturating_sub(next(4)) } else { at + next(4) };
            let end = if next(8) == 0 { start.saturating_sub(next(3)) } else { start + next(6) };
            fg.push(Span { color: Some(colours[next(3)]), weight: (next(2) == 0).then_some(700.0), ..Span::new(start, end) });
            at = end.max(start + 1);
        }
        // Washes in any order, overlapping, empty, reversed and past the end too.
        let bgs: Vec<_> = (0..next(7))
            .map(|_| {
                let start = next(len + 8);
                let end = if next(6) == 0 { start.saturating_sub(next(4)) } else { start + next(9) };
                (start..end, colours[next(3)])
            })
            .collect();
        assert_eq!(layer(len, &fg, &bgs), layer_by_search(len, &fg, &bgs), "case {case}: {len} {fg:?} {bgs:?}");
    }
}

#[test]
fn editor_view_layering_a_drawn_line_full_of_spans_and_matches_is_quick() {
    use crate::doc::text::DRAW_MAX;
    use crate::find::FIND_MAX;
    // A minified line: a span every two bytes of what is drawn, and the find's every match
    // touching it (the line goes on past the cut). Searching every span per piece takes seconds.
    let fg: Vec<Span> = (0..DRAW_MAX / 2).map(|i| Span { color: Some(red()), ..Span::new(i * 2, i * 2 + 1) }).collect();
    let bgs: Vec<_> = (0..FIND_MAX).map(|i| (i * 3..i * 3 + 1, blue())).collect();
    let start = std::time::Instant::now();
    for _ in 0..LINES {
        assert!(!layer(DRAW_MAX, &fg, &bgs).is_empty());
    }
    let took = start.elapsed();
    assert!(took < std::time::Duration::from_millis(QUICK_MS), "{took:?}");
}

/// How many such lines the test lays: four lines would take a search per piece some ten seconds.
const LINES: usize = 4;

/// What `layer` may take for those lines: far over what a sweep needs (a few milliseconds each,
/// unoptimised, under load), far under what a search per piece needs (2.4 s each).
const QUICK_MS: u64 = 1_000;

#[test]
fn editor_view_a_lines_spans_are_its_syntax_with_matches_stronger_when_active() {
    for t in both() {
        let look = CodeLook::new(t);
        let line = "let x";
        let hl = vec![(0..3, Paint::Kind(Syntax::Keyword))];
        let plain = line_spans(&look, line.len(), &hl, &[]);
        assert_eq!(plain.len(), 1);
        assert_eq!(plain[0].color, Some(look.syntax.color(Syntax::Keyword)), "the theme's keyword colour");
        let lit = line_spans(&look, line.len(), &hl, &[(0..2, false), (4..5, true)]);
        let wash = |at: u32| lit.iter().find(|s| s.start == at).and_then(|s| s.bg);
        assert_eq!(wash(0), Some(look.found));
        assert_eq!(wash(4), Some(look.found_active));
        assert_eq!(lit.iter().find(|s| s.start == 0).and_then(|s| s.color), Some(look.syntax.color(Syntax::Keyword)));
    }
}
