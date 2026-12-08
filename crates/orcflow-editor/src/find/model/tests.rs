// Matches are lists of ranges: a one-match list is a one-range array, on purpose.
#![allow(clippy::single_range_in_vec_init)]

use super::*;

fn found(query: &str, text: &str) -> Vec<Range<usize>> {
    let mut f = Find::default();
    f.set_query(query, text);
    f.matches().to_vec()
}

fn at(query: &str, text: &str) -> Find {
    let mut f = Find::default();
    f.set_query(query, text);
    f
}

#[test]
fn editor_find_matches_fold_case_and_report_byte_ranges_of_the_text_as_given() {
    let cases: [(&str, &str, &[Range<usize>]); 9] = [
        ("fn", "fn main() { Fn(FN) }", &[0..2, 12..14, 15..17]),
        ("FN", "fn", &[0..2]),
        ("straße", "STRASSE", &[0..7]),
        ("strasse", "Straße", &[0..7]),
        ("viet", "Tiếng Việt", &[8..14]),
        ("việt", "viet Việt", &[5..11]),
        ("ÉCOLE", "école", &[0..6]),
        ("ＡＰＩ", "an api", &[3..6]),
        ("日本", "x日本y", &[1..7]),
    ];
    for (query, text, want) in cases {
        assert_eq!(found(query, text), want, "{query:?} in {text:?}");
    }
    for m in found("é", "aé€é") {
        assert!("aé€é".is_char_boundary(m.start) && "aé€é".is_char_boundary(m.end), "{m:?}");
    }
}

#[test]
fn editor_find_shared_hands_out_its_one_list_of_matches_without_a_copy() {
    let f = at("a", "a b a");
    let (one, two) = (f.shared(), f.shared());
    assert!(std::rc::Rc::ptr_eq(&one, &two), "one list, however many builds ask");
    assert_eq!(&*one, f.matches());
}

#[test]
fn editor_find_matches_do_not_overlap_and_a_repeat_resumes_after_each() {
    assert_eq!(found("aa", "aaa"), [0..2]);
    assert_eq!(found("aa", "aaaa"), [0..2, 2..4]);
    assert_eq!(found("aba", "ababa"), [0..3]);
    assert_eq!(found("a", "aaa"), [0..1, 1..2, 2..3]);
}

#[test]
fn editor_find_an_empty_query_or_an_empty_text_has_no_matches() {
    for (query, text) in [("", "text"), ("", ""), ("x", ""), ("zzz", "text")] {
        let f = at(query, text);
        assert!(f.matches().is_empty() && f.total() == 0 && !f.capped(), "{query:?} in {text:?}");
        assert_eq!((f.active(), f.active_range()), (None, None));
    }
    let mut f = at("a", "banana");
    assert_eq!(f.total(), 3);
    f.set_query("", "banana");
    assert!(f.matches().is_empty() && f.active().is_none(), "clearing the query clears the matches");
    assert_eq!(f.step(true), None, "no match to step to");
    assert_eq!(f.step(false), None);
}

#[test]
fn editor_find_the_first_match_is_active_when_none_was() {
    let f = at("a", "banana");
    assert_eq!((f.active(), f.active_range()), (Some(0), Some(1..2)));
    assert_eq!(f.query(), "a");
}

#[test]
fn editor_find_stops_at_the_cap_and_says_it_was_cut() {
    let text = "a".repeat(FIND_MAX + 5);
    let f = at("a", &text);
    assert_eq!((f.total(), f.capped()), (FIND_MAX, true));
    assert_eq!(f.matches().last(), Some(&(FIND_MAX - 1..FIND_MAX)));
    let exactly = at("a", &text[..FIND_MAX]);
    assert_eq!((exactly.total(), exactly.capped()), (FIND_MAX, false), "exactly the cap is not cut");
    let mut small = Find::default().with_max(2);
    small.set_query("a", "banana");
    assert_eq!((small.total(), small.capped()), (2, true));
    small.set_query("n", "banana");
    assert_eq!((small.total(), small.capped()), (2, false), "the flag follows the last search");
}

#[test]
fn editor_find_step_wraps_forward_and_back() {
    let mut f = at("a", "banana");
    let walk: Vec<_> = (0..4).map(|_| f.step(true).map(|m| m.start)).collect();
    assert_eq!(walk, [Some(3), Some(5), Some(1), Some(3)], "forward wraps past the last");
    let mut f = at("a", "banana");
    let walk: Vec<_> = (0..4).map(|_| f.step(false).map(|m| m.start)).collect();
    assert_eq!(walk, [Some(5), Some(3), Some(1), Some(5)], "back wraps before the first");
    let mut one = at("b", "banana");
    assert_eq!((one.step(true), one.step(false)), (Some(0..1), Some(0..1)), "one match steps onto itself");
}

#[test]
fn editor_find_a_longer_query_keeps_the_active_match_where_it_was() {
    let text = "foo fox foo fox foo";
    let mut f = at("fo", text);
    f.step(true);
    f.step(true);
    assert_eq!(f.active_range(), Some(8..10), "on the third");
    f.set_query("foo", text);
    assert_eq!(f.active_range(), Some(8..11), "still on the one at 8");
    f.set_query("fox", text);
    assert_eq!(f.active_range(), Some(12..15), "no fox at 8: the nearest one after");
    f.set_query("f", text);
    assert_eq!(f.active_range(), Some(12..13), "a shorter query keeps the place too");
}

#[test]
fn editor_find_when_none_follows_the_last_match_is_active() {
    let mut f = at("fo", "fox foo bar");
    f.step(true);
    assert_eq!(f.active_range(), Some(4..6));
    f.set_query("fox", "fox foo bar");
    assert_eq!(f.active_range(), Some(0..3), "the only match, before the old place, is the nearest");
    let mut g = at("a", "a b a b a");
    g.step(true);
    g.step(true);
    g.set_query("a", "a b a b ");
    assert_eq!(g.active_range(), Some(4..5), "the text lost the match it was on: the last before it");
}

#[test]
fn editor_find_a_changed_text_keeps_the_active_match_nearest_its_old_start() {
    let mut f = at("ab", "ab ab ab");
    f.step(true);
    assert_eq!(f.active_range(), Some(3..5));
    f.set_text("xxab ab ab");
    assert_eq!(f.active_range(), Some(5..7), "the text shifted: the nearest at or after byte 3");
    f.set_text("ab");
    assert_eq!(f.active_range(), Some(0..2));
    f.set_text("zz");
    assert_eq!((f.total(), f.active()), (0, None));
    f.set_text("ab ab");
    assert_eq!(f.active_range(), Some(0..2), "found again from the top once the active one was lost");
}

#[test]
fn editor_find_near_moves_the_active_match_to_a_byte() {
    let mut f = at("a", "banana");
    for (byte, want) in [(0, 1), (2, 3), (3, 3), (4, 5), (6, 5), (100, 5)] {
        f.near(byte);
        assert_eq!(f.active_range().map(|m| m.start), Some(want), "near {byte}");
    }
    let mut none = at("x", "banana");
    none.near(3);
    assert_eq!(none.active(), None);
}

#[test]
fn editor_find_turkish_folds_the_dotted_and_dotless_i() {
    let mut tr = Find::for_language("tr");
    tr.set_query("ı", "I");
    assert_eq!(tr.matches(), [0..1], "I is ı in Turkish");
    let mut en = Find::for_language("en");
    en.set_query("ı", "I");
    assert!(en.matches().is_empty(), "and not elsewhere");
}
