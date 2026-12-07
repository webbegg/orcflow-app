use super::*;

#[test]
fn chat_suggest_debounce_is_due_a_tenth_of_a_second_after_the_last_keystroke() {
    let mut d = Debounce::new();
    assert_eq!(MENTION_DEBOUNCE, 0.1);
    assert!(!d.waiting() && !d.due(100.0) && d.due_at().is_none(), "nothing typed, nothing due");
    d.keystroke(10.0);
    assert_eq!(d.due_at(), Some(10.1));
    for (now, due) in [(10.0, false), (10.05, false), (10.099, false), (10.1, true), (10.5, true), (9.0, false)] {
        assert_eq!(d.due(now), due, "at {now}");
    }
}

#[test]
fn chat_suggest_debounce_each_keystroke_restarts_the_wait() {
    let mut d = Debounce::new();
    d.keystroke(1.0);
    d.keystroke(1.08);
    assert!(!d.due(1.1), "the first keystroke's wait is over, the second's is not");
    assert!(d.due(1.18));
    assert_eq!(d.fire(1.18), Some(2));
}

#[test]
fn chat_suggest_debounce_fire_takes_the_wait_once() {
    let mut d = Debounce::new();
    let first = d.keystroke(0.0);
    assert_eq!(d.fire(0.05), None, "not yet");
    assert!(d.waiting(), "still waiting");
    assert_eq!(d.fire(0.2), Some(first));
    assert!(!d.waiting() && !d.due(9.0), "taken");
    assert_eq!(d.fire(9.0), None);
}

#[test]
fn chat_suggest_debounce_drops_the_answer_to_an_older_attempt() {
    let mut d = Debounce::new();
    let first = d.keystroke(0.0);
    assert_eq!(d.fire(0.2), Some(first));
    assert!(d.accept(first), "the search in flight answers the latest query");
    let second = d.keystroke(0.3);
    assert_ne!(first, second);
    assert!(!d.accept(first), "the query moved on: the late answer is dropped");
    assert!(d.accept(second));
    assert!(!d.accept(second + 1) && !d.accept(0), "attempts nobody started are not answers");
}

#[test]
fn chat_suggest_debounce_cancel_drops_every_answer_on_its_way_and_the_wait() {
    let mut d = Debounce::new();
    let a = d.keystroke(0.0);
    assert_eq!(d.fire(1.0), Some(a));
    d.cancel();
    assert!(!d.accept(a), "the list closed before the answer came");
    assert!(!d.waiting());
    let b = d.keystroke(5.0);
    assert!(d.accept(b) && !d.accept(a), "a reopened list starts afresh");
}

#[test]
fn chat_suggest_debounce_a_clock_that_is_not_finite_never_strands_the_search() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut d = Debounce::new();
        d.keystroke(bad);
        assert!(d.due(0.0) && d.due(bad), "a keystroke at {bad} is due at once");
        assert_eq!(d.fire(0.0), Some(1));
        d.keystroke(1.0);
        assert!(!d.due(1.05), "{bad}: a good keystroke waits as usual");
        assert!(d.due(bad), "checked at {bad}: the wait cannot be told, so it is out");
        assert_eq!(d.fire(bad), Some(2));
        d.keystroke(f64::MAX);
        assert!(d.due_at().is_some_and(|at| !at.is_nan()));
    }
}

#[test]
fn chat_suggest_debounce_the_attempt_counter_wraps_instead_of_overflowing() {
    let mut d = Debounce { attempt: u64::MAX, ..Debounce::new() };
    assert_eq!(d.keystroke(0.0), 0);
    d.cancel();
    assert!(!d.accept(0));
}

#[test]
fn chat_suggest_searchable_is_some_text_without_a_space() {
    let cases =
        [("", false), ("   ", false), ("a", true), ("src/main.rs", true), ("two words", false), ("a\tb", false), (" a", false), ("日本", true)];
    for (query, want) in cases {
        assert_eq!(searchable(query), want, "{query:?}");
    }
}

#[test]
fn chat_suggest_word_is_the_first_word_lowercased() {
    let cases = [("", ""), ("Main", "main"), ("Fix Bug", "fix"), ("A B C", "a"), (" lead", ""), ("ÉCOLE x", "école")];
    for (query, want) in cases {
        assert_eq!(word(query), want, "{query:?}");
    }
}

#[test]
fn chat_suggest_stale_is_a_list_that_answers_another_query() {
    assert!(stale(None, "a"), "nothing was found yet");
    assert!(stale(Some("a"), "ab"));
    assert!(stale(Some("ab"), "a"));
    assert!(!stale(Some("ab"), "ab"));
    assert!(stale(Some("AB"), "ab"), "the query is exact");
    assert!(!stale(Some(""), ""));
}
