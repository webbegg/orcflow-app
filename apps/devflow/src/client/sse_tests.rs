use super::sse::{MAX_EVENT, Message, Parser, TooLarge};

fn parse_all(chunks: &[&[u8]]) -> Vec<Message> {
    let mut parser = Parser::new(MAX_EVENT);
    let mut out = Vec::new();
    for chunk in chunks {
        parser.feed(chunk, &mut out).unwrap();
    }
    out
}

fn data(text: &str) -> Message {
    Message { data: text.to_owned(), ..Message::default() }
}

#[test]
fn devflow_opencode_client_sse_dispatches_on_a_blank_line() {
    assert_eq!(parse_all(&[b"data: one\n\ndata: two\n\n"]), vec![data("one"), data("two")]);
    // No blank line yet: nothing is dispatched.
    assert_eq!(parse_all(&[b"data: one\n"]), vec![]);
}

#[test]
fn devflow_opencode_client_sse_joins_data_lines_with_a_newline() {
    assert_eq!(parse_all(&[b"data: a\ndata: b\ndata:\ndata: c\n\n"]), vec![data("a\nb\n\nc")]);
}

#[test]
fn devflow_opencode_client_sse_strips_only_one_space_after_the_colon() {
    assert_eq!(parse_all(&[b"data:  two\n\ndata:none\n\n"]), vec![data(" two"), data("none")]);
}

#[test]
fn devflow_opencode_client_sse_reads_event_and_id_fields() {
    let got = parse_all(&[b"event: tick\nid: 7\ndata: x\n\ndata: y\n\n"]);
    assert_eq!(got, vec![Message { event: Some("tick".into()), id: Some("7".into()), data: "x".into() }, data("y")]);
}

#[test]
fn devflow_opencode_client_sse_accepts_crlf_and_lone_cr() {
    assert_eq!(parse_all(&[b"data: a\r\ndata: b\r\n\r\ndata: c\r\rdata: d\n\n"]), vec![data("a\nb"), data("c"), data("d")]);
}

#[test]
fn devflow_opencode_client_sse_reads_a_crlf_split_between_chunks() {
    // The `\r` ends the chunk and the `\n` starts the next: still one line end, not two.
    assert_eq!(parse_all(&[b"data: a\r", b"\n\r", b"\n"]), vec![data("a")]);
}

#[test]
fn devflow_opencode_client_sse_ignores_comments_and_unknown_fields() {
    let got = parse_all(&[b": keep-alive\n\n: note\ndata: a\nretry: 100\nother: x\n\n"]);
    assert_eq!(got, vec![data("a")]);
}

#[test]
fn devflow_opencode_client_sse_drops_a_block_with_no_data() {
    assert_eq!(parse_all(&[b"event: only\n\n\n\ndata: a\n\n"]), vec![data("a")]);
    // And its event name does not leak into the next block.
    assert_eq!(parse_all(&[b"event: only\n\ndata: a\n\n"]), vec![data("a")]);
}

#[test]
fn devflow_opencode_client_sse_reads_an_event_split_across_reads() {
    let whole = b"event: e\ndata: {\"type\":\"x\"}\ndata: tail\n\n";
    for at in 1..whole.len() {
        let (a, b) = whole.split_at(at);
        let got = parse_all(&[a, b]);
        assert_eq!(got, vec![Message { event: Some("e".into()), id: None, data: "{\"type\":\"x\"}\ntail".into() }], "split at {at}");
    }
    // One byte at a time.
    let bytes: Vec<&[u8]> = whole.chunks(1).collect();
    assert_eq!(parse_all(&bytes).len(), 1);
}

#[test]
fn devflow_opencode_client_sse_keeps_a_multibyte_character_split_across_reads() {
    let text = "data: héllo\n\n".as_bytes();
    let at = text.iter().position(|&b| b == 0xc3).unwrap() + 1;
    let (a, b) = text.split_at(at);
    assert_eq!(parse_all(&[a, b]), vec![data("héllo")]);
}

#[test]
fn devflow_opencode_client_sse_refuses_an_event_over_the_cap() {
    let mut parser = Parser::new(16);
    let mut out = Vec::new();
    // Many short lines add up.
    assert_eq!(parser.feed(b"data: 0123456\ndata: 0123456\ndata: 0123456\n\n", &mut out), Err(TooLarge));
    assert!(out.is_empty());
    // So does one long line, however it is split.
    let mut parser = Parser::new(16);
    assert_eq!(parser.feed(b"data: 01234567", &mut out), Ok(()));
    assert_eq!(parser.feed(b"89abcdef", &mut out), Err(TooLarge));
}

#[test]
fn devflow_opencode_client_sse_takes_an_event_right_at_the_cap() {
    let mut parser = Parser::new(10);
    let mut out = Vec::new();
    // The line is 9 bytes: the cap counts the line being read plus the data held so far.
    parser.feed(b"data: 123\n\n", &mut out).unwrap();
    assert_eq!(out, vec![data("123")]);
}
