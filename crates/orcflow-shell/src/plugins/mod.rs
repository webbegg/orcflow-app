//! Plugins in the app: one sandboxed JavaScript VM ([`rune_psychoscript::Script`]) per plugin,
//! stepped through its [`Life`]. A plugin's entry module (`init.js`, or `init.ts`) exports
//! `{ activate(ctx) { ... } }`; `ctx` is all it can reach, and is frozen:
//!
//! | Call | What it does |
//! | --- | --- |
//! | `ctx.AddCommand({ id, title, keybind?, run })` | A command in the palette and on the Shortcuts page; `id` must start with the plugin's id and a dot. |
//! | `ctx.Toast(title, body?, { kind?, action? }?)` | A toast. `kind` is `info`, `success`, `warning`, or `error` (stays until closed); `action = { label, command }` adds a button that runs one of the plugin's own commands and closes the toast. |
//! | `ctx.Get(key)`, `ctx.Set(key, value)` | The plugin's own saved values (plain data; `null` or `undefined` removes, and `Get` of a missing key is `null`). |
//! | `ctx.AddSettingsPage({ id, title, description?, render })` | A page in Settings, drawn by `render(view)` with `@rune/ui` and the settings nodes in [`surface`]. |
//! | `ctx.CreateEditor(initial?)` | The text of a `ui.field`, kept by the app: `editor.GetText()`, `editor.SetText(text)`. Make editors in `activate`; they last until the plugin stops. |
//! | `ctx.ListWindows()` | Only with `"permissions": ["windows"]` in `plugin.json`. Every app's open windows, front to back: `{ windows: [{ id, app, pid, title, x, y, w, h, onScreen }], titles }`; see [`windows`]. Throws where the system has no list. |
//!
//! `activate` runs to the end before the plugin counts as started, so it can't be `async`.
//!
//! Installed plugins (`<config>/plugins`) run only once the user approves their exact code on
//! the Plugins page (see [`Approval`]); built-in and `--plugin-dir` plugins need no approval.
//! Each plugin's total time in its VM is capped by a [`Budget`], and its output by a
//! [`LogThrottle`].
//!
//! A plugin with a folder reloads from it when its files change ([`hot`]) or its Reload is
//! pressed. An installed one whose code changed waits for approval again; a folder that no
//! longer reads leaves the running code as it is and says why. A folder added to a plugins
//! folder while the app runs is loaded as at launch (an installed one waits for approval), and
//! a plugin whose folder is removed stops and leaves the list.
//!
//! Script code never holds the app: what it asks for queues as a [`Request`] and is carried out
//! once the VM returns, by [`drain`].

mod ctx;
pub mod hot;
pub mod page;
mod store;
pub mod surface;
pub mod windows;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use orcflow_kernel::{Feature, KernelBuilder};
use orcflow_plugin::{Effect, Event, Life, Plugin, Tier};
use rune::Tx;
use rune_psychoscript::{JsFn, Script, ScriptOptions, Sources};

use crate::App;
use crate::commands::Cmd;
use crate::shell::toast;
use crate::tick::stage;

pub use store::PluginStore;

/// How long a plugin that failed to start waits before its one retry.
pub const RETRY_SECS: f64 = 2.0;

// Caps on what a script can make the host hold. The VM's own memory limit covers the VM, not
// copies on the Rust side; these keep those small whatever a script does.
/// Requests waiting to be carried out, across all plugins.
pub const MAX_QUEUED: usize = 32;
/// Commands one plugin can add.
pub const MAX_COMMANDS: usize = 64;
/// Characters in a command id after the `<plugin>.` prefix, and in a command title.
pub const MAX_NAME: usize = 64;
pub const MAX_TITLE: usize = 120;
/// A toast button's label: one short line in the card.
pub const MAX_ACTION_LABEL: usize = 32;
/// Characters kept of a toast's title and body.
pub const MAX_TOAST_TITLE: usize = 200;
pub const MAX_TOAST_BODY: usize = 1000;
/// Settings pages one plugin can add, and the characters of a page's description.
pub const MAX_PAGES: usize = 8;
pub const MAX_PAGE_DESC: usize = 300;
/// Editors (`ctx.CreateEditor`) one plugin can make, and the characters each holds.
pub const MAX_EDITORS: usize = 16;
pub const MAX_FIELD: usize = 2000;

/// How long one plugin may run inside each [`BUDGET_WINDOW`] seconds of app time.
pub const BUDGET: Duration = Duration::from_millis(300);
pub const BUDGET_WINDOW: f64 = 1.0;

/// Time a plugin spent in its VM in the current window. The watchdog bounds each entry; this
/// bounds their sum, so a plugin that yields often still can't slow every frame.
#[derive(Debug, Default)]
pub struct Budget {
    window_start: f64,
    used: Duration,
}

/// A plugin's [`Budget`], shared with what charges it from outside a poll: its commands, its
/// pages' renders and their presses. Going over is noted here and acted on at the next poll
/// (or at once by a command), never while the VM is still on the stack.
#[derive(Debug, Default)]
pub struct Meter {
    budget: Budget,
    /// App time at the last poll.
    now: f64,
    over: bool,
}

impl Meter {
    pub fn charge(&mut self, spent: Duration) {
        if self.budget.charge(self.now, spent) {
            self.over = true;
        }
    }

    /// Times `f` and charges it.
    pub fn timed<R>(meter: &RefCell<Meter>, f: impl FnOnce() -> R) -> R {
        let started = std::time::Instant::now();
        let out = f();
        meter.borrow_mut().charge(started.elapsed());
        out
    }
}

impl Budget {
    /// Adds `spent` at `now`; whether the plugin is now over budget.
    pub fn charge(&mut self, now: f64, spent: Duration) -> bool {
        if now - self.window_start >= BUDGET_WINDOW {
            *self = Budget { window_start: now, used: Duration::ZERO };
        }
        self.used += spent;
        self.used > BUDGET
    }
}

/// Lines of output (`print`, warnings) one plugin may write each second, and their length.
pub const LOG_LINES: u32 = 20;
pub const MAX_LOG_LINE: usize = 500;

#[derive(Debug, PartialEq, Eq)]
pub enum LogVerdict {
    Write,
    /// Over the limit for the first time this second: say lines are being dropped.
    Notice,
    Drop,
}

/// Counts a plugin's output lines per second.
#[derive(Debug, Default)]
pub struct LogThrottle {
    window_start: f64,
    lines: u32,
}

impl LogThrottle {
    pub fn admit(&mut self, now: f64) -> LogVerdict {
        if now - self.window_start >= 1.0 {
            *self = LogThrottle { window_start: now, lines: 0 };
        }
        self.lines = self.lines.saturating_add(1);
        match self.lines {
            n if n <= LOG_LINES => LogVerdict::Write,
            n if n == LOG_LINES + 1 => LogVerdict::Notice,
            _ => LogVerdict::Drop,
        }
    }
}

impl LogThrottle {
    /// What to write for one piece of plugin output, line by line, within the limit.
    pub fn lines(&mut self, now: f64, id: &str, text: &str) -> Vec<String> {
        let mut out = Vec::new();
        for line in text.lines() {
            match self.admit(now) {
                LogVerdict::Write => out.push(log_line(id, line)),
                LogVerdict::Notice => out.push(log_line(id, "more output this second was dropped")),
                LogVerdict::Drop => break,
            }
        }
        out
    }
}

/// One line of a plugin's output as logged ([`crate::log`]).
/// Control characters (terminal escapes among them) become U+FFFD; tabs stay.
pub fn log_line(id: &str, text: &str) -> String {
    let clean: String = text.chars().map(|c| if c.is_control() && c != '\t' { '\u{fffd}' } else { c }).collect();
    format!("plugin {id}: {}", ctx::cut(clean, MAX_LOG_LINE))
}

/// Logs a plugin's output lines ([`crate::log`]) at their level, within its [`LogThrottle`].
/// The first line of its last error goes to `last_error`, for why the engine stopped it.
fn log_writer(id: String, last_error: Rc<RefCell<Option<String>>>) -> impl Fn(rune_psychoscript::LogLevel, &str) + 'static {
    use rune_psychoscript::LogLevel;
    let (throttle, clock) = (RefCell::new(LogThrottle::default()), std::time::Instant::now());
    move |level, text| {
        if level == LogLevel::Error {
            *last_error.borrow_mut() = Some(ctx::cut(text.lines().next().unwrap_or_default().to_owned(), MAX_LOG_LINE));
        }
        let at = match level {
            LogLevel::Info => crate::log::Level::Info,
            LogLevel::Warn => crate::log::Level::Warn,
            LogLevel::Error => crate::log::Level::Error,
        };
        let text = format!("[{level:?}] {text}");
        for line in throttle.borrow_mut().lines(clock.elapsed().as_secs_f64(), &id, &text) {
            crate::log::write(at, line);
        }
    }
}

/// How long one entry into a plugin's VM may run without awaiting, and how big its heap may
/// grow. Going over either ends the VM (see `Loaded::overran`).
pub const VM_TIME_LIMIT: Duration = Duration::from_millis(250);
pub const VM_MEMORY_LIMIT: usize = 64 << 20;

fn stopped_by_engine_message(why: Option<&str>) -> String {
    match why {
        Some(why) => format!("was stopped by the script engine: {why}"),
        None => format!(
            "was stopped by the script engine (a run over {} ms without awaiting, or memory over {} MiB)",
            VM_TIME_LIMIT.as_millis(),
            VM_MEMORY_LIMIT >> 20
        ),
    }
}

fn overran_message() -> String {
    format!(
        "used too much time (over {} ms in {BUDGET_WINDOW} s), so it was stopped",
        BUDGET.as_millis()
    )
}

/// What a script asked the app for.
#[derive(Debug, PartialEq)]
pub enum Request {
    Toast(toast::Notice),
}

/// A command a plugin added.
pub struct PluginCommand {
    /// The VM that added it ([`Contribs`]).
    vm: u64,
    pub id: &'static str,
    pub title: String,
    /// Its keybind spec, checked to read.
    pub keybind: Option<String>,
    run: JsFn,
}

/// A settings page a plugin added.
pub struct PluginPage {
    vm: u64,
    /// `<plugin>.<page>`.
    pub id: &'static str,
    pub title: String,
    pub description: String,
    /// The app's page it's a section of (`page`: `general`, `appearance`, `notifications`), at
    /// that page's end; `None` for a page of its own in the rail.
    pub host: Option<&'static str>,
    render: JsFn,
    /// `renderActions`: what it draws at the end of its header.
    actions: Option<JsFn>,
}

/// What a plugin's VMs contributed, each entry tagged with the VM that added it; cleared when
/// the plugin stops. Only the running VM's entries count: a VM the script engine starts on its own (the
/// error card's Reload) adds its entries as it starts, and whether it replaces the running one
/// or fails, the other VM's entries are left behind, holding functions of a dropped VM. Readers
/// go through `Loaded::vm`; `Contribs::keep` drops the rest.
#[derive(Default)]
pub struct Contribs {
    commands: Vec<PluginCommand>,
    pages: Vec<PluginPage>,
}

impl Contribs {
    fn clear(&mut self) {
        self.commands.clear();
        self.pages.clear();
    }

    /// Keeps only VM `vm`'s entries.
    fn keep(&mut self, vm: Option<u64>) {
        self.commands.retain(|c| Some(c.vm) == vm);
        self.pages.retain(|p| Some(p.vm) == vm);
    }

    fn commands_of(&self, vm: Option<u64>) -> impl Iterator<Item = &PluginCommand> {
        self.commands.iter().filter(move |c| Some(c.vm) == vm)
    }

    fn pages_of(&self, vm: Option<u64>) -> impl Iterator<Item = &PluginPage> {
        self.pages.iter().filter(move |p| Some(p.vm) == vm)
    }
}

/// One plugin and its VM.
pub struct Loaded {
    pub plugin: Plugin,
    pub life: Life,
    /// Why it last failed to start.
    pub error: Option<String>,
    /// Why its folder couldn't be read again; the code it had keeps running.
    pub reload_error: Option<String>,
    script: Option<Script>,
    contribs: Rc<RefCell<Contribs>>,
    store: Rc<RefCell<PluginStore>>,
    retry_at: Option<f64>,
    queued: Vec<Event>,
    meter: Rc<RefCell<Meter>>,
    /// The first line of the last error its VM logged.
    last_error: Rc<RefCell<Option<String>>>,
    /// The text its fields edit, owned here so a field edits it in place.
    editors: Vec<rune::TextEdit>,
    /// Bumped as its editors may have changed, so its page draws again.
    edits: u64,
    /// Its editors' text as the script sees it.
    texts: Rc<RefCell<Texts>>,
}

/// The text of a plugin's editors as its script reads and sets it. The app's [`rune::TextEdit`]s
/// are the truth while the user types (copied in here on each change); `set` lists the ones the
/// script replaced, which the app copies out at the next poll.
#[derive(Default)]
pub struct Texts {
    pub texts: Vec<String>,
    pub set: Vec<usize>,
}

/// The select a plugin's page has open: drawn by the app outside the page's memoized render.
#[derive(Clone)]
pub struct OpenSelect {
    /// The page it's on.
    pub page: &'static str,
    pub key: String,
    pub label: String,
    /// `(value, label)`.
    pub options: Vec<(String, String)>,
    pub current: String,
    pub on_change: Option<rune_psychoscript::Press>,
}

/// Whether a plugin may run, as far as the user's approval goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approval {
    /// Built in, or loaded with `--plugin-dir`: the user chose it already.
    NotNeeded,
    Approved,
    /// Installed and never approved.
    New,
    /// Approved once, but its code changed since.
    Changed,
}

impl Approval {
    pub fn waiting(self) -> bool {
        matches!(self, Approval::New | Approval::Changed)
    }
}

impl Loaded {
    pub fn id(&self) -> &str {
        &self.plugin.manifest.id
    }

    /// The running VM, whose contributions count.
    fn vm(&self) -> Option<u64> {
        if self.life != Life::Running {
            return None;
        }
        self.script.as_ref().and_then(Script::vm_id)
    }

    /// Installed plugins run only with the user's approval of this exact code (by digest).
    pub fn approval(&self, approved: &BTreeMap<String, String>) -> Approval {
        if self.plugin.tier != Tier::User {
            return Approval::NotNeeded;
        }
        match approved.get(self.id()) {
            Some(digest) if *digest == self.plugin.digest => Approval::Approved,
            Some(_) => Approval::Changed,
            None => Approval::New,
        }
    }

    /// A value the plugin saved.
    pub fn store_value(&self, key: &str) -> Option<serde_json::Value> {
        self.store.borrow().get(key)
    }

    /// Its editors, as its fields draw them.
    pub fn editors(&self) -> &[rune::TextEdit] {
        &self.editors
    }

    /// How many times its editors may have changed.
    pub fn edits(&self) -> u64 {
        self.edits
    }

    /// Makes the app's editors match what the script created and set.
    fn sync_editors(&mut self) {
        let mut texts = self.texts.borrow_mut();
        if !texts.set.is_empty() || texts.texts.len() != self.editors.len() {
            self.edits += 1;
        }
        for i in std::mem::take(&mut texts.set) {
            if let (Some(edit), Some(text)) = (self.editors.get_mut(i), texts.texts.get(i)) {
                edit.replace_text(text.clone());
            }
        }
        for text in texts.texts.iter().skip(self.editors.len()) {
            self.editors.push(rune::TextEdit::new(text.clone()));
        }
    }
}

/// Every plugin the app found.
#[derive(Default)]
pub struct Plugins {
    /// The app's id and name (`AppDef`), for log lines, the watcher's thread and messages.
    app_id: &'static str,
    app_name: &'static str,
    list: Vec<Loaded>,
    /// Where plugins' saved values go; `None` keeps them in memory.
    store_dir: Option<PathBuf>,
    requests: Rc<RefCell<Vec<Request>>>,
    /// Plugin folders that failed to load: the folder, and why.
    pub errors: Vec<(String, String)>,
    /// Where the user installs plugins, shown on the Plugins page.
    pub user_dir: Option<PathBuf>,
    /// The folders plugin folders are found in, and the tier of what's found there.
    pub(crate) roots: Vec<(Tier, PathBuf)>,
    /// A plugin page's open select, and which plugin's.
    /// The plugin and VM it was opened under, and the select.
    open_select: Option<(String, Option<u64>, OpenSelect)>,
    /// What a field edits once its plugin is gone.
    scratch: rune::TextEdit,
    /// Plugins whose folders changed, as the watcher reports them.
    hot: hot::Channel,
    watch: Option<hot::Watch>,
    /// The field that last handed Escape to its plugin: the next Escape there is the app's.
    pub(crate) escaped: Option<(String, usize)>,
    /// Where `ctx.ListWindows()` reads the system's windows.
    pub lister: windows::Lister,
}

/// Every plugin for this launch: the ones built into `def`'s app, then folders in `<config>/plugins` and
/// `dev_dir` (`--plugin-dir`), each replacing a lower tier's plugin with its id. Their saved
/// values live in `<config>/plugin-data`.
pub fn load(def: &'static crate::AppDef, config_dir: Option<&Path>, dev_dir: Option<PathBuf>) -> Plugins {
    let user_dir = config_dir.map(|c| c.join("plugins"));
    let mut roots = Vec::new();
    roots.extend(user_dir.clone().map(|d| (Tier::User, d)));
    roots.extend(dev_dir.map(|d| (Tier::Dev, d)));
    let found = orcflow_plugin::discover_with((def.bundled)(), &roots);
    let mut plugins = Plugins::new(def, found.plugins, config_dir.map(|c| c.join("plugin-data")));
    plugins.errors = found.errors.into_iter().map(|(dir, e)| (dir.display().to_string(), e.to_string())).collect();
    plugins.user_dir = user_dir;
    plugins.roots = roots;
    plugins
}

/// `--plugin-dir PATH` from the command line.
pub fn dev_dir_arg(args: impl IntoIterator<Item = String>) -> Option<PathBuf> {
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--plugin-dir" {
            return args.next().map(PathBuf::from);
        }
        if let Some(path) = arg.strip_prefix("--plugin-dir=") {
            return Some(PathBuf::from(path));
        }
    }
    None
}

impl Plugins {
    /// `def`'s app's `plugins`, each to start on the next poll, saving values under `store_dir`.
    pub fn new(def: &'static crate::AppDef, plugins: Vec<Plugin>, store_dir: Option<PathBuf>) -> Self {
        let list = plugins.into_iter().map(|plugin| Loaded::new(plugin, store_dir.as_deref())).collect();
        Self { app_id: def.id(), app_name: def.name(), list, store_dir, requests: Rc::default(), ..Self::default() }
    }

    /// Acts on plugin folder `dir` having changed, appeared, or gone (see [`hot`]). A plugin's
    /// own folder reloads, or, once nothing is left at its path, drops the plugin. Any other
    /// folder directly in a plugins folder loads as at launch; one that doesn't read, or whose
    /// id is taken, is listed with why until it does.
    pub fn folder_changed(&mut self, dir: &Path) {
        // Nothing at all: a link left in its place is a folder that no longer reads.
        let gone = dir.symlink_metadata().is_err();
        if let Some(i) = self.list.iter().position(|p| p.plugin.dir.as_deref() == Some(dir)) {
            if gone {
                self.remove(i);
            } else {
                let id = self.list[i].id().to_owned();
                self.refresh(&id);
            }
            return;
        }
        let Some(tier) = self.roots.iter().find(|(_, root)| dir.parent() == Some(root.as_path())).map(|(tier, _)| *tier) else { return };
        let key = dir.display().to_string();
        self.errors.retain(|(d, _)| *d != key);
        // A link is no plugin folder, as at launch.
        if gone || dir.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()) {
            return;
        }
        match orcflow_plugin::read_dir(dir, tier) {
            Ok(plugin) if self.get(&plugin.manifest.id).is_some() => {
                let why = format!("a plugin with id \"{}\" is already loaded; restart {} to load this one instead", plugin.manifest.id, self.app_name);
                self.errors.push((key, why));
            }
            Ok(plugin) => self.list.push(Loaded::new(plugin, self.store_dir.as_deref())),
            Err(e) => self.errors.push((key, e.to_string())),
        }
    }

    /// Stops plugin `i`, saves its values, and drops it, with anything of it the app holds.
    fn remove(&mut self, i: usize) {
        let mut p = self.list.remove(i);
        p.shut_down(Typed::Drop);
        if let Some(dir) = &self.store_dir
            && let Err(e) = p.store.borrow_mut().flush(dir, p.id())
        {
            crate::log::error(format_args!("{}: couldn't save plugin {}'s data: {e}", self.app_id, p.id()));
        }
        if self.open_select.as_ref().is_some_and(|(id, _, _)| id == p.id()) {
            self.open_select = None;
        }
        if self.escaped.as_ref().is_some_and(|(id, _)| id == p.id()) {
            self.escaped = None;
        }
    }

    /// Editor `i` of plugin `plugin`, for its field to edit; a scratch one once it's gone.
    pub fn editor_mut(&mut self, plugin: &str, i: usize) -> &mut rune::TextEdit {
        match self.list.iter_mut().find(|p| p.id() == plugin).filter(|p| i < p.editors.len()) {
            Some(p) => {
                p.edits += 1;
                &mut p.editors[i]
            }
            None => {
                // Nothing typed into a field whose plugin is gone is kept.
                self.scratch = rune::TextEdit::default();
                &mut self.scratch
            }
        }
    }

    /// Copies what the user typed into editor `i` of `plugin` to where its script reads it.
    /// Returns the text.
    pub fn editor_changed(&mut self, plugin: &str, i: usize) -> Option<String> {
        let p = self.list.iter_mut().find(|p| p.id() == plugin)?;
        let edit = p.editors.get_mut(i)?;
        // The app holds a field to its limit, whatever the field's own does.
        if let Some((at, _)) = edit.text.char_indices().nth(MAX_FIELD) {
            let kept = edit.text[..at].to_owned();
            edit.replace_text(kept);
        }
        let text = edit.text.clone();
        let mut texts = p.texts.borrow_mut();
        *texts.texts.get_mut(i)? = text.clone();
        // The user typed after a SetText not yet shown: what they typed wins.
        texts.set.retain(|&j| j != i);
        Some(text)
    }

    /// The open select of a plugin page, if any: one opened under a VM that has since stopped
    /// (a reload) holds that VM's `onChange`, and counts as closed.
    pub fn open_select(&self) -> Option<&OpenSelect> {
        let (plugin, vm, select) = self.open_select.as_ref()?;
        (self.get(plugin).and_then(Loaded::vm) == *vm).then_some(select)
    }

    /// Opens `select` of plugin `plugin`, or closes it if it's the one open.
    pub fn toggle_select(&mut self, plugin: &str, select: OpenSelect) {
        let same = self.open_select().is_some_and(|o| o.page == select.page && o.key == select.key);
        let vm = self.get(plugin).and_then(Loaded::vm);
        self.open_select = (!same).then(|| (plugin.to_owned(), vm, select));
    }

    pub fn close_select(&mut self) {
        self.open_select = None;
    }

    pub fn iter(&self) -> impl Iterator<Item = &Loaded> {
        self.list.iter()
    }

    pub fn get(&self, id: &str) -> Option<&Loaded> {
        self.list.iter().find(|p| p.id() == id)
    }

    fn get_mut(&mut self, id: &str) -> Option<&mut Loaded> {
        self.list.iter_mut().find(|p| p.id() == id)
    }

    /// Restarts plugin `id` on the next poll, with its folder's files as they are now. If the
    /// folder no longer reads, it keeps running as it is and says why.
    pub fn reload(&mut self, id: &str) {
        let app = self.app_name;
        if let Some(p) = self.get_mut(id)
            && p.read_again(app).is_some()
        {
            p.queued.push(Event::Reload);
        }
    }

    /// Reads plugin `id`'s folder again, and restarts it if its code changed.
    pub fn refresh(&mut self, id: &str) {
        let app = self.app_name;
        if let Some(p) = self.get_mut(id)
            && p.read_again(app) == Some(true)
        {
            p.queued.push(Event::Reload);
        }
    }

    /// Where to report a plugin whose folder changed.
    pub fn hot(&self) -> hot::Sender {
        self.hot.sender()
    }

    /// Starts checking the plugins folders for plugin folders that change, appear, or go (see
    /// [`hot`]).
    pub fn watch(&mut self, waker: rune::Waker) {
        let roots: Vec<PathBuf> = self.roots.iter().map(|(_, root)| root.clone()).collect();
        if !roots.is_empty() {
            self.watch = Some(hot::watch(self.app_id, roots, hot::INTERVAL, self.hot.sender(), waker));
        }
    }

    /// Plugins' commands, as the app lists them.
    pub fn commands(&self) -> Vec<Cmd> {
        self.list
            .iter()
            .flat_map(|p| {
                let m = &p.plugin.manifest;
                p.contribs
                    .borrow()
                    .commands_of(p.vm())
                    .map(|c| Cmd {
                        id: c.id,
                        title: c.title.clone(),
                        default: c.keybind.clone(),
                        hidden: false,
                        enabled: true,
                        plugin: Some((m.id.clone(), m.name.clone())),
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// Running plugins' settings pages: id and title, in plugin order.
    pub fn pages(&self) -> Vec<(&'static str, String)> {
        self.list
            .iter()
            .flat_map(|p| p.contribs.borrow().pages_of(p.vm()).filter(|pg| pg.host.is_none()).map(|pg| (pg.id, pg.title.clone())).collect::<Vec<_>>())
            .collect()
    }

    /// The plugins' sections of the app's page `host` (`general`...), in order.
    pub fn sections(&self, host: &str) -> Vec<&'static str> {
        self.list
            .iter()
            .flat_map(|p| p.contribs.borrow().pages_of(p.vm()).filter(|pg| pg.host == Some(host)).map(|pg| pg.id).collect::<Vec<_>>())
            .collect()
    }

    /// Every plugin section, for settings search: `(id, host page, title, description)`.
    pub fn all_sections(&self) -> Vec<(&'static str, &'static str, String, String)> {
        self.list
            .iter()
            .flat_map(|p| {
                let contribs = p.contribs.borrow();
                contribs.pages_of(p.vm()).filter_map(|pg| Some((pg.id, pg.host?, pg.title.clone(), pg.description.clone()))).collect::<Vec<_>>()
            })
            .collect()
    }

    /// Whether a running plugin has settings page or section `id`.
    pub fn has_page(&self, id: &str) -> bool {
        self.list.iter().any(|p| p.contribs.borrow().pages_of(p.vm()).any(|pg| pg.id == id))
    }

    /// Writes every plugin's changed values.
    pub fn flush(&mut self) {
        let Some(dir) = self.store_dir.clone() else { return };
        for p in &self.list {
            let id = p.plugin.manifest.id.clone();
            if let Err(e) = p.store.borrow_mut().flush(&dir, &id) {
                crate::log::error(format_args!("{}: couldn't save plugin {id}'s data: {e}", self.app_id));
            }
        }
    }

    /// Steps each plugin's queued events and timers, and runs its due tasks. A plugin the user
    /// turned off is turned off before anything else runs; one waiting for approval keeps its
    /// events until it gets it. Returns whether anything changed.
    fn step(&mut self, settings: &orcflow_settings::Settings, now: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        let mut dirs = self.hot.take();
        // Gone folders first: a renamed folder's plugin leaves before its new name loads, or
        // the new name would find its id taken.
        dirs.sort_by_key(|dir| dir.symlink_metadata().is_ok());
        for dir in dirs {
            self.folder_changed(&dir);
            changed = true;
        }
        let (requests, lister) = (self.requests.clone(), self.lister);
        for p in &mut self.list {
            let off = settings.plugins_disabled.contains(p.id());
            if !off && p.approval(&settings.plugins_trusted).waiting() {
                if p.script.is_some() {
                    // Approval withdrawn while it ran: stop it, and start once approved again.
                    p.shut_down(Typed::Drop);
                    p.life = Life::Stopped;
                    p.queued = vec![Event::Start];
                    changed = true;
                }
                continue;
            }
            let mut events = std::mem::take(&mut p.queued);
            if off && p.life != Life::Disabled {
                // Whatever was queued (the first Start among it) never runs.
                events = vec![Event::Disable];
                p.retry_at = None;
            } else if !off && p.life == Life::Disabled {
                events.push(Event::Enable);
            }
            if p.retry_at.is_some_and(|at| at <= now) {
                p.retry_at = None;
                events.push(Event::Retry);
            }
            if let Some(at) = p.retry_at {
                crate::tick::wake_in(tx, now, at);
            }
            while !events.is_empty() {
                changed = true;
                for event in std::mem::take(&mut events) {
                    for effect in p.life.step(event) {
                        match effect {
                            // A reload is the same plugin carrying on: what the user typed stays.
                            Effect::Shutdown => p.shut_down(if event == Event::Reload { Typed::Keep } else { Typed::Drop }),
                            Effect::Boot => events.push(p.boot(&requests, lister)),
                            Effect::RetryLater => {
                                p.retry_at = Some(now + RETRY_SECS);
                                crate::tick::wake_in(tx, now, now + RETRY_SECS);
                            }
                        }
                    }
                }
            }
            p.meter.borrow_mut().now = now;
            if let Some(script) = &p.script {
                changed |= Meter::timed(&p.meter, || script.poll(now, tx));
            }
            p.contribs.borrow_mut().keep(p.vm());
            p.sync_editors();
            if (std::mem::take(&mut p.meter.borrow_mut().over) || p.timed_out()) && p.life == Life::Running {
                p.overran();
                changed = true;
            }
        }
        changed
    }
}

impl Loaded {
    /// `plugin`, to start on the next poll, its values kept under `store_dir`.
    fn new(plugin: Plugin, store_dir: Option<&Path>) -> Self {
        let store = PluginStore::open(store_dir, &plugin.manifest.id);
        Self {
            plugin,
            life: Life::Stopped,
            error: None,
            reload_error: None,
            script: None,
            contribs: Rc::default(),
            store: Rc::new(RefCell::new(store)),
            retry_at: None,
            queued: vec![Event::Start],
            meter: Rc::default(),
            last_error: Rc::default(),
            editors: Vec::new(),
            edits: 0,
            texts: Rc::default(),
        }
    }

    /// Reads its folder again (one built in has none). Its files are replaced only by a plugin
    /// that reads and keeps its id; otherwise it keeps what it has and says why in
    /// `reload_error`, until a read succeeds.
    /// Returns whether its files changed, `None` if they couldn't be read. An installed plugin
    /// whose files changed needs approval again, since approval is of its digest. `app` is the
    /// app's name, for the message when it can't.
    fn read_again(&mut self, app: &str) -> Option<bool> {
        let Some(dir) = self.plugin.dir.clone() else { return Some(false) };
        let read = orcflow_plugin::read_dir(&dir, self.plugin.tier);
        self.reload_error = None;
        match read {
            Ok(next) if next.manifest.id != self.plugin.manifest.id => {
                self.reload_error = Some(format!("Couldn't reload: its id changed to \"{}\"; restart {app} to load it.", next.manifest.id));
                None
            }
            Ok(next) if next.digest == self.plugin.digest => Some(false),
            Ok(next) => {
                self.plugin = next;
                Some(true)
            }
            Err(e) => {
                self.reload_error = Some(format!("Couldn't reload: {e}"));
                None
            }
        }
    }

    /// Starts a fresh VM; `Booted` or `Failed` for the life machine.
    fn boot(&mut self, requests: &Rc<RefCell<Vec<Request>>>, lister: windows::Lister) -> Event {
        // Whatever stopped the last VM dropped its typing already, unless it was a reload.
        self.shut_down(Typed::Keep);
        // A fresh VM isn't charged for the last one's time.
        {
            let mut meter = self.meter.borrow_mut();
            meter.budget = Budget::default();
            meter.over = false;
        }
        *self.last_error.borrow_mut() = None;
        let m = &self.plugin.manifest;
        let mut sources = Sources::new().folder(m.id.clone()).entry(&m.entry);
        for (path, text) in self.plugin.files.iter().filter(|(p, _)| orcflow_plugin::is_script(p)) {
            sources.insert(path, text.as_str());
        }
        let bindings = ctx::Bindings {
            plugin: m.id.clone(),
            contribs: self.contribs.clone(),
            store: self.store.clone(),
            requests: requests.clone(),
            texts: self.texts.clone(),
            windows: m.has(orcflow_plugin::Permission::Windows).then_some(lister),
        };
        let (meter, read_meter) = (self.meter.clone(), self.meter.clone());
        let options = surface::options(ScriptOptions::new())
            .time_limit(VM_TIME_LIMIT)
            .memory_limit(VM_MEMORY_LIMIT)
            .setup(ctx::setup)
            .start(move |ctx, module, vm| bindings.activate(ctx, module, vm))
            // A press on one of its pages is charged; what it asked for is carried out by the
            // poll later in the same frame.
            .around(move |_state, tx, run| Meter::timed(&meter, || run(tx)))
            // List rows and their keys, built as the page lays out.
            .around_read(move |_state, run| Meter::timed(&read_meter, run))
            .on_log(log_writer(m.id.clone(), self.last_error.clone()));
        let script = Script::with_options(&m.id, sources, options);
        match script.error() {
            Some(err) => {
                self.error = Some(err.message.clone());
                self.contribs.borrow_mut().clear();
                Event::Failed
            }
            None => {
                self.error = None;
                self.script = Some(script);
                Event::Booted
            }
        }
    }

    /// Whether its VM was ended by the engine's own limits (one entry ran too long, or the heap
    /// grew too big): a VM that ran into one runs nothing more, so the plugin is stopped as if
    /// it went over its [`Budget`].
    fn timed_out(&self) -> bool {
        self.script.as_ref().and_then(|s| s.with_session(|s| s.is_fatal())) == Some(true)
    }

    /// Stops a plugin that went over its [`Budget`], or whose VM the engine ended, saying which.
    fn overran(&mut self) {
        let message = if self.timed_out() { stopped_by_engine_message(self.last_error.borrow().as_deref()) } else { overran_message() };
        for effect in self.life.step(Event::Overran) {
            if effect == Effect::Shutdown {
                self.shut_down(Typed::Drop);
            }
        }
        crate::log::warn(format_args!("plugin {}: {message}", self.id()));
        self.error = Some(message);
    }

    /// Ends its VM and its contributions; its editors' text goes or stays as `typed` says.
    fn shut_down(&mut self, typed: Typed) {
        self.contribs.borrow_mut().clear();
        self.script = None;
        match typed {
            Typed::Drop => {
                *self.texts.borrow_mut() = Texts::default();
                self.editors.clear();
            }
            // The next VM's `CreateEditor` n finds editor n as the user left it.
            Typed::Keep => self.texts.borrow_mut().set.clear(),
        }
    }
}

/// What a stopping plugin does with the text in its editors.
#[derive(Clone, Copy)]
enum Typed {
    /// Turned off, stopped, removed: the next start makes its editors afresh.
    Drop,
    /// Reloaded: the next start finds them as the user left them.
    Keep,
}

/// Runs plugin command `id` as a task in its VM.
pub fn run_command(s: &mut App, id: &str, tx: &mut Tx) -> bool {
    let ran = s.plugins.list.iter_mut().find_map(|p| {
        let run = p.contribs.borrow().commands_of(p.vm()).find(|c| c.id == id).map(|c| c.run.clone())?;
        let script = p.script.as_ref()?;
        let ran = Meter::timed(&p.meter, || script.spawn_fn(&run, &[], Some(&mut *tx)));
        if std::mem::take(&mut p.meter.borrow_mut().over) || p.timed_out() {
            p.overran();
        }
        Some(ran)
    });
    let Some(ran) = ran else { return false };
    if let Err(e) = ran {
        crate::log::error(format_args!("plugin command {id}: {}", e.message));
    }
    drain(s);
    true
}

/// Carries out what scripts asked for.
pub fn drain(s: &mut App) -> bool {
    let requests = std::mem::take(&mut *s.plugins.requests.borrow_mut());
    let any = !requests.is_empty();
    for p in &mut s.plugins.list {
        p.sync_editors();
    }
    for request in requests {
        match request {
            Request::Toast(notice) => {
                toast::show(s, notice);
            }
        }
    }
    any
}

impl App {
    /// The test app with these plugins (and nothing from disk), saving their values under
    /// `store_dir`. Another app's: `App { plugins: Plugins::new(def, …), ..App::new(def) }`.
    #[cfg(any(test, feature = "testing"))]
    pub fn with_plugins(plugins: Vec<Plugin>, store_dir: Option<PathBuf>) -> Self {
        Self { plugins: Plugins::new(&crate::testing::TEST_DEF, plugins, store_dir), ..Self::default() }
    }
}

pub struct PluginsFeature;

impl Feature<App> for PluginsFeature {
    fn id(&self) -> &'static str {
        "plugins"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.schedule(stage::INGEST, "plugins.poll", |s: &mut App, now: f64, tx: &mut Tx| {
            let stepped = s.plugins.step(&s.settings, now, tx);
            let left = surface::leave_missing_page(s);
            drain(s) || stepped || left
        });
        b.schedule(stage::PERSIST, "plugins.save", |s: &mut App, _: f64, _: &mut Tx| {
            s.plugins.flush();
            false
        });
        b.add_close("plugins.flush", |s: &mut App| s.plugins.flush());
        b.add_setup("plugins.watch", |s: &mut App, waker| s.plugins.watch(waker));
    }
}

#[cfg(test)]
mod hot_tests;
#[cfg(test)]
mod page_tests;
#[cfg(test)]
mod surface_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod windows_tests;
