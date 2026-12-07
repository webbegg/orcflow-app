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
