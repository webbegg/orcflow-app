use super::*;

fn items() -> Vec<Item> {
    vec![
        Item::new("1", "README.md").detail("docs"),
        Item::new("2", "main.rs").detail("src/app"),
        Item::new("3", "domain.rs").detail("src"),
        Item::new("4", "app-main.rs").detail("src"),
        Item::new("5", "Cargo.toml"),
        Item::new("6", "Mainframe.txt").detail("notes"),
        Item::new("7", "lib.rs").detail("src/main"),
    ]
}

fn ids<'a>(kept: &[&'a Item]) -> Vec<&'a str> {
    kept.iter().map(|i| i.id.as_str()).collect()
}

#[test]
fn chat_suggest_filter_empty_query_keeps_everything_in_order() {
    let all = items();
    assert_eq!(ids(&filter(&all, "")), ["1", "2", "3", "4", "5", "6", "7"]);
    assert!(filter(&[], "").is_empty());
}

#[test]
fn chat_suggest_filter_ranks_label_prefix_then_word_prefix_then_anywhere() {
    let all = items();
    // "main": a label prefix for main.rs (2) and Mainframe.txt (6); a word prefix for app-main.rs
    // (4); inside the label of domain.rs (3) and the detail of lib.rs (7).
    assert_eq!(ids(&filter(&all, "main")), ["2", "6", "4", "3", "7"]);
}

#[test]
fn chat_suggest_filter_is_stable_within_a_rank() {
    let all = vec![
        Item::new("b", "beta"),
        Item::new("a2", "alpha two"),
        Item::new("a1", "alpha one"),
        Item::new("c", "xalpha"),
        Item::new("d", "x").detail("alpha"),
    ];
    assert_eq!(ids(&filter(&all, "alpha")), ["a2", "a1", "c", "d"], "prefixes in the app's order, then the rest in the app's order");
}

#[test]
fn chat_suggest_filter_folds_case_on_both_sides() {
    let all = items();
    assert_eq!(ids(&filter(&all, "READ")), ["1"]);
    assert_eq!(ids(&filter(&all, "cargo")), ["5"]);
    assert_eq!(ids(&filter(&all, "MAINF")), ["6"]);
    let accents = vec![Item::new("a", "Éclair"), Item::new("b", "été").detail("ÉCOLE")];
    assert_eq!(ids(&filter(&accents, "é")), ["a", "b"]);
    assert_eq!(ids(&filter(&accents, "école")), ["b"]);
}

#[test]
fn chat_suggest_filter_matches_the_detail_but_ranks_it_last() {
    let all = items();
    assert_eq!(ids(&filter(&all, "docs")), ["1"]);
    assert_eq!(ids(&filter(&all, "notes")), ["6"]);
    let mixed = vec![Item::new("d", "zzz").detail("tool"), Item::new("l", "tooling")];
    assert_eq!(ids(&filter(&mixed, "tool")), ["l", "d"]);
}

#[test]
fn chat_suggest_filter_word_prefix_splits_on_anything_that_is_not_a_letter_or_digit() {
    let all = vec![Item::new("a", "my_file.txt"), Item::new("b", "src/mod.rs"), Item::new("c", "v2-final"), Item::new("d", "nomatch")];
    assert_eq!(ids(&filter(&all, "file")), ["a"]);
    assert_eq!(ids(&filter(&all, "mod")), ["b"]);
    assert_eq!(ids(&filter(&all, "final")), ["c"]);
    assert_eq!(ids(&filter(&all, "2")), ["c"], "inside the label, not at a word start: the last rank");
}

#[test]
fn chat_suggest_filter_no_match_is_empty_and_a_longer_query_keeps_a_subset() {
    let all = items();
    assert!(filter(&all, "zzz").is_empty());
    let wide = ids(&filter(&all, "ma"));
    let narrow = ids(&filter(&all, "mai"));
    assert!(narrow.iter().all(|id| wide.contains(id)), "{narrow:?} within {wide:?}");
}

#[test]
fn chat_suggest_item_builders_set_each_part_and_an_empty_detail_is_none() {
    let i = Item::new("id", "label").detail("muted").keys(["Ctrl", "L"]);
    assert_eq!((i.id.as_str(), i.label.as_str(), i.detail.as_deref()), ("id", "label", Some("muted")));
    assert_eq!(i.keys, ["Ctrl", "L"]);
    assert!(i.icon.is_none());
    assert_eq!(Item::new("a", "b").detail("").detail, None);
    let with_icon = Item::new("a", "b").icon(&sleipnir_ui::icons::CODE);
    assert!(with_icon.icon.is_some());
}
