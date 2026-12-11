//! A role session's transcript (S5) from the server's messages (`GET /api/session/{s}/message`),
//! in the shapes recorded with opencode 2.4.3 (`packages/schema/src/session-message.ts`):
//!
//! - `user`: the prompt's `text`;
//! - `assistant`: `content` parts, `text`, `reasoning` or `tool` (`name`, `state.status`
//!   `streaming | running | completed | error`, `state.input`, `state.content`, `state.error`);
//! - `idle`: a run's end, `outcome` `succeeded | failed | interrupted`, with `error` on a failure;
//! - anything else (`model-switched`, `agent-selected`, …) is not shown.
//!
//! Messages come in either order: they are sorted by `time.created`. The assistant messages after
//! a prompt make one [`Turn`], which its `idle` message closes.

use serde_json::Value;

use super::control::run_end;
use super::run_state::Ended;

/// One entry of the transcript.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// The user's (or devflow's) prompt.
    User(String),
    Turn(Turn),
}

/// What the assistant did for one prompt.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Turn {
    /// Its parts in order: reasoning, tool calls and text.
    pub parts: Vec<Part>,
    /// How its run ended; `None` while it runs.
    pub end: Option<Ended>,
    /// The model that answered, `provider/model`.
    pub model: Option<String>,
}

impl Turn {
    /// The turn's text parts joined: its reply.
    pub fn reply(&self) -> String {
        let texts: Vec<&str> = self.parts.iter().filter_map(|p| if let Part::Text(t) = p { Some(t.trim()) } else { None }).collect();
        texts.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n")
    }

    /// The turn's tool calls.
    pub fn tools(&self) -> impl Iterator<Item = &Tool> {
        self.parts.iter().filter_map(|p| if let Part::Tool(t) = p { Some(t) } else { None })
    }

    /// The turn's reasoning, joined.
    pub fn thoughts(&self) -> String {
        let texts: Vec<&str> = self.parts.iter().filter_map(|p| if let Part::Reasoning(t) = p { Some(t.trim()) } else { None }).collect();
        texts.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n")
    }

    /// Whether [`reply`](Self::reply) has a word, without joining it.
    pub fn has_reply(&self) -> bool {
        self.parts.iter().any(|p| matches!(p, Part::Text(t) if !t.trim().is_empty()))
    }

    /// Whether [`thoughts`](Self::thoughts) has a word, without joining them.
    pub fn has_thoughts(&self) -> bool {
        self.parts.iter().any(|p| matches!(p, Part::Reasoning(t) if !t.trim().is_empty()))
    }
}

/// One part of a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Text(String),
    Reasoning(String),
    Tool(Tool),
}

/// A tool call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    pub id: String,
    /// The tool's name: `read`, `shell`, `question`, `task`, …
    pub name: String,
    /// What it acts on, from its input: a path, a command, a pattern, a description.
    pub subject: String,
    pub status: ToolStatus,
    /// What it returned (or its error's message).
    pub output: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolStatus {
    Running,
    Completed,
    Error,
}

/// The input fields that name what a tool acts on, in order of preference.
const SUBJECT_KEYS: [&str; 7] = ["path", "filePath", "command", "pattern", "url", "description", "query"];

/// The transcript of `messages`.
pub fn build(messages: &[Value]) -> Vec<Entry> {
    // Oldest first; ties keep the order they were written in (reversed for a newest-first list).
    let desc = newest_first(messages);
    let mut sorted: Vec<(usize, &Value)> = messages.iter().enumerate().collect();
    sorted.sort_by_key(|(i, m)| (m["time"]["created"].as_u64().unwrap_or(0), if desc { usize::MAX - i } else { *i }));
    let mut out: Vec<Entry> = Vec::new();
    for (_, message) in sorted {
        match message["type"].as_str() {
            Some("user") => out.push(Entry::User(message["text"].as_str().unwrap_or_default().to_owned())),
            Some("assistant") => with_turn(&mut out, |turn| {
                if let (Some(provider), Some(id)) = (message["model"]["providerID"].as_str(), message["model"]["id"].as_str()) {
                    turn.model = Some(format!("{provider}/{id}"));
                }
                turn.parts.extend(message["content"].as_array().into_iter().flatten().filter_map(part_of));
            }),
            Some("idle") => with_turn(&mut out, |turn| turn.end = run_end(message)),
            _ => {}
        }
    }
    out
}

/// Whether `messages` are newest first (as `order=desc` gives them).
fn newest_first(messages: &[Value]) -> bool {
    let created: Vec<u64> = messages.iter().filter_map(|m| m["time"]["created"].as_u64()).collect();
    created.first().zip(created.last()).is_some_and(|(first, last)| first > last)
}

/// Runs `f` on the turn being written: the last entry if it is a turn that has not ended, else
/// a new one put at the end.
fn with_turn(out: &mut Vec<Entry>, f: impl FnOnce(&mut Turn)) {
    let mut turn = match out.pop() {
        Some(Entry::Turn(turn)) if turn.end.is_none() => turn,
        Some(other) => {
            out.push(other);
            Turn::default()
        }
        None => Turn::default(),
    };
    f(&mut turn);
    out.push(Entry::Turn(turn));
}

fn part_of(part: &Value) -> Option<Part> {
    let text = || part["text"].as_str().unwrap_or_default().to_owned();
    match part["type"].as_str()? {
        "text" => Some(Part::Text(text())),
        "reasoning" => Some(Part::Reasoning(text())),
        "tool" => Some(Part::Tool(tool_of(part))),
        _ => None,
    }
}

fn tool_of(part: &Value) -> Tool {
    let state = &part["state"];
    let status = match state["status"].as_str() {
        Some("completed") => ToolStatus::Completed,
        Some("error") => ToolStatus::Error,
        _ => ToolStatus::Running,
    };
    let input = &state["input"];
    let subject = SUBJECT_KEYS.iter().find_map(|k| input[*k].as_str()).unwrap_or_default().to_owned();
    let output = match status {
        ToolStatus::Error => state["error"]["message"].as_str().unwrap_or("failed").to_owned(),
        _ => state["content"].as_array().into_iter().flatten().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join("\n"),
    };
    Tool { id: part["id"].as_str().unwrap_or_default().to_owned(), name: part["name"].as_str().unwrap_or("tool").to_owned(), subject, status, output }
}
