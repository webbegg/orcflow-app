use super::*;

#[test]
fn chat_activity_heading_none_without_one() {
    assert_eq!(heading(""), None);
    assert_eq!(heading("just some thinking\nover two lines"), None);
    assert_eq!(heading("   \n\n"), None);
}

#[test]
fn chat_activity_heading_a_bold_only_line_is_one() {
    assert_eq!(heading("**Planning the change**\n\nI will start with the tests."), Some("Planning the change"));
    assert_eq!(heading("__Planning__"), Some("Planning"));
    assert_eq!(heading("  **Indented**  "), Some("Indented"));
}

#[test]
fn chat_activity_heading_a_bold_phrase_inside_a_line_is_not() {
    assert_eq!(heading("this is **bold** in a line"), None);
    assert_eq!(heading("**bold** then more"), None);
    assert_eq!(heading("**one** **two**"), None);
    assert_eq!(heading("****"), None);
}

#[test]
fn chat_activity_heading_an_atx_heading_is_one() {
    assert_eq!(heading("# Title\ntext"), Some("Title"));
    assert_eq!(heading("###### Deep"), Some("Deep"));
    assert_eq!(heading("## Closed ##"), Some("Closed"));
    assert_eq!(heading("   ## Indented three"), Some("Indented three"));
}

#[test]
fn chat_activity_heading_a_hash_is_a_heading_only_with_a_space_and_words_after_it() {
    assert_eq!(heading("#hashtag"), None);
    assert_eq!(heading("####### seven"), None);
    assert_eq!(heading("# "), None);
    assert_eq!(heading("#"), None);
    assert_eq!(heading("    # four spaces is code"), None);
}

#[test]
fn chat_activity_heading_the_last_one_wins() {
    assert_eq!(heading("**First**\ntext\n**Second**\nmore text"), Some("Second"));
    assert_eq!(heading("# One\n\n**Two**\n\n## Three\n\nbody"), Some("Three"));
    assert_eq!(heading("## One\n\n**Two**\n\nbody"), Some("Two"));
}

#[test]
fn chat_activity_heading_a_bold_line_still_streaming_leaves_the_last_whole_one() {
    assert_eq!(heading("**Reading the config**\n\nlooking.\n\n**Check"), Some("Reading the config"));
    assert_eq!(heading("**Check"), None);
    assert_eq!(heading("**Reading the config**\n\n**Check*"), Some("Reading the config"));
}

#[test]
fn chat_activity_heading_a_comment_inside_a_code_fence_is_not_one() {
    assert_eq!(heading("**Plan**\n```sh\n# install\n**not this**\n```\ntext"), Some("Plan"));
    assert_eq!(heading("~~~\n# inside\n~~~"), None);
    assert_eq!(heading("```\n# still open while streaming"), None);
    assert_eq!(heading("```\ncode\n```\n# After"), Some("After"));
}

#[test]
fn chat_activity_heading_reads_windows_line_ends() {
    assert_eq!(heading("**One**\r\ntext\r\n**Two**\r\n"), Some("Two"));
    assert_eq!(heading("# One\r\ntext\r\n"), Some("One"));
}

#[test]
fn chat_activity_heading_keeps_multibyte_words_whole() {
    assert_eq!(heading("**Prüfe die Datei — 日本語 🚀**\ntext"), Some("Prüfe die Datei — 日本語 🚀"));
    assert_eq!(heading("# 計画\n本文"), Some("計画"));
}
