//! `FLOW.md`, as marcsh-matt's `feature-flow` template writes it:
//!
//! ```markdown
//! # Flow: <slug>
//!
//! Status: routing | approved | in progress | done
//! Request: "<the user's words, verbatim>"
//!
//! ## Route
//!
//! | # | Phase | Decision | Reason | State | Pointer |
//! | --- | --- | --- | --- | --- | --- |
//! | 7 | Spec | run | always | pending | |
//!
//! ## Log
//!
//! - L1 (request): "<verbatim>"
//! ```
//!
//! A [`FlowDoc`] keeps every line as it was, with its own line ending, so the text it gives back
//! is the text it read. An edit rewrites only the lines it is about; unknown sections and lines
//! are never touched.

use std::fmt;

/// The flow's `Status:` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The route is proposed, not approved yet.
    Routing,
    /// The user approved the route.
    Approved,
    /// The phases are running.
    InProgress,
    /// The flow is closed.
    Done,
}

impl Status {
    /// The words `FLOW.md` uses.
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Routing => "routing",
            Status::Approved => "approved",
            Status::InProgress => "in progress",
            Status::Done => "done",
        }
    }

    /// The status the words name, in any case; `None` for anything else (the template's own
    /// `routing | approved | …` line, say).
    pub fn parse(text: &str) -> Option<Status> {
        let text = text.trim().to_ascii_lowercase();
        [Status::Routing, Status::Approved, Status::InProgress, Status::Done].into_iter().find(|s| s.as_str() == text)
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One row of the `## Route` table. Cells are as written (a `\|` stays escaped).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteRow {
    /// The phase's number, 0–11.
    pub number: u32,
    pub phase: String,
    /// `run` or `skip`.
    pub decision: String,
    pub reason: String,
    /// `pending`, `done`, `skipped`, or what the session wrote.
    pub state: String,
    pub pointer: String,
}

/// One `- L<n> (<label>): <text>` bullet of the `## Log`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub number: u32,
    /// Empty for `- L<n>: <text>`.
    pub label: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    text: String,
    /// `"\n"`, `"\r\n"`, or `""` for a last line without one.
    end: &'static str,
}

/// `FLOW.md`, line by line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowDoc {
    lines: Vec<Line>,
    /// The line ending new lines get: the file's first one, else `"\n"`.
    newline: &'static str,
}

const ROUTE: &str = "## Route";
const LOG: &str = "## Log";

impl FlowDoc {
    /// Reads `text`. Never fails: what it does not know it keeps.
    pub fn parse(text: &str) -> FlowDoc {
        let lines: Vec<Line> = text
            .split_inclusive('\n')
            .map(|raw| match raw.strip_suffix("\r\n") {
                Some(text) => Line { text: text.to_owned(), end: "\r\n" },
                None => match raw.strip_suffix('\n') {
                    Some(text) => Line { text: text.to_owned(), end: "\n" },
                    None => Line { text: raw.to_owned(), end: "" },
                },
            })
            .collect();
        let newline = lines.iter().map(|l| l.end).find(|e| !e.is_empty()).unwrap_or("\n");
        FlowDoc { lines, newline }
    }

    /// A new flow's `FLOW.md` from the template: `Status: routing`, the request quoted (a `"`,
    /// `\`, line feed or carriage return in it escaped, so it stays on its one line), an empty
    /// route, and the request as `L1`.
    pub fn new(slug: &str, request: &str) -> FlowDoc {
        let quoted = format!("\"{}\"", request.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r"));
        FlowDoc::parse(&format!(
            "# Flow: {slug}\n\nStatus: routing\nRequest: {quoted}\n\n{ROUTE}\n\n| # | Phase | Decision | Reason | State | Pointer |\n| --- | --- | --- | --- | --- | --- |\n\n{LOG}\n\n- L1 (request): {quoted}\n"
        ))
    }

    /// The text, byte for byte what was read plus the edits.
    pub fn to_text(&self) -> String {
        self.lines.iter().flat_map(|l| [l.text.as_str(), l.end]).collect()
    }

    /// The slug from `# Flow: <slug>`.
    pub fn slug(&self) -> Option<&str> {
        self.lines.iter().find_map(|l| l.text.strip_prefix("# Flow:")).map(str::trim)
    }

    /// The `Status:` line's status.
    pub fn status(&self) -> Option<Status> {
        self.header("Status:").and_then(|i| Status::parse(&self.lines[i].text["Status:".len()..]))
    }

    /// The request from `Request: "<verbatim>"`, unquoted.
    pub fn request(&self) -> Option<String> {
        let text = self.lines[self.header("Request:")?].text["Request:".len()..].trim();
        let quoted = text.strip_prefix('"').and_then(|t| t.strip_suffix('"'));
        Some(quoted.map_or_else(|| text.to_owned(), unescape))
    }

    /// The `## Route` table's rows, in order.
    pub fn route(&self) -> Vec<RouteRow> {
        self.route_lines().into_iter().filter_map(|i| row(&self.lines[i].text)).collect()
    }

    /// The route row of phase `number`.
    pub fn row(&self, number: u32) -> Option<RouteRow> {
        self.route().into_iter().find(|r| r.number == number)
    }

    /// The `## Log` bullets, in order.
    pub fn log(&self) -> Vec<LogEntry> {
        self.section(LOG).map(|(from, to)| self.lines[from..to].iter().filter_map(|l| entry(&l.text)).collect()).unwrap_or_default()
    }

    /// Sets the `Status:` line; adds one under the title when there is none.
    pub fn set_status(&mut self, status: Status) {
        let text = format!("Status: {status}");
        match self.header("Status:") {
            Some(i) => self.lines[i].text = text,
            None => {
                let at = self.lines.iter().position(|l| l.text.starts_with("# ")).map_or(0, |i| i + 1);
                self.insert(at, text);
            }
        }
    }

    /// Sets phase `number`'s State cell, and its Pointer cell when given. False when the route
    /// has no such row; nothing changes then.
    pub fn set_state(&mut self, number: u32, state: &str, pointer: Option<&str>) -> bool {
        let Some(i) = self.route_lines().into_iter().find(|i| row(&self.lines[*i].text).is_some_and(|r| r.number == number)) else {
            return false;
        };
        let mut cells = cells(&self.lines[i].text);
        if cells.len() < 6 {
            cells.resize(6, String::new());
        }
        cells[4] = state.to_owned();
        if let Some(pointer) = pointer {
            cells[5] = pointer.to_owned();
        }
        let mut text = String::from("|");
        for cell in &cells {
            if !cell.is_empty() {
                text.push(' ');
                text.push_str(cell);
            }
            text.push_str(" |");
        }
        self.lines[i].text = text;
        true
    }

    /// Appends `- L<n> (<label>): <text>` after the last log entry (and its indented lines), `n`
    /// one past the highest so far, and returns `n`. Adds a `## Log` section at the end if there
    /// is none.
    pub fn append_log(&mut self, label: &str, text: &str) -> u32 {
        let n = self.log().iter().map(|e| e.number).max().unwrap_or(0) + 1;
        let line = format!("- L{n} ({label}): {text}");
        match self.section(LOG) {
            Some((from, to)) => {
                let last = (from..to).rev().find(|i| entry(&self.lines[*i].text).is_some());
                let at = match last {
                    Some(i) => (i + 1..to).find(|j| !is_continuation(&self.lines[*j].text)).unwrap_or(to),
                    // No entry yet: under the heading, after its blank line.
                    None => from + usize::from(self.lines.get(from).is_some_and(|l| l.text.trim().is_empty())),
                };
                self.insert(at, line);
                if self.lines.get(at + 1).is_some_and(|l| !l.text.trim().is_empty() && entry(&l.text).is_none()) {
                    self.insert(at + 1, String::new());
                }
            }
            None => {
                if self.lines.last().is_some_and(|l| !l.text.trim().is_empty()) {
                    self.insert(self.lines.len(), String::new());
                }
                for text in [LOG.to_owned(), String::new(), line] {
                    self.insert(self.lines.len(), text);
                }
            }
        }
        n
    }

    /// Inserts a line at `at`, ending the line before it if it had no ending.
    fn insert(&mut self, at: usize, text: String) {
        if at > 0 && self.lines[at - 1].end.is_empty() {
            self.lines[at - 1].end = self.newline;
        }
        self.lines.insert(at, Line { text, end: self.newline });
    }

    /// The first `<key>` line before the first `## ` heading.
    fn header(&self, key: &str) -> Option<usize> {
        self.lines.iter().take_while(|l| !l.text.starts_with("## ")).position(|l| l.text.starts_with(key))
    }

    /// The lines of section `heading`: from the line after it to the next `## ` heading.
    fn section(&self, heading: &str) -> Option<(usize, usize)> {
        let start = self.lines.iter().position(|l| l.text.trim_end() == heading)? + 1;
        let end = (start..self.lines.len()).find(|i| self.lines[*i].text.starts_with("## ")).unwrap_or(self.lines.len());
        Some((start, end))
    }

    /// The indexes of the route section's table rows that name a phase number.
    fn route_lines(&self) -> Vec<usize> {
        let Some((from, to)) = self.section(ROUTE) else { return Vec::new() };
        (from..to).filter(|i| row(&self.lines[*i].text).is_some()).collect()
    }
}

/// A table line's cells, trimmed, split on `|` but not on `\|`.
fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = if line.ends_with('|') && !line.ends_with("\\|") { &line[..line.len() - 1] } else { line };
    let mut out = Vec::new();
    let mut cell = String::new();
    let mut escaped = false;
    for c in line.chars() {
        if c == '|' && !escaped {
            out.push(cell.trim().to_owned());
            cell.clear();
        } else {
            cell.push(c);
        }
        escaped = c == '\\' && !escaped;
    }
    out.push(cell.trim().to_owned());
    out
}

/// A route row, if `line` is a table line whose first cell is a number.
fn row(line: &str) -> Option<RouteRow> {
    if !line.trim_start().starts_with('|') {
        return None;
    }
    let cells = cells(line);
    let number = cells.first()?.parse().ok()?;
    let cell = |i: usize| cells.get(i).cloned().unwrap_or_default();
    Some(RouteRow { number, phase: cell(1), decision: cell(2), reason: cell(3), state: cell(4), pointer: cell(5) })
}

/// A log entry, if `line` is `- L<n> (<label>): <text>` or `- L<n>: <text>`.
fn entry(line: &str) -> Option<LogEntry> {
    let rest = line.strip_prefix("- L")?;
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let number = rest[..digits].parse().ok()?;
    let rest = &rest[digits..];
    if let Some(text) = rest.strip_prefix(": ") {
        return Some(LogEntry { number, label: String::new(), text: text.to_owned() });
    }
    let rest = rest.strip_prefix(" (")?;
    let close = rest.find("): ")?;
    Some(LogEntry { number, label: rest[..close].to_owned(), text: rest[close + 3..].to_owned() })
}

/// A line that belongs to the entry above it: indented and not blank.
fn is_continuation(line: &str) -> bool {
    line.starts_with([' ', '\t']) && !line.trim().is_empty()
}

/// `\"` and `\\` as written in a quoted request.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (c, chars.clone().next()) {
            ('\\', Some(next @ ('"' | '\\'))) => {
                out.push(next);
                chars.next();
            }
            ('\\', Some('n')) => {
                out.push('\n');
                chars.next();
            }
            ('\\', Some('r')) => {
                out.push('\r');
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
}
