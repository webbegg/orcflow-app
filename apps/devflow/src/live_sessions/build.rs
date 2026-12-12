//! The live side of the build board (S10): Start build, the ticket sessions' hand-offs, the
//! planning loop's workers, merging, "Resolve with agent", "Use new base" and a ticket's Retry.
//! Every server call, every `git` and every file write runs on a worker; the UI thread applies
//! what they send through [`crate::flows::build::apply`], which also runs the plan.
//!
//! The worker functions ([`cycle`], [`act`]) take the [`Client`] and a `send`, so a test drives
//! them against a fake server and a temp repo. A ticket session is announced (`Session`) before
//! it is prompted, so the events of its run find it.
//!
//! The planning loop runs a cycle after Start build, after every ticket hand-off, after a merge,
//! after a ticket's Retry, after "Use new base", and for every flow in Build with an integration
//! branch when devflow starts. [`take_cycle`] keeps it to one worker per flow at a time: what is
//! asked meanwhile waits on the flow's board for the next one, so no ticket starts twice and no
//! two merges run at once.

use std::path::{Path, PathBuf};

use super::{Link, Msg as Live, now_ms};
use crate::client::Client;
use crate::config::{self, Role, Settings};
use crate::flow::board::{self, Facts, Gate, Handoff, MergeOutcome, Verdict};
use crate::flow::build_files;
use crate::flow::new::flow_dir;
use crate::flow::tickets::Tickets;
use crate::flow::worktrees::{Cleanup, Repo};
use crate::flows::build::{self, Act, Cycle, How, Idle, IdleOutcome, Msg, TicketHandoff, take_cycle};
use crate::flows::{Flows, Key, flow_of, flow_of_mut};
use crate::session::Sessions;
use crate::session::hub::Action as SessionAction;
use crate::session::prompt::{self, Build};
use crate::session::saved::{SessionRecord, TicketState};
use crate::t;

/// What the build workers need of the app and the settings, read when the work starts so a
/// changed model takes effect (D26).
#[derive(Clone, Debug)]
pub struct Env {
    /// Devflow's data folder: the worktrees live under it.
    pub app_dir: PathBuf,
    pub skills_dir: PathBuf,
    pub agents_dir: PathBuf,
    pub implementer_model: String,
    pub merger_model: String,
}

impl Env {
    pub fn new(app_dir: &Path, settings: &Settings, skills_dir: &Path) -> Env {
        Env {
            app_dir: app_dir.to_owned(),
            skills_dir: skills_dir.to_owned(),
            agents_dir: config::agents_dir(skills_dir),
            implementer_model: settings.models.get(Role::Implementer).to_owned(),
            merger_model: settings.models.get(Role::Merger).to_owned(),
        }
    }
}

/// What the build prompts name for flow `key` (S10).
fn names<'a>(env: &'a Env, dir: &'a Path, key: &'a Key, integration: &'a str) -> Build<'a> {
    Build { skills_dir: &env.skills_dir, agents_dir: &env.agents_dir, flow_dir: dir, slug: &key.1, integration }
}

/// A cycle (see [`crate::flows::build`]): Start build's git and `FLOW.md` if asked, the ticket
/// hand-offs' git, "Resolve with agent", then the facts the plan needs (the base branch's sha now,
/// whether the integration worktree is clean, the tickets). It ends with `Gathered`, or with
/// `Finished` after an error, which leaves everything as it was: Start build's sha is recorded
/// only once its git and its write went through.
pub fn cycle(client: &Client, env: &Env, cycle: Cycle, send: &dyn Fn(Msg)) {
    let Cycle { key, base_branch, start_build, new_base, idles, resolves } = cycle;
    let finish = |message: String| {
        send(Msg::Error { key: key.clone(), message });
        send(Msg::Finished { key: key.clone(), replan: false });
    };
    let repo = match Repo::new(&env.app_dir, &key.0, &key.1) {
        Ok(repo) => repo,
        Err(e) => return finish(e.to_string()),
    };
    let dir = flow_dir(&key.0, &key.1);
    let tickets = Tickets::read(&dir.join("issues"));
    if start_build {
        let started = match repo.start_build(&base_branch) {
            Ok(started) => started,
            Err(e) => return finish(e.to_string()),
        };
        if let Err(e) = build_files::start_build(&dir, &key.1) {
            return finish(e.to_string());
        }
        send(Msg::BuildStarted { key: key.clone(), base_sha: started.base_sha, integration: started.integration.branch });
    }
    for idle in idles {
        let outcome = idle_outcome(&repo, &dir, &tickets, &idle, &|message| send(Msg::Error { key: key.clone(), message }));
        send(Msg::Idled { key: key.clone(), idle, outcome });
    }
    for ticket in resolves {
        resolve(client, env, &repo, &key, &dir, &ticket, send);
    }
    let base_sha = match repo.base_sha(&base_branch) {
        Ok(sha) => sha,
        Err(e) => return finish(e.to_string()),
    };
    let integration_clean = repo.integration_clean().unwrap_or_else(|e| {
        send(Msg::Error { key: key.clone(), message: e.to_string() });
        false
    });
    send(Msg::Gathered { key, facts: Facts { base_sha, gate: Gate { merging: false, integration_clean } }, tickets, new_base });
}

/// What `idle`'s session left, as git sees it now (S10): an implementer's (or fix's) branch, or a
/// merger's merge. A merger that merged also marks the ticket's file done and cleans up its
/// worktree and branch (a write that fails is `error`ed; the ticket is merged all the same).
fn idle_outcome(repo: &Repo, dir: &Path, tickets: &Tickets, idle: &Idle, error: &dyn Fn(String)) -> Result<IdleOutcome, String> {
    let number = board::ticket_number(&idle.ticket).ok_or_else(|| t!("board.git.bad_name", name = idle.ticket))?;
    match board::handoff(idle.role) {
        Some(Handoff::Branch) => repo.branch_facts(number).map(|f| IdleOutcome::Branch(board::branch_idle(f))).map_err(|e| e.to_string()),
        Some(Handoff::Merger) => {
            let verdict = board::merger_idle(repo.merger_facts(number).map_err(|e| e.to_string())?);
            let mut cleanup = Cleanup::default();
            if verdict.verdict.state == TicketState::Done {
                if let Err(e) = mark_done(dir, tickets, number) {
                    error(e);
                }
                cleanup = repo.cleanup(&[number]);
            }
            Ok(IdleOutcome::Merger(verdict, cleanup))
        }
        None => Err(t!("board.git.bad_name", name = idle.role.key())),
    }
}

/// `**Status:** done` in ticket `number`'s file.
fn mark_done(dir: &Path, tickets: &Tickets, number: u32) -> Result<(), String> {
    let file = tickets.get(number).map(|t| t.file.clone()).ok_or_else(|| t!("board.file.missing", path = dir.join("issues").display()))?;
    build_files::mark_ticket_done(dir, &file).map_err(|e| e.to_string())
}

/// "Resolve with agent" on `ticket`'s conflict: a merger session in the integration worktree,
/// told which branch to merge, on the merger's model.
fn resolve(client: &Client, env: &Env, repo: &Repo, key: &Key, dir: &Path, ticket: &str, send: &dyn Fn(Msg)) {
    let Some(number) = board::ticket_number(ticket) else { return };
    let integration = repo.integration_dir();
    let session = match client.create_session(&integration) {
        Ok(id) => id,
        Err(e) => return send(Msg::Error { key: key.clone(), message: e.to_string() }),
    };
    let record =
        SessionRecord { id: session.clone(), role: Role::Merger, dir: integration, ticket: Some(ticket.to_owned()), state: "idle".to_owned() };
    send(Msg::Session { key: key.clone(), record });
    let branch = repo.integration_branch();
    let text = prompt::merger_prompt(&names(env, dir, key, &branch), &repo.ticket_branch(number));
    if let Err(e) = client.prompt(&session, &env.merger_model, &text) {
        send(Msg::TicketFailed { key: key.clone(), ticket: ticket.to_owned(), session: Some(session), reason: e.to_string() });
    }
}

/// An act (see [`crate::flows::build`]): starts the implementers the plan picked, merges the
/// ticket it picked (then marks its file done and cleans up its worktree and branch), and writes
/// `FLOW.md`'s Build row `done` once every ticket is. It ends with `Finished`, asking for another
/// plan after a merge attempt (the next in the queue, or the tickets it unblocked).
pub fn act(client: &Client, env: &Env, act: Act, send: &dyn Fn(Msg)) {
    let Act { key, starts, merge, done } = act;
    let repo = match Repo::new(&env.app_dir, &key.0, &key.1) {
        Ok(repo) => repo,
        Err(e) => {
            send(Msg::Error { key: key.clone(), message: e.to_string() });
            return send(Msg::Finished { key, replan: false });
        }
    };
    let dir = flow_dir(&key.0, &key.1);
    for (number, file) in starts {
        start_implementer(client, env, &repo, &key, &dir, number, file.as_deref(), send);
    }
    let replan = merge.is_some();
    if let Some((ticket, number, file)) = merge {
        let outcome = repo.merge(number);
        let (mut cleanup, mut note) = (Cleanup::default(), None);
        if outcome == MergeOutcome::Merged {
            let marked = match file {
                Some(file) => build_files::mark_ticket_done(&dir, &file).map_err(|e| e.to_string()),
                None => Err(t!("board.file.missing", path = dir.join("issues").display())),
            };
            note = marked.err();
            cleanup = repo.cleanup(&[number]);
        }
        send(Msg::Merged { key: key.clone(), ticket, outcome, cleanup, note });
    }
    if done {
        if let Err(e) = build_files::build_done(&dir) {
            send(Msg::Error { key: key.clone(), message: e.to_string() });
        }
        build_finished(&key);
    }
    send(Msg::Finished { key, replan });
}

/// Every ticket is merged. **T13 hook:** the code-review session (S11) starts here; until then
/// the board says "Ready for review" and nothing more happens. `Repo::finish` is not run: that
/// is the flow's end (D24), after review and retro.
fn build_finished(key: &Key) {
    sleipnir_shell::log::write(sleipnir_shell::log::Level::Info, format_args!("devflow: every ticket of {} is merged; ready for review", key.1));
}

/// Ticket `number`'s implementer: its branch and worktree (reused if there), a session there,
/// announced, then prompted with S10's implementer prompt on the implementer's model. A failure
/// fails the ticket with the reason (D23).
#[allow(clippy::too_many_arguments)]
fn start_implementer(client: &Client, env: &Env, repo: &Repo, key: &Key, dir: &Path, number: u32, file: Option<&str>, send: &dyn Fn(Msg)) {
    let ticket = board::ticket_id(number);
    let fail = |session: Option<String>, reason: String| send(Msg::TicketFailed { key: key.clone(), ticket: ticket.clone(), session, reason });
    let worktree = match repo.ticket(number) {
        Ok(worktree) => worktree,
        Err(e) => return fail(None, e.to_string()),
    };
    let session = match client.create_session(&worktree.dir) {
        Ok(id) => id,
        Err(e) => return fail(None, e.to_string()),
    };
    let record = SessionRecord {
        id: session.clone(),
        role: Role::Implementer,
        dir: worktree.dir.clone(),
        ticket: Some(ticket.clone()),
        state: "idle".to_owned(),
    };
    send(Msg::Session { key: key.clone(), record });
    let integration = repo.integration_branch();
    let ticket_file = dir.join("issues").join(file.unwrap_or_default());
    let text = prompt::implementer_prompt(&names(env, dir, key, &integration), &ticket_file, &worktree.branch);
    if let Err(e) = client.prompt(&session, &env.implementer_model, &text) {
        fail(Some(session), e.to_string());
    }
}

impl Link {
    /// Runs a cycle for flow `key` on a worker if its board has work and no worker runs. A cycle
    /// that cannot start is not dropped: its hand-offs make their tickets wait with why.
    pub(super) fn kick(&self, sessions: &mut Sessions, flows: &mut Flows, key: &Key, settings: &Settings, skills_dir: &Path) -> bool {
        let Some(work) = take_cycle(&sessions.saved, flows, key) else { return false };
        let env = Env::new(&self.data_dir, settings, skills_dir);
        let idles = work.idles.clone();
        let started = self.try_call("devflow-build-cycle", move |client, out| {
            cycle(client, &env, work, &|m| {
                out.send(Live::Build(m));
            });
            Ok(())
        });
        let Err(why) = started else { return false };
        let board = flows.boards.entry(key.clone()).or_default();
        board.busy = false;
        board.error = Some(why.clone());
        let Some(flow) = flow_of_mut(&mut sessions.saved, key) else { return false };
        for idle in &idles {
            board::apply(flow, &idle.ticket, Verdict { state: TicketState::Waiting, reason: Some(why.clone()) });
        }
        !idles.is_empty()
    }

    /// Runs an act on a worker; one that cannot start ends the flow's turn with why.
    fn act(&self, flows: &mut Flows, act: Act, settings: &Settings, skills_dir: &Path) {
        let key = act.key.clone();
        let env = Env::new(&self.data_dir, settings, skills_dir);
        let started = self.try_call("devflow-build-act", move |client, out| {
            self::act(client, &env, act, &|m| {
                out.send(Live::Build(m));
            });
            Ok(())
        });
        if let Err(why) = started {
            let board = flows.boards.entry(key).or_default();
            board.busy = false;
            board.error = Some(why);
        }
    }

    /// Takes what a build worker sent, then runs what comes next for its flow. Whether
    /// `flows.json` changed.
    pub(super) fn build_msg(&self, sessions: &mut Sessions, flows: &mut Flows, msg: Msg, settings: &Settings, skills_dir: &Path) -> bool {
        let key = msg.key().clone();
        let out = build::apply(sessions, flows, msg, now_ms());
        if let Some(act) = out.act {
            self.act(flows, act, settings, skills_dir);
        }
        self.kick(sessions, flows, &key, settings, skills_dir) | out.save
    }

    /// A ticket session's hand-off (S10): a failure fails its ticket now and plans; an Idle waits
    /// for git on the flow's next cycle. Whether `flows.json` changed.
    pub(super) fn ticket_handoff(
        &self,
        sessions: &mut Sessions,
        flows: &mut Flows,
        handoff: TicketHandoff,
        settings: &Settings,
        skills_dir: &Path,
    ) -> bool {
        let TicketHandoff { key, idle, how } = handoff;
        let board = flows.boards.entry(key.clone()).or_default();
        let saved = match how {
            How::Now(verdict) => {
                board.plan_wanted = true;
                flow_of_mut(&mut sessions.saved, &key).map(|flow| board::apply(flow, &idle.ticket, verdict)).is_some()
            }
            How::Read => {
                board.idles.push(idle);
                false
            }
        };
        self.kick(sessions, flows, &key, settings, skills_dir) | saved
    }

    /// What the board asked (S10). Whether `flows.json` changed.
    pub(super) fn board_action(
        &self,
        sessions: &mut Sessions,
        flows: &mut Flows,
        action: BoardAction,
        settings: &Settings,
        skills_dir: &Path,
    ) -> bool {
        let (key, mut saved) = (action.key().clone(), false);
        let board = flows.boards.entry(key.clone()).or_default();
        board.error = None;
        match action {
            BoardAction::StartBuild(_) => board.start_build = true,
            BoardAction::UseNewBase(_) => board.new_base = true,
            BoardAction::Resolve(_, ticket) => {
                if board::free_slots(&sessions.saved.flows) == 0 {
                    board.error = Some(t!("board.cap_full", cap = board::CAP));
                } else if !board.resolves.contains(&ticket) {
                    board.resolves.push(ticket);
                }
            }
            BoardAction::RetryTicket(_, ticket) => {
                board.plan_wanted = true;
                match flow_of(&sessions.saved, &key).and_then(|f| board::retry_session(f, &ticket)) {
                    Some(session) => sessions.actions.push(SessionAction::Retry { session: session.id.clone() }),
                    // It failed before it had a session (its worktree or session could not be
                    // made): it goes back to the queue, and the plan starts it again.
                    None => {
                        if let Some(flow) = flow_of_mut(&mut sessions.saved, &key) {
                            board::apply(flow, &ticket, Verdict { state: TicketState::Ready, reason: None });
                            saved = true;
                        }
                    }
                }
            }
        }
        self.kick(sessions, flows, &key, settings, skills_dir) | saved
    }

    /// The flows in Build a restore found (S10): each gets its board, and one whose build started
    /// is planned again.
    pub(super) fn restored_builds(&mut self, sessions: &mut Sessions, flows: &mut Flows, settings: &Settings, skills_dir: &Path) -> bool {
        let mut saved = false;
        for key in std::mem::take(&mut self.builds) {
            flows.boards.entry(key.clone()).or_default().plan_wanted = true;
            saved |= self.kick(sessions, flows, &key, settings, skills_dir);
        }
        saved
    }
}

/// The board's part of [`crate::flows::Action`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardAction {
    StartBuild(Key),
    UseNewBase(Key),
    Resolve(Key, String),
    RetryTicket(Key, String),
}

impl BoardAction {
    fn key(&self) -> &Key {
        match self {
            BoardAction::StartBuild(key) | BoardAction::UseNewBase(key) | BoardAction::Resolve(key, _) | BoardAction::RetryTicket(key, _) => key,
        }
    }
}
