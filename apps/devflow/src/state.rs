//! Devflow's state: the settings in memory, the opencode connection the home screen shows, and
//! (after the live gate only) the parts of a running sidecar.
//!
//! Nothing here starts anything: [`crate::live`] fills `live` and `data_dir` in a live run, and
//! every test, `check_scenes`, `runtime_for` and `--snap` leave them `None`, so they show the
//! fixture ([`FIXTURE_VERSION`]) and write nothing (D9).

use std::path::PathBuf;

use rune::TextEdit;
use sleipnir_kernel::Slot;

use crate::config::{self, Role, Settings};

/// What a startup check found wrong; a state page names it.
#[cfg(unix)]
pub use crate::sidecar::checks::Problem;

/// What a startup check found wrong; a state page names it. (The checks run on Unix only, D13;
/// the type exists everywhere so the scenes and the page do.)
#[cfg(not(unix))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    NoBinary { looked_for: String },
    UnsupportedVersion { found: String },
    MissingSkills { path: PathBuf },
}

/// The version the fixture's connected home shows.
pub const FIXTURE_VERSION: &str = "2.4.3";
/// The address the fixture's connected home shows.
pub const FIXTURE_ADDRESS: &str = "127.0.0.1:4096";

/// Where the app stands with its opencode server, as the home screen shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Conn {
    /// The server is being started, and has not answered yet.
    Starting,
    Connected {
        version: String,
        /// `127.0.0.1:<port>`.
        address: String,
    },
    /// A startup check failed; nothing was started.
    Problem(Problem),
    /// The server is stopped for good (until the user restarts it); `tail` is its last stderr.
    Stopped { tail: String },
}

impl Conn {
    /// The fixture's connected state, shown by every run that is not live.
    pub fn fixture() -> Self {
        Conn::Connected { version: FIXTURE_VERSION.into(), address: FIXTURE_ADDRESS.into() }
    }
}

/// The gate for everything that reaches outside (S4): the app is running (`handle`) and is not
/// headless. `handle` alone is not enough (`--snap` sets it), and `!is_headless()` alone is not
/// enough (it is true under `cargo test`).
pub fn is_live(handle_present: bool, headless: bool) -> bool {
    handle_present && !headless
}

/// The text fields of the settings page: what is typed there becomes the settings
/// ([`State::sync_from_edits`]).
pub struct Edits {
    pub opencode: TextEdit,
    pub skills: TextEdit,
    /// One per role, in [`Role::ALL`]'s order.
    pub models: [TextEdit; 8],
}

impl Edits {
    pub fn of(settings: &Settings) -> Self {
        Self {
            opencode: TextEdit::new(settings.opencode_path.clone()),
            skills: TextEdit::new(settings.skills_dir.clone()),
            models: std::array::from_fn(|i| TextEdit::new(settings.models.get(Role::ALL[i]).to_owned())),
        }
    }
}

/// Devflow's own state, kept in a kernel slot its feature registers.
pub struct State {
    /// The settings in memory: the file's when a live run loaded it, else the defaults.
    pub settings: Settings,
    /// Why the settings file was not used (it was broken), if it was not; the page says so.
    pub settings_error: Option<String>,
    pub edits: Edits,
    /// The settings changed since they were last saved.
    pub dirty: bool,
    /// The app's data folder, set by the live start only. While `None` nothing is saved.
    pub data_dir: Option<PathBuf>,
    /// `None`: not started, the home shows [`Self::shown`]'s default.
    pub conn: Option<Conn>,
    /// The "opencode stopped" banner above the home.
    pub banner: bool,
    /// The window's waker, from the setup hook; the start needs it for its `Inbox`es.
    pub waker: Option<rune::Waker>,
    /// The start function was called (once).
    pub started: bool,
    /// The role sessions, and the one the session view shows (S5).
    pub sessions: crate::session::Sessions,
    /// The flows the home lists, the new-flow form and the flow view (S7).
    pub flows: crate::flows::Flows,
    /// The terminals opened from a session, and the one the terminal view shows (S12).
    pub terminals: crate::terminal::Terminals,
    /// The sidecar, once the live gate passed.
    #[cfg(unix)]
    pub live: Option<crate::live::Live>,
}

impl Default for State {
    fn default() -> Self {
        let settings = Settings::default();
        Self {
            edits: Edits::of(&settings),
            settings,
            settings_error: None,
            dirty: false,
            data_dir: None,
            conn: None,
            banner: false,
            waker: None,
            started: false,
            sessions: crate::session::Sessions::default(),
            flows: crate::flows::Flows::default(),
            terminals: crate::terminal::Terminals::default(),
            #[cfg(unix)]
            live: None,
        }
    }
}

/// Devflow's state slot.
pub static STATE: Slot<State> = Slot::new();

/// The text of `edit`, trimmed; `default` when it is empty (an empty field means the default).
fn typed(edit: &TextEdit, default: &str) -> String {
    let text = edit.text.trim();
    if text.is_empty() { default.to_owned() } else { text.to_owned() }
}

impl State {
    /// What the home shows: the connection, or when there is none yet, "starting" in a live run
    /// and the fixture's connected state otherwise.
    pub fn shown(&self, live_run: bool) -> Conn {
        match (&self.conn, live_run) {
            (Some(conn), _) => conn.clone(),
            (None, true) => Conn::Starting,
            (None, false) => Conn::fixture(),
        }
    }

    /// Takes `settings` as the ones in memory, and fills the page's fields from them.
    pub fn set_settings(&mut self, settings: Settings) {
        self.edits = Edits::of(&settings);
        self.settings = settings;
    }

    /// Changes the settings with `f`; a change is queued to be saved.
    pub fn change(&mut self, f: impl FnOnce(&mut Settings)) {
        let mut next = self.settings.clone();
        f(&mut next);
        if next != self.settings {
            self.settings = next;
            self.dirty = true;
        }
    }

    /// What was typed in the fields becomes the settings. Whether anything changed.
    pub fn sync_from_edits(&mut self) -> bool {
        let (edits, defaults) = (&self.edits, Settings::default());
        let mut next = self.settings.clone();
        next.opencode_path = typed(&edits.opencode, &defaults.opencode_path);
        next.skills_dir = typed(&edits.skills, &defaults.skills_dir);
        for (edit, role) in edits.models.iter().zip(Role::ALL) {
            *next.models.get_mut(role) = typed(edit, defaults.models.get(role));
        }
        let changed = next != self.settings;
        if changed {
            self.settings = next;
            self.dirty = true;
        }
        changed
    }

    /// Saves the settings if they changed and a data folder is set (a live run): headless runs
    /// and tests write nothing. A failure is logged, not retried every frame.
    pub fn save_if_dirty(&mut self) {
        if !self.dirty {
            return;
        }
        let Some(dir) = &self.data_dir else { return };
        self.dirty = false;
        if let Err(e) = self.settings.save(dir) {
            sleipnir_shell::log::warn(format_args!("couldn't save {}: {e}", config::path(dir).display()));
        }
    }
}
