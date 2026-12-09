//! Scrubbing a recorded event before it is committed: paths, ids and timestamps become stable
//! placeholders, so a fixture names nothing of the machine it was recorded on.

use std::collections::{BTreeMap, HashMap};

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
    /// Timestamps, by value, and their rank among all of them: [`Scrubber::learn`] ranks them
    /// in time order, so a later time keeps a larger number.
    times: BTreeMap<u64, u64>,
}

impl Scrubber {
    /// `paths` are `(text, placeholder)` pairs, e.g. the temp repo → `<repo>`; a pair whose text
    /// is empty is ignored.
    pub fn new(paths: &[(String, &str)]) -> Self {
        let mut paths: Vec<(String, String)> =
            paths.iter().filter(|(text, _)| !text.is_empty()).map(|(text, name)| (text.clone(), (*name).to_owned())).collect();
        paths.sort_by_key(|(text, _)| std::cmp::Reverse(text.len()));
        Self { paths, ids: HashMap::new(), counts: HashMap::new(), times: BTreeMap::new() }
    }

    /// Notes every timestamp in `value` and ranks all the ones noted so far in time order. Call
    /// it on everything before scrubbing, so the sequence keeps the times' order across a whole
    /// recording.
    pub fn learn(&mut self, value: &Value) {
        fn walk(v: &Value, out: &mut BTreeMap<u64, u64>) {
            match v {
                Value::Number(n) => {
                    if let Some(t) = n.as_u64().filter(|t| is_timestamp(*t)) {
                        out.insert(t, 0);
                    }
                }
                Value::Array(items) => items.iter().for_each(|i| walk(i, out)),
                Value::Object(map) => map.values().for_each(|i| walk(i, out)),
                _ => {}
            }
        }
        walk(value, &mut self.times);
        for (rank, t) in self.times.values_mut().enumerate() {
            *t = rank as u64 + 1;
        }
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

    /// A learned time's rank; one not learned comes after all of them.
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

/// The first id in `s` as `(start, len)`, not inside a longer word: 2 to 5 lowercase letters,
/// `_`, then [`ID_BODY`] letters and digits with a digit among them (`ses_…`, `toolu_…`); a
/// UUID (the provider's own session and message ids); or 40 lowercase hex digits (a project id
/// or a git hash).
fn find_id(s: &str) -> Option<(usize, usize)> {
    let b = s.as_bytes();
    let word = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-');
    (0..b.len()).filter(|&i| i == 0 || !word(i - 1)).find_map(|i| {
        let len = prefixed_at(&b[i..]).or_else(|| uuid_at(&b[i..])).or_else(|| hex_at(&b[i..], 40))?;
        (!word(i + len)).then_some((i, len))
    })
}

fn prefixed_at(b: &[u8]) -> Option<usize> {
    let prefix = b.iter().take_while(|c| c.is_ascii_lowercase()).count();
    if !(2..=5).contains(&prefix) || b.get(prefix) != Some(&b'_') {
        return None;
    }
    let body = &b[prefix + 1..];
    let len = body.iter().take_while(|c| c.is_ascii_alphanumeric()).count();
    (ID_BODY.contains(&len) && body[..len].iter().any(u8::is_ascii_digit)).then_some(prefix + 1 + len)
}

/// `8-4-4-4-12` lowercase hex digits.
fn uuid_at(b: &[u8]) -> Option<usize> {
    let mut at = 0;
    for (n, group) in [8, 4, 4, 4, 12].into_iter().enumerate() {
        if n > 0 {
            (b.get(at) == Some(&b'-')).then_some(())?;
            at += 1;
        }
        at += hex_at(&b[at.min(b.len())..], group)?;
    }
    Some(at)
}

/// Exactly `len` lowercase hex digits at the start of `b` (more is no match).
fn hex_at(b: &[u8], len: usize) -> Option<usize> {
    let run = b.iter().take_while(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c)).count();
    (run == len).then_some(len)
}

/// The placeholder name for an id: its kind spelled out where known.
fn id_kind(id: &str) -> String {
    if id.len() == 36 && id.contains('-') {
        return "uuid".to_owned();
    }
    let Some((prefix, _)) = id.split_once('_') else { return "sha".to_owned() };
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
        assert_eq!(out["data"]["projectID"], "<sha-1>");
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
    fn devflow_fixtures_scrub_replaces_uuids_and_every_id_in_a_string() {
        let mut s = Scrubber::new(&[]);
        let native = json!({ "sessionID": "bcb935a0-1691-412e-9d2b-175078cb08c7", "messageID": "fd14ed67-ffb5-4518-87a8-712bb5c48bc0" });
        assert_eq!(s.value(&native), json!({ "sessionID": "<uuid-1>", "messageID": "<uuid-2>" }));
        // A hash before an id, and a UUID after it, in one string.
        let mixed = "ffcd23b80833aa577d889838385c70a4652667c3 then ses_da6779565ffeKM08W4J0Wus2cc then bcb935a0-1691-412e-9d2b-175078cb08c7";
        assert_eq!(s.text(mixed), "<sha-1> then <session-1> then <uuid-1>");
    }

    #[test]
    fn devflow_fixtures_scrub_keeps_the_order_of_times() {
        let mut s = Scrubber::new(&[]);
        let (late, early) = (json!({ "completed": 1_796_798_449_686_u64 }), json!({ "started": 1_796_798_442_480_u64 }));
        s.learn(&late);
        s.learn(&early);
        // Met late first, it still gets the larger number.
        assert_eq!(s.value(&late), json!({ "completed": 2 }));
        assert_eq!(s.value(&early), json!({ "started": 1 }));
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
            "bcb935a0-1691-412e-9d2b-175078cb08c7-extra",
            "a 1234567890 b",
        ];
        for text in words {
            assert_eq!(s.text(text), text);
        }
    }
}
