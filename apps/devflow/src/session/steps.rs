//! A session's last steps (S5): its newest tool calls, from the `session.tool.*` events, for a
//! card or a capsule to show what an agent is doing without opening its session.

use std::collections::VecDeque;

use serde_json::Value;

use crate::client::Event;

/// How many steps are kept.
pub const KEPT: usize = 3;

/// Where a tool call stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepStatus {
    Running,
    Done,
    Failed,
}

/// One tool call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// The tool call's id.
    pub id: String,
    /// The tool's name (`read`, `shell`, …).
    pub tool: String,
    /// What it works on, from its input: a path, a command, a pattern; empty until the call's
    /// input is known.
    pub title: String,
    pub status: StepStatus,
}

/// The newest [`KEPT`] tool calls of one session, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Steps {
    steps: VecDeque<Step>,
}

impl Steps {
    pub fn new() -> Steps {
        Steps::default()
    }

    /// The steps, oldest first.
    pub fn list(&self) -> impl Iterator<Item = &Step> {
        self.steps.iter()
    }

    /// Takes one event of the session (the caller filters by session).
    pub fn apply(&mut self, event: &Event) {
        let data = &event.data;
        let Some(id) = data["id"].as_str() else { return };
        match event.kind.as_str() {
            "session.tool.input.started" => {
                if self.find(id).is_none() {
                    let tool = data["name"].as_str().unwrap_or("tool").to_owned();
                    self.steps.push_back(Step { id: id.to_owned(), tool, title: String::new(), status: StepStatus::Running });
                    while self.steps.len() > KEPT {
                        self.steps.pop_front();
                    }
                }
            }
            "session.tool.called" => {
                if let Some(step) = self.find(id) {
                    step.title = title(&data["input"]);
                }
            }
            "session.tool.success" => {
                if let Some(step) = self.find(id) {
                    step.status = StepStatus::Done;
                }
            }
            "session.tool.failed" => {
                if let Some(step) = self.find(id) {
                    step.status = StepStatus::Failed;
                }
            }
            _ => {}
        }
    }

    fn find(&mut self, id: &str) -> Option<&mut Step> {
        self.steps.iter_mut().find(|s| s.id == id)
    }
}

/// What a call works on: the first of its input's `path`, `filePath`, `command`, `pattern`,
/// `url`, `description` that is text, on one line.
fn title(input: &Value) -> String {
    let text = ["path", "filePath", "command", "pattern", "url", "description"].iter().find_map(|k| input[*k].as_str()).unwrap_or_default();
    text.lines().next().unwrap_or_default().to_owned()
}
