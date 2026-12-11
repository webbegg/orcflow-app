//! Forms from the server (S8, D22), the pure side: a `form.created`'s fields become the
//! [`Question`]s of sleipnir-chat's `QuestionDock`, and what the dock holds becomes the reply's
//! `answer`, in the shapes of opencode's `packages/schema/src/form.ts` (recorded with 2.4.3: a
//! question tool's field is `string` with `options` and `custom: true`, answered `{"q0": "green"}`).
//!
//! By a field's `type`:
//!
//! - `string` with `options`: a single pick, with the typed-answer row when `custom` is true;
//!   without `options`: the typed-answer row only;
//! - `multiselect`: any number of picks, and the typed-answer row when `custom` is true;
//! - `boolean`: two options, Yes and No;
//! - `number` and `integer`: the typed-answer row, checked on submit ([`Round::reply`]) as a
//!   number, a whole one for `integer`, within `minimum` and `maximum`;
//! - `default`: an option it names shows "Recommended · " before its description; a typed field
//!   says `Suggested: <default>` in its hint. Nothing is picked or filled in (the dock's rule: a
//!   stray Enter answers nothing);
//! - `hidden`: not asked and left out of the reply, so the server uses its default;
//! - a field without `required: true` is optional (the dock can go on with no answer, and the
//!   reply leaves it out);
//! - `external`, any field with `when` conditions, and a type this does not know: the dock cannot
//!   show the form, and the session's card says so ([`Round::card`]), naming the field.
//!
//! Other constraints (`pattern`, `format`, lengths, `minItems`, `maxItems`) are the server's to
//! check: a reply it refuses comes back as a message, which [`Round::refused`] puts as the hint of
//! the question whose key it names, else the first.
//!
//! Nothing here talks to the server or draws.

use serde_json::{Map, Number, Value};
use sleipnir_chat::dock::question::{Answers, Choice, Question, keys::Action};

use crate::client::Error;
use crate::t;

/// A form as `form.created` carries it (`data.form`, and each entry of `GET …/form`).
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub id: String,
    /// The session that asked: the role session or one of its sub-sessions; the reply goes there.
    pub session: String,
    pub title: String,
    /// The fields as the server sent them.
    pub fields: Vec<Value>,
}

impl Form {
    /// The form in `form.created`'s data, if it holds one.
    pub fn from_event(data: &Value) -> Option<Form> {
        Form::from_value(data.get("form").unwrap_or(data))
    }

    /// The form in `form`: an object with an `id`, a `sessionID` and `fields`.
    pub fn from_value(form: &Value) -> Option<Form> {
        Some(Form {
            id: form["id"].as_str()?.to_owned(),
            session: form["sessionID"].as_str()?.to_owned(),
            title: form["title"].as_str().unwrap_or_default().to_owned(),
            fields: form["fields"].as_array()?.clone(),
        })
    }
}

/// How a field is answered.
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    /// A typed answer, a string.
    Text,
    /// Picks among `values` (the options' `value`s, in the order the dock shows them): one, or any
    /// number; the typed-answer row adds to them when the question has it.
    Pick { many: bool },
    /// Yes (the first option) or No: the reply is a bool.
    Bool,
    /// A typed number, within `min` and `max`; whole for an `integer`.
    Number { integer: bool, min: Option<f64>, max: Option<f64> },
}

/// A field the dock asks: its key in the reply and how its answer is read.
#[derive(Clone, Debug, PartialEq)]
struct Asked {
    key: String,
    kind: Kind,
    values: Vec<String>,
}

/// Why an answer cannot be sent: question `index` and the reason, which becomes its hint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invalid {
    pub index: usize,
    pub reason: String,
}

/// One open form on a session: its questions, what the user has answered so far, and whether the
/// reply is on its way.
#[derive(Clone, Debug)]
pub struct Round {
    pub session: String,
    pub id: String,
    /// The fields the dock asks, one per question.
    asked: Vec<Asked>,
    pub questions: Vec<Question>,
    pub answers: Answers,
    /// The reply (or the dismissal) was sent: the dock is a picture until the server answers.
    pub sent: bool,
    /// The field that keeps the dock from showing the form, if any.
    card: Option<String>,
}

/// An answered (or dismissed) round, as the timeline keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct Answered {
    /// The transcript entries there were when it was answered: the row sits before the entry of
    /// this index, after the turn that asked.
    pub after: usize,
    pub questions: Vec<Question>,
    /// Each question's answer as one line (empty: no answer).
    pub texts: Vec<String>,
    pub dismissed: bool,
    pub open: bool,
}

/// The text of `field[name]` if it is not blank.
fn text<'a>(field: &'a Value, name: &str) -> Option<&'a str> {
    field[name].as_str().map(str::trim).filter(|s| !s.is_empty())
}

/// What `default` says as words (a typed field's suggestion).
fn suggestion(default: &Value) -> Option<String> {
    match default {
        Value::String(s) => Some(s.trim().to_owned()).filter(|s| !s.is_empty()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The option values a `default` names (one, or the several of a multiselect).
fn named(default: &Value) -> Vec<String> {
    match default {
        Value::String(s) => vec![s.clone()],
        Value::Bool(b) => vec![b.to_string()],
        Value::Array(items) => items.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        _ => Vec::new(),
    }
}

/// An option's row: its label, over its description, tagged "Recommended" when `default` names it.
fn choice(label: &str, description: Option<&str>, recommended: bool) -> Choice {
    match (recommended, description) {
        (true, Some(d)) => Choice::described(label, t!("session.form.recommended", description = d)),
        (true, None) => Choice::described(label, t!("session.form.recommended.alone")),
        (false, Some(d)) => Choice::described(label, d),
        (false, None) => Choice::new(label),
    }
}

impl Round {
    /// The round for `form`.
    pub fn new(form: &Form) -> Round {
        let mut round = Round {
            session: form.session.clone(),
            id: form.id.clone(),
            asked: Vec::new(),
            questions: Vec::new(),
            answers: Answers::default(),
            sent: false,
            card: None,
        };
        // A field the dock cannot show keeps the whole form out of it.
        let cannot = form.fields.iter().find(|f| {
            let kind = f["type"].as_str().unwrap_or_default();
            f["when"].as_array().is_some_and(|w| !w.is_empty()) || !matches!(kind, "string" | "multiselect" | "boolean" | "number" | "integer")
        });
        if let Some(field) = cannot {
            round.card = Some(text(field, "title").or_else(|| text(field, "key")).unwrap_or("?").to_owned());
            return round;
        }
        for field in form.fields.iter().filter(|f| f["hidden"] != true) {
            if let Some((asked, question)) = ask(field, &form.title) {
                round.asked.push(asked);
                round.questions.push(question);
            }
        }
        round.answers = Answers::new(&round.questions);
        round
    }

    /// The field the session's card names when the dock cannot show this form.
    pub fn card(&self) -> Option<&str> {
        self.card.as_deref()
    }

    /// Nothing to ask: every field is hidden. The reply is empty, so the server uses its defaults.
    pub fn is_empty(&self) -> bool {
        self.card.is_none() && self.asked.is_empty()
    }

    /// The reply's `answer`: each answered key as a string, an array of strings, a bool or a
    /// number; a question not answered is left out. A number that fails its check is the error,
    /// with the question it belongs to and the reason.
    pub fn reply(&self) -> Result<Value, Invalid> {
        let mut out = Map::new();
        for (index, asked) in self.asked.iter().enumerate() {
            let picked: Vec<&str> = self.answers.picked(index).iter().filter_map(|&i| asked.values.get(i)).map(String::as_str).collect();
            let typed = self.answers.typed_text(&self.questions, index);
            let value = match &asked.kind {
                Kind::Text => typed.map(Value::String),
                Kind::Pick { many: false } => picked.first().map(|v| Value::String((*v).to_owned())).or_else(|| typed.map(Value::String)),
                Kind::Pick { many: true } => {
                    let all: Vec<Value> = picked.into_iter().map(str::to_owned).chain(typed).map(Value::String).collect();
                    (!all.is_empty()).then_some(Value::Array(all))
                }
                Kind::Bool => picked.first().map(|v| Value::Bool(*v == "true")),
                Kind::Number { integer, min, max } => match typed {
                    Some(text) => Some(number(&text, *integer, *min, *max).map_err(|reason| Invalid { index, reason })?),
                    None => None,
                },
            };
            if let Some(value) = value {
                out.insert(asked.key.clone(), value);
            }
        }
        Ok(Value::Object(out))
    }

    /// Opens the dock on question `index` with `message` as its hint.
    pub fn open_on(&mut self, index: usize, message: &str) {
        if let Some(question) = self.questions.get_mut(index) {
            question.hint = Some(message.to_owned());
            self.answers.apply(&self.questions, Action::Go(index));
        }
    }

    /// The server refused the reply with `message`: the dock opens on the question whose key the
    /// message names, else the first, with the message as its hint, and takes answers again.
    pub fn refused(&mut self, message: &str) {
        self.sent = false;
        let index = self.asked.iter().position(|a| names(message, &a.key)).unwrap_or(0);
        self.open_on(index, message);
    }

    /// The round as the timeline keeps it once the server took `answer` (what `form.replied`
    /// carried), with `after` transcript entries before it.
    pub fn answered(&self, answer: &Value, after: usize) -> Answered {
        let texts = self.asked.iter().zip(&self.questions).map(|(asked, question)| line(&answer[asked.key.as_str()], asked, question)).collect();
        Answered { after, questions: self.questions.clone(), texts, dismissed: false, open: false }
    }

    /// The round as the timeline keeps it once it was turned down.
    pub fn dismissed(&self, after: usize) -> Answered {
        Answered { after, questions: self.questions.clone(), texts: Vec::new(), dismissed: true, open: false }
    }
}

/// One field as a question, and how its answer is read. `None` for a field the dock has no row for.
fn ask(field: &Value, form_title: &str) -> Option<(Asked, Question)> {
    let key = field["key"].as_str()?.to_owned();
    let title = text(field, "title").or_else(|| Some(form_title.trim()).filter(|t| !t.is_empty())).unwrap_or(&key);
    let prompt = match text(field, "description") {
        Some(description) => format!("{title}\n{description}"),
        None => title.to_owned(),
    };
    let default = &field["default"];
    let options: Vec<(String, Choice)> = match field["type"].as_str()? {
        "boolean" => {
            let recommended = named(default);
            [("true", t!("session.form.yes")), ("false", t!("session.form.no"))]
                .into_iter()
                .map(|(value, label)| (value.to_owned(), choice(label, None, recommended.iter().any(|d| d == value))))
                .collect()
        }
        "string" | "multiselect" => {
            let recommended = named(default);
            field["options"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|o| {
                    let value = o["value"].as_str()?;
                    let label = text(o, "label").unwrap_or(value);
                    Some((value.to_owned(), choice(label, text(o, "description"), recommended.iter().any(|d| d == value))))
                })
                .collect()
        }
        _ => Vec::new(),
    };
    let (values, choices): (Vec<String>, Vec<Choice>) = options.into_iter().unzip();
    let kind = match field["type"].as_str()? {
        "boolean" => Kind::Bool,
        "multiselect" => Kind::Pick { many: true },
        "string" if !values.is_empty() => Kind::Pick { many: false },
        "string" => Kind::Text,
        integer @ ("number" | "integer") => {
            Kind::Number { integer: integer == "integer", min: field["minimum"].as_f64(), max: field["maximum"].as_f64() }
        }
        _ => return None,
    };
    let mut question = Question::new(prompt, choices);
    if matches!(kind, Kind::Pick { many: true }) {
        question = question.many();
    }
    if field["custom"] == true && matches!(kind, Kind::Pick { .. }) {
        question = question.custom();
    }
    if field["required"] != true {
        question = question.optional();
    }
    // A default no option names (a typed field's, or a value the typed row would take) is a
    // suggestion; the options it names are tagged instead.
    let listed = named(default).iter().any(|d| values.contains(d));
    if !listed && let Some(suggested) = suggestion(default) {
        question = question.hint(t!("session.form.suggested", default = suggested));
    }
    Some((Asked { key, kind, values }, question))
}

/// `text` as the number a field asks for, or why it is not one.
fn number(text: &str, integer: bool, min: Option<f64>, max: Option<f64>) -> Result<Value, String> {
    let n: f64 = text.trim().parse().ok().filter(|n: &f64| n.is_finite()).ok_or_else(|| t!("session.form.nan").to_owned())?;
    let whole = n.fract() == 0.0;
    if integer && !whole {
        return Err(t!("session.form.not_whole").to_owned());
    }
    match (min, max) {
        (Some(lo), Some(hi)) if n < lo || n > hi => return Err(t!("session.form.range", min = lo, max = hi)),
        (Some(lo), _) if n < lo => return Err(t!("session.form.at_least", min = lo)),
        (_, Some(hi)) if n > hi => return Err(t!("session.form.at_most", max = hi)),
        _ => {}
    }
    // Whole numbers go as integers (`3`, not `3.0`).
    if whole && n.abs() < 9.0e15 {
        return Ok(Value::Number(Number::from(n as i64)));
    }
    Number::from_f64(n).map(Value::Number).ok_or_else(|| t!("session.form.nan").to_owned())
}

/// Whether `message` names `key`: as a whole word, so `q1` is not in a message about `q10`.
fn names(message: &str, key: &str) -> bool {
    if key.is_empty() {
        return false;
    }
    let word = |c: char| c.is_alphanumeric() || c == '_';
    message.match_indices(key).any(|(at, found)| {
        let before = message[..at].chars().next_back();
        let after = message[at + found.len()..].chars().next();
        !before.is_some_and(word) && !after.is_some_and(word)
    })
}

/// An answer as the one line the timeline shows: the options by their labels, a typed answer as
/// it is. Empty when the field was not answered.
fn line(value: &Value, asked: &Asked, question: &Question) -> String {
    let label = |v: &str| match asked.values.iter().position(|x| x == v).and_then(|i| question.options.get(i)) {
        Some(choice) => choice.label.clone(),
        None => v.to_owned(),
    };
    match value {
        Value::String(s) => label(s),
        Value::Array(items) => items.iter().filter_map(Value::as_str).map(label).collect::<Vec<_>>().join(", "),
        Value::Bool(b) => label(&b.to_string()),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// What a refused reply says: the `message` in the server's body, else the body, else the error.
pub fn refusal(error: &Error) -> String {
    let Error::Status { body, .. } = error else { return error.to_string() };
    let json: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let message = [&json["message"], &json["error"]["message"], &json["data"]["message"], &json["error"], &json]
        .into_iter()
        .find_map(|v| v.as_str().map(str::trim).filter(|s| !s.is_empty()));
    match message {
        Some(m) => m.to_owned(),
        None if body.trim().is_empty() || json != Value::Null => error.to_string(),
        None => body.trim().to_owned(),
    }
}
