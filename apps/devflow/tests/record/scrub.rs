//! Scrubbing a recorded event before it is committed: paths, ids and timestamps become stable
//! placeholders, so a fixture names nothing of the machine it was recorded on.

use std::collections::HashMap;

use serde_json::Value;

/// What one recording replaces, and the placeholders it has handed out so far (shared by every
/// scenario of a run, so an id means the same thing in all of them).
pub struct Scrubber {
    /// `(text, placeholder)`, longest text first, so a folder inside another is replaced first.
    paths: Vec<(String, String)>,
    /// Ids seen, by their text: `ses_…` → `<session-1>`.
    ids: HashMap<String, String>,
    /// How many ids of each kind have been named.
    counts: HashMap<String, usize>,
    /// Timestamps seen, by value, and the next number in the sequence.
    times: HashMap<u64, u64>,
}

impl Scrubber {
    /// `paths` are `(text, placeholder)` pairs, e.g. the temp repo → `<repo>`; a pair whose text
    /// is empty is ignored.
    pub fn new(paths: &[(String, &str)]) -> Self {
        let mut paths: Vec<(String, String)> =
            paths.iter().filter(|(text, _)| !text.is_empty()).map(|(text, name)| (text.clone(), (*name).to_owned())).collect();
        paths.sort_by_key(|(text, _)| std::cmp::Reverse(text.len()));
        Self { paths, ids: HashMap::new(), counts: HashMap::new(), times: HashMap::new() }
    }

    /// `value` with every string's paths and ids, and every timestamp, replaced.
    pub fn value(&mut self, value: &Value) -> Value {
        match value {
            Value::String(s) => Value::String(self.text(s)),
            Value::Number(n) => match n.as_u64() {
                Some(t) if is_timestamp(t) => Value::from(self.time(t)),
                _ => value.clone(),
            },
            Value::Array(items) => Value::Array(items.iter().map(|v| self.value(v)).collect()),
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(k, v)| {
                        // The account's usage and credit state, which the provider passes along.
                        let v = if k == "rateLimit" { Value::String("<rate-limit>".into()) } else { self.value(v) };
                        (self.text(k), v)
                    })
                    .collect(),
            ),
            Value::Bool(_) | Value::Null => value.clone(),
        }
    }

    /// `s` with its paths and ids replaced.
    pub fn text(&mut self, s: &str) -> String {
        let mut out = s.to_owned();
        for (text, name) in &self.paths {
            if out.contains(text.as_str()) {
                out = out.replace(text.as_str(), name);
            }
        }
        self.ids_in(&out)
    }

    fn ids_in(&mut self, s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let mut rest = s;
        while let Some((start, len)) = find_id(rest) {
            out.push_str(&rest[..start]);
            out.push_str(&self.id(&rest[start..start + len]));
            rest = &rest[start + len..];
        }
        out.push_str(rest);
        out
    }

    fn id(&mut self, id: &str) -> String {
        if let Some(name) = self.ids.get(id) {
            return name.clone();
        }
        let kind = id_kind(id);
        let n = self.counts.entry(kind.clone()).or_insert(0);
        *n += 1;
        let name = format!("<{kind}-{n}>");
        self.ids.insert(id.to_owned(), name.clone());
        name
    }

    fn time(&mut self, t: u64) -> u64 {
        let next = self.times.len() as u64 + 1;
        *self.times.entry(t).or_insert(next)
    }
}

/// An epoch time in seconds or milliseconds, between 2017 and 2049: token counts and sizes are
/// far below, and nothing else the server sends is that large.
fn is_timestamp(n: u64) -> bool {
    (1_500_000_000..2_500_000_000).contains(&n) || (1_500_000_000_000..2_500_000_000_000).contains(&n)
}

/// The lengths of an id's random part: opencode's `ses_` and the like have 26 letters and
/// digits, the provider's `toolu_` ids 24.
const ID_BODY: std::ops::RangeInclusive<usize> = 20..=32;

/// The first id in `s` as `(start, len)`: 2 to 5 lowercase letters, `_`, then [`ID_BODY`]
/// letters and digits with a digit among them, not inside a longer word. A project's 40-hex id
/// is one too.
fn find_id(s: &str) -> Option<(usize, usize)> {
    let b = s.as_bytes();
    let word = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
    for (i, &c) in b.iter().enumerate() {
        if c != b'_' {
            continue;
        }
        let prefix = b[..i].iter().rev().take_while(|c| c.is_ascii_lowercase()).count();
        let body = b[i + 1..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
        let start = i - prefix;
        let digit = b[i + 1..i + 1 + body].iter().any(u8::is_ascii_digit);
        if (2..=5).contains(&prefix) && ID_BODY.contains(&body) && digit && (start == 0 || !word(start - 1)) {
            return Some((start, prefix + 1 + body));
        }
    }
    // A project id: 40 hex digits on their own.
    let mut i = 0;
    while i < b.len() {
        let run = b[i..].iter().take_while(|&&c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()).count();
        if run == 40 && (i == 0 || !word(i - 1)) && !word(i + run) {
            return Some((i, run));
        }
        i += run.max(1);
    }
    None
}

/// The placeholder name for an id: its kind spelled out where known.
fn id_kind(id: &str) -> String {
    let Some((prefix, _)) = id.split_once('_') else { return "project".to_owned() };
    match prefix {
        "ses" => "session",
        "msg" => "message",
        "evt" => "event",
        "prt" => "part",
        "per" => "permission",
        "frm" | "form" => "form",
        "call" | "tool" | "toolu" => "tool-call",
        other => other,
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn devflow_fixtures_scrub_replaces_paths_ids_and_times() {
        let mut s = Scrubber::new(&[("/tmp/rec/repo".into(), "<repo>"), ("/tmp/rec".into(), "<tmp>"), ("/Users/me".into(), "<home>")]);
        let event = json!({
            "type": "session.created",
            "data": {
                "sessionID": "ses_da6779565ffeKM08W4J0Wus2cc",
                "projectID": "ffcd23b80833aa577d889838385c70a4652667c3",
                "dir": "/tmp/rec/repo/src",
                "other": "/tmp/rec/other/.scratch",
                "home": "/Users/me/.config",
                "text": "see ses_da6779565ffeKM08W4J0Wus2cc and msg_259886f1c001w6bVG0KaQkcUqi",
                "callID": "toolu_012xkHhXnDuRRM7vMJMbLYyH",
                "native": { "rateLimit": { "utilization": 0.39, "overageStatus": "rejected" } },
                "created": 1_796_798_442_480_u64,
                "resetsAt": 1_797_084_000_u64,
                "tokens": 40357,
            }
        });
        let out = s.value(&event);
        assert_eq!(out["data"]["sessionID"], "<session-1>");
        assert_eq!(out["data"]["projectID"], "<project-1>");
        assert_eq!(out["data"]["dir"], "<repo>/src");
        assert_eq!(out["data"]["other"], "<tmp>/other/.scratch");
        assert_eq!(out["data"]["home"], "<home>/.config");
        assert_eq!(out["data"]["text"], "see <session-1> and <message-1>");
        assert_eq!(out["data"]["callID"], "<tool-call-1>");
        assert_eq!(out["data"]["native"], json!({ "rateLimit": "<rate-limit>" }));
        assert_eq!(out["data"]["created"], 1);
        assert_eq!(out["data"]["resetsAt"], 2);
        assert_eq!(out["data"]["tokens"], 40357);
        // The same id and time keep their placeholder in a later event.
        let again = s.value(&json!({"id": "ses_da6779565ffeKM08W4J0Wus2cc", "at": 1_796_798_442_480_u64}));
        assert_eq!(again, json!({"id": "<session-1>", "at": 1}));
    }

    #[test]
    fn devflow_fixtures_scrub_leaves_words_that_are_not_ids() {
        let mut s = Scrubber::new(&[]);
        let words = [
            "snake_case_name",
            "my_function",
            "x_da6779565ffeKM08W4J0Wus2cc",
            "ses_short",
            "abc_da6779565ffeKM08W4J0Wus2ccXXXXXXX",
            "get_someVeryLongIdentifierName",
        ];
        for text in words {
            assert_eq!(s.text(text), text);
        }
    }
}
