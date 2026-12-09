//! The live side of the role sessions (S5), Unix only (D13): once the server answers, a worker
//! reads its event stream into [`Sessions`]; `flows.json` is restored (the sessions a shutdown
//! stopped are interrupted) and saved on every change; each change of state notifies; a
//! transcript out of date is fetched; every `server.connected` after the first resyncs; and the
//! view's actions are carried out. Every server call runs on a worker.
//!
//! [`crate::live`] owns the [`Link`] and calls [`Link::connect`] when a server answers and
//! [`drain`] from its INGEST drain.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use orcflow_shell::{Inbox, Outbox, Worker};
use serde_json::Value;

use crate::client::{Client, Event};
use crate::config::{Role, Settings};
use crate::session::control::{self, Retried};
use crate::session::hub::{Action, Change, Sessions};
use crate::session::notify::{self, System};
use crate::session::run_state::Snapshot;
use crate::session::{prompt, saved};

/// What the session workers send to the UI thread.
pub enum Msg {
    Event(Event),
    Messages {
        session: String,
        messages: Vec<Value>,
    },
    Resynced(Vec<(String, Snapshot)>),
    /// A Retry that had to start a new session (D26): it replaces `old`.
    Replaced {
        old: String,
        new: String,
    },
    /// A server call failed: logged.
    Failed(String),
}

/// The link between the sessions and the current server.
pub struct Link {
    inbox: Inbox<Msg>,
    client: Option<Client>,
    /// Stops the current event reader.
    stop: Arc<AtomicBool>,
    /// A `server.connected` was seen: the next one is a reconnect.
    connected_once: bool,
    /// `flows.json` was read (once, at the first connection).
    restored: bool,
    data_dir: PathBuf,
}

impl Link {
    pub fn new(waker: rune::Waker, data_dir: PathBuf) -> Link {
        Link { inbox: Inbox::new(waker), client: None, stop: Arc::new(AtomicBool::new(false)), connected_once: false, restored: false, data_dir }
    }

    /// A server answered on `base_url`: reads its events from now on (ending the reader of an
    /// earlier server), and on the first one restores `flows.json` into `sessions`.
    pub fn connect(&mut self, base_url: &str, password: &str, sessions: &mut Sessions) {
        self.stop.store(true, Ordering::SeqCst);
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = stop.clone();
        let client = Client::new(base_url, password);
        self.client = Some(client.clone());
        let reader = Worker::spawn("devflow-events", self.inbox.outbox(), move |out: Outbox<Msg>| {
            client.events(&stop, |event| out.send(Msg::Event(event)) && !stop.load(Ordering::SeqCst));
        });
        if let Err(e) = reader {
            orcflow_shell::log::warn(format_args!("couldn't read opencode's events: {e}"));
        }
        if !self.restored {
            self.restored = true;
            self.restore(sessions);
        }
    }

    /// Stops reading events (the app closes).
    pub fn close(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.client = None;
    }

    fn restore(&mut self, sessions: &mut Sessions) {
        let loaded = match saved::load(&self.data_dir) {
            Ok(loaded) => loaded,
            Err(e) => {
                // A broken file is kept as it is, and nothing is written over it.
                orcflow_shell::log::warn(format_args!("couldn't read {}: {e}", saved::path(&self.data_dir).display()));
                self.restored = false;
                return;
            }
        };
        let stopped = sessions.restore(loaded);
        for session in stopped {
            self.call("devflow-interrupt", move |client, _| client.interrupt(&session).map(|_| ()));
        }
        let ids: Vec<String> = sessions.list.keys().cloned().collect();
        ids.into_iter().for_each(|id| self.fetch(id));
        self.save(sessions);
    }

    /// Runs `f` with the current client on a worker; an error is logged.
    fn call(&self, name: &str, f: impl FnOnce(&Client, &Outbox<Msg>) -> Result<(), crate::client::Error> + Send + 'static) {
        let Some(client) = self.client.clone() else { return };
        let worker = Worker::spawn(name, self.inbox.outbox(), move |out: Outbox<Msg>| {
            if let Err(e) = f(&client, &out) {
                out.send(Msg::Failed(e.to_string()));
            }
        });
        if let Err(e) = worker {
            orcflow_shell::log::warn(format_args!("couldn't start {name}: {e}"));
        }
    }

    fn fetch(&self, session: String) {
        self.call("devflow-messages", move |client, out| {
            let messages = client.messages(&session)?;
            out.send(Msg::Messages { session, messages });
            Ok(())
        });
    }

    fn save(&self, sessions: &Sessions) {
        if !self.restored {
            return;
        }
        if let Err(e) = saved::save(&self.data_dir, &sessions.saved) {
            orcflow_shell::log::warn(format_args!("couldn't save {}: {e}", saved::path(&self.data_dir).display()));
        }
    }

    fn changes(&self, changes: Vec<Change>, sessions: &Sessions, settings: &Settings) {
        let mut save = false;
        for change in changes {
            match change {
                Change::State { session, old } => {
                    if let Some(ui) = sessions.list.get(&session) {
                        notify::on_change(&System, &settings.notify, &session, &ui.label, &old, &ui.state);
                    }
                }
                Change::Messages { session } => self.fetch(session),
                Change::Resumed { session } => self.call("devflow-interrupt", move |client, _| client.interrupt(&session)),
                Change::Saved => save = true,
            }
        }
        if save {
            self.save(sessions);
        }
    }

    /// Carries out the view's actions.
    fn actions(&self, sessions: &mut Sessions, settings: &Settings, skills_dir: &Path) {
        for action in std::mem::take(&mut sessions.actions) {
            match action {
                Action::Steer { session, text } => {
                    let Some(model) = model_of(sessions, settings, &session) else { continue };
                    sessions.resumes.prompted(&session);
                    self.call("devflow-steer", move |client, _| client.prompt(&session, &model, &text));
                }
                Action::Stop { session } => self.call("devflow-stop", move |client, _| control::stop(client, &session)),
                Action::Reply { request, reply } => {
                    self.call("devflow-reply", move |client, _| client.reply_permission(&request.session, &request.id, reply));
                }
                Action::Retry { session } => {
                    let Some(model) = model_of(sessions, settings, &session) else { continue };
                    let Some((dir, role_prompt)) = retry_inputs(sessions, skills_dir, &session) else { continue };
                    sessions.resumes.prompted(&session);
                    self.call("devflow-retry", move |client, out| {
                        if let Retried::New(new) = control::retry(client, &session, &model, &dir, &role_prompt)? {
                            out.send(Msg::Replaced { old: session, new });
                        }
                        Ok(())
                    });
                }
            }
        }
    }
}

/// The model of `session`'s role, from the settings now (D26: a changed model takes effect).
fn model_of(sessions: &Sessions, settings: &Settings, session: &str) -> Option<String> {
    let role: Role = sessions.list.get(session)?.role;
    Some(settings.models.get(role).to_owned())
}

/// A retried session's folder and role prompt, from `flows.json`.
fn retry_inputs(sessions: &Sessions, skills_dir: &Path, session: &str) -> Option<(PathBuf, String)> {
    sessions.saved.flows.iter().find_map(|flow| {
        let record = flow.sessions.iter().find(|r| r.id == session)?;
        let flow_dir = flow.project.join(".scratch").join(&flow.slug);
        Some((record.dir.clone(), prompt::role_prompt(record.role, skills_dir, &flow_dir, &flow.slug)))
    })
}

/// The INGEST drain's part for the sessions: what the workers sent, then the view's actions.
/// Whether anything the view shows changed.
pub fn drain(link: &mut Link, sessions: &mut Sessions, settings: &Settings, skills_dir: &Path) -> bool {
    let mut changed = false;
    for msg in link.inbox.drain() {
        changed = true;
        match msg {
            Msg::Event(event) if event.kind == "server.connected" => {
                if link.connected_once {
                    let roots = control::roots(&sessions.tracker);
                    link.call("devflow-resync", move |client, out| {
                        out.send(Msg::Resynced(control::snapshots(client, &roots)?));
                        Ok(())
                    });
                }
                link.connected_once = true;
            }
            Msg::Event(event) => {
                let changes = sessions.apply(&event);
                link.changes(changes, sessions, settings);
            }
            Msg::Messages { session, messages } => {
                if let Some(ui) = sessions.list.get_mut(&session) {
                    ui.set_messages(&messages);
                }
            }
            Msg::Resynced(snapshots) => {
                let changes = sessions.resynced(snapshots);
                link.changes(changes, sessions, settings);
            }
            Msg::Replaced { old, new } => {
                sessions.replace(&old, &new);
                link.save(sessions);
                link.fetch(new);
            }
            Msg::Failed(e) => orcflow_shell::log::warn(format_args!("opencode: {e}")),
        }
    }
    if !sessions.actions.is_empty() {
        changed = true;
        link.actions(sessions, settings, skills_dir);
    }
    changed
}
