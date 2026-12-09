use rune_kit::syntax::{Paint, Syntax};

use super::*;

#[test]
fn editor_doc_band_math_groups_lines_in_128s() {
    for (lines, want) in [(0, 0), (1, 1), (128, 1), (129, 2), (256, 2), (257, 3), (100_000, 782)] {
        assert_eq!(band_count(lines), want, "{lines} lines");
    }
    for (n, want) in [(0, 0), (1, 0), (128, 0), (129, 1), (256, 1), (257, 2), (100_000, 781)] {
        assert_eq!(band_of(n), want, "line {n}");
    }
}

#[test]
fn editor_doc_band_lines_stop_at_the_files_end_and_are_empty_past_it() {
    assert_eq!(band_lines(0, 300), 1..129);
    assert_eq!(band_lines(1, 300), 129..257);
    assert_eq!(band_lines(2, 300), 257..301, "the last band is short");
    assert_eq!(band_lines(0, 128), 1..129, "a full band is a band");
    assert_eq!(band_lines(1, 128).len(), 0, "no line past the end");
    assert_eq!(band_lines(5, 10).len(), 0, "a band far past it too");
    assert_eq!(band_lines(0, 0).len(), 0);
    for lines in [1, 127, 128, 129, 1000] {
        let all: usize = (0..band_count(lines)).map(|b| band_lines(b, lines).len()).sum();
        assert_eq!(all, lines, "the bands hold every line once ({lines})");
    }
}

fn rust(lines: usize) -> Lines {
    Lines::new(&(1..=lines).map(|n| format!("let v{n} = {n};")).collect::<Vec<_>>().join("\n"))
}

#[test]
fn editor_doc_band_colours_each_line_in_its_own_bytes() {
    let lines = Lines::new("fn main() {\n    let s = \"hi\";\n}");
    let band = Band::new(Some("rust"), &lines, 0);
    let kinds = |n: usize| band.line(n).iter().map(|(r, p)| (r.clone(), *p)).collect::<Vec<_>>();
    let keyword = kinds(1).into_iter().find(|(_, p)| *p == Paint::Kind(Syntax::Keyword));
    assert_eq!(keyword.map(|(r, _)| r.start), Some(0), "fn is a keyword at the line's start: {:?}", kinds(1));
    let text = lines.line(2).unwrap_or("");
    let string = kinds(2).into_iter().find(|(_, p)| *p == Paint::Kind(Syntax::String));
    let (range, _) = string.expect("the string is coloured");
    assert_eq!(&text[range], "\"hi\"", "ranges are bytes of the line, not of the file");
    for n in 1..=3 {
        assert!(band.line(n).iter().all(|(r, _)| r.end <= lines.line(n).map_or(0, str::len)), "line {n} stays inside itself");
    }
}

#[test]
fn editor_doc_band_without_a_language_is_plain() {
    let lines = rust(10);
    let band = Band::new(None, &lines, 0);
    assert!((1..=10).all(|n| band.line(n).is_empty()));
}

#[test]
fn editor_doc_band_asks_only_for_its_own_lines() {
    let lines = rust(300);
    let band = Band::new(Some("rust"), &lines, 1);
    assert!(band.line(128).is_empty(), "line 128 is the band before");
    assert!(!band.line(129).is_empty() && !band.line(256).is_empty(), "its own lines are coloured");
    assert!(band.line(257).is_empty(), "line 257 is the band after");
    assert!(band.line(0).is_empty());
}

#[test]
fn editor_doc_band_reads_the_lines_before_it_so_an_open_comment_keeps_its_colour() {
    let mut text = String::from("/*\n");
    text.push_str(&"still in the comment\n".repeat(200));
    text.push_str("*/\nfn after() {}");
    let lines = Lines::new(&text);
    let band = Band::new(Some("rust"), &lines, 1);
    let comment = band.line(150).iter().any(|(_, p)| *p == Paint::Kind(Syntax::Comment));
    assert!(comment, "a line deep in a comment opened in the band before is a comment: {:?}", band.line(150));
}

/// `lines` lines of Rust, each `width` bytes or so long: a string and its line's number (a few
/// ranges a line), or `dense`, an array of numbers (two ranges every three bytes).
fn wide_rust(lines: usize, width: usize, dense: bool) -> Lines {
    let body = if dense { "1, ".repeat(width / 3) } else { format!("\"{}\", ", "a".repeat(width)) };
    Lines::new(&(1..=lines).map(|n| format!("let v{n} = [{body}{n}];")).collect::<Vec<_>>().join("\n"))
}

/// Whether line `n` of `band` has a number coloured at its end: the last `{n}` before `];`.
fn ends_coloured(band: &Band, lines: &Lines, n: usize) -> bool {
    let len = lines.line(n).map_or(0, str::len);
    band.line(n).iter().any(|(r, p)| *p == Paint::Kind(Syntax::Number) && r.end + 2 == len)
}

#[test]
fn editor_doc_band_rune_kit_colours_at_most_highlight_max_of_a_source() {
    // What `Band` works around: if rune-kit colours more one day, the bands can be one call again.
    let code = "let v = 1;\n".repeat(HIGHLIGHT_MAX / 10);
    let found = Highlighter::builtin().highlight(Some("rust"), &code);
    let last = found.last().map_or(0, |(r, _)| r.end);
    assert!(code.len() > HIGHLIGHT_MAX && last <= HIGHLIGHT_MAX, "coloured to {last} of {}", code.len());
    let dense = "1,".repeat(HIGHLIGHT_RANGES);
    let found = Highlighter::builtin().highlight(Some("rust"), &dense);
    assert_eq!(found.len(), HIGHLIGHT_RANGES, "and at most HIGHLIGHT_RANGES ranges, of {} tokens", 2 * HIGHLIGHT_RANGES);
}

#[test]
fn editor_doc_band_colours_a_band_of_dense_lines_to_its_last_line() {
    // 4 KiB lines of numbers: 2,700 ranges each, so a part of 96 KiB of them (24 lines) reaches
    // HIGHLIGHT_RANGES before its bytes reach HIGHLIGHT_MAX.
    let lines = wide_rust(BAND_LINES, 4 * 1024, true);
    let band = Band::new(Some("rust"), &lines, 0);
    for n in band_lines(0, lines.len()) {
        assert!(ends_coloured(&band, &lines, n), "line {n}: {:?}", band.line(n).last());
    }
}

#[test]
fn editor_doc_band_colours_a_band_of_long_lines_to_its_last_line() {
    // 128 lines of 4 KiB: half a megabyte in one band, four times what one call colours.
    let lines = wide_rust(BAND_LINES * 2, 4 * 1024, false);
    for b in 0..2 {
        let band = Band::new(Some("rust"), &lines, b);
        for n in band_lines(b, lines.len()) {
            assert!(ends_coloured(&band, &lines, n), "band {b}, line {n}: {:?}", band.line(n).last());
        }
    }
}

#[test]
fn editor_doc_band_of_dense_lines_after_dense_lines_is_coloured_to_its_last_line() {
    // A range a byte: CONTEXT_BYTES of the lines before reach HIGHLIGHT_RANGES on their own, so
    // a part of one line with all that context still comes back capped.
    let dense = "1,".repeat(2_000);
    let lines = Lines::new(&(1..=BAND_LINES * 2).map(|n| format!("let v{n} = [{dense}{n}];")).collect::<Vec<_>>().join("\n"));
    let band = Band::new(Some("rust"), &lines, 1);
    for n in band_lines(1, lines.len()) {
        assert!(ends_coloured(&band, &lines, n), "line {n}: {:?}", band.line(n).last());
    }
}

#[test]
fn editor_doc_band_of_long_lines_reads_the_lines_before_each_part() {
    // 400 KiB of long lines, then a comment opened and short lines in it: whichever part they
    // fall in reads the opening (it is in that part, or within CONTEXT_BYTES before it). One
    // opened further back than CONTEXT_BYTES draws plain, as across bands.
    const LONG: usize = 100;
    let mut text = format!("let v = \"{}\";\n", "a".repeat(4 * 1024)).repeat(LONG);
    text.push_str("/*\n");
    text.push_str(&"still in the comment\n".repeat(BAND_LINES - LONG - 2));
    text.push_str("*/");
    let lines = Lines::new(&text);
    let band = Band::new(Some("rust"), &lines, 0);
    for n in LONG + 2..BAND_LINES {
        assert!(band.line(n).iter().any(|(_, p)| *p == Paint::Kind(Syntax::Comment)), "line {n}: {:?}", band.line(n));
    }
}

#[test]
fn editor_doc_band_split_cuts_ranges_at_line_breaks_and_drops_context() {
    // "ab\ncd\n" with context "xx\n" before it: lines start at 3 and 6, the text ends at 9.
    let found = vec![(0..2, Paint::Kind(Syntax::Keyword)), (4..7, Paint::Kind(Syntax::String)), (7..8, Paint::Kind(Syntax::Number))];
    let got = split(&found, &[3, 6, 9]);
    assert_eq!(got.len(), 2);
    assert_eq!(got[0], [(1..2, Paint::Kind(Syntax::String))], "a range in line one, moved to its start");
    assert_eq!(got[1], [(0..1, Paint::Kind(Syntax::String)), (1..2, Paint::Kind(Syntax::Number))]);
    assert!(split(&found, &[]).is_empty() && split(&found, &[0]).is_empty(), "no lines, nothing");
}
