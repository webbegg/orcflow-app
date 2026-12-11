//! Toasts: short notices stacked where `settings.toast_spot` puts them (the bottom-trailing corner
//! by default) that expire after `settings.toast_secs` (`0`: once closed). Each slides and fades
//! in, closes from its cross, and waits while the pointer is on the stack: a pause pushes every
//! deadline back by as long as it lasted. Every toast also goes into a history, newest first,
//! that Settings › Notifications lists.
//!
//! A [`Notice`] may have a [`Kind`], which leads the card with its icon (an error also stays
//! until closed), and an [`Action`]: a button that runs a command and closes the toast. Each
//! card is the library's [`ToastCard`]; the stack, its timers and its history stay here.
//!
//! With no window of the app open (a tray app, its window closed) a toast has nowhere to show,
//! so it also goes to the system's notifications ([`route`]): its title and body, without its
//! action. Never in a headless run or a test. Where the system takes none from this app (a
//! macOS run outside a `.app`; Windows, which needs a registered identity the repo doesn't make)
//! nothing posts; the history has it either way.

use rune::{Cx, El, Tx, col};
use sleipnir_kernel::Slot;
use sleipnir_settings::Corner;
use sleipnir_ui::feedback::ToastCard;
use sleipnir_ui::foundations::{SPACE, Theme, Tone};
use sleipnir_ui::palette::pal;

use crate::{App, AppDef};

pub const ID: &str = "toasts";
/// How long a toast stays by default.
pub const TOAST_SECS: f64 = sleipnir_settings::TOAST_SECS as f64;
const MAX: usize = 3;
/// How many past toasts the history keeps.
const HISTORY: usize = 50;

/// What a toast is about, which picks its icon and colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// No icon.
    #[default]
    Plain,
    Info,
    Success,
    Warning,
    /// Stays until closed.
    Error,
}

impl Kind {
    /// Reads a plugin's `kind`: `info`, `success`, `warning`, or `error`.
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "info" => Self::Info,
            "success" => Self::Success,
            "warning" => Self::Warning,
            "error" => Self::Error,
            _ => return None,
        })
    }

    /// The tone its card is drawn in, which picks its icon and ink
    /// ([`sleipnir_ui::feedback::toast_icon`]): a plain toast is neutral, with no icon.
    pub fn tone(self) -> Tone {
        match self {
            Self::Plain => Tone::Neutral,
            Self::Info => Tone::Info,
            Self::Success => Tone::Success,
            Self::Warning => Tone::Warning,
            Self::Error => Tone::Danger,
        }
    }
}

/// A toast's button: runs command `command`, then closes the toast.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub label: String,
    pub command: String,
    /// A plugin's toast: runs plugin commands only, never the app's, whatever the id says.
    pub plugins_only: bool,
}

/// What a toast says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notice {
    pub kind: Kind,
    pub title: String,
    pub body: String,
    pub action: Option<Action>,
    /// The id of the plugin that asked for it; none for the app's own.
    pub plugin: Option<String>,
}

impl Notice {
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), ..Self::default() }
    }

    #[must_use]
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = body.into();
        self
    }

    #[must_use]
    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    #[must_use]
    pub fn action(mut self, label: impl Into<String>, command: impl Into<String>) -> Self {
        self.action = Some(Action { label: label.into(), command: command.into(), plugins_only: false });
        self
    }

    /// Asked for by plugin `id`: the system's notification says whose it is
    /// ([`system_notification`]).
    #[must_use]
    pub fn plugin(mut self, id: impl Into<String>) -> Self {
        self.plugin = Some(id.into());
        self
    }

    /// The action a plugin asked for: it can't reach the app's commands.
    #[must_use]
    pub fn plugin_action(mut self, label: impl Into<String>, command: impl Into<String>) -> Self {
        self.action = Some(Action { label: label.into(), command: command.into(), plugins_only: true });
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub notice: Notice,
    /// The clock time it expires at; `None` until the next poll stamps it.
    pub until: Option<f64>,
}

/// A toast as the history keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct Past {
    pub id: u64,
    pub kind: Kind,
    pub title: String,
    pub body: String,
}

#[derive(Default)]
pub struct Toasts {
    pub items: Vec<Toast>,
    /// Every toast shown, newest first, at most [`HISTORY`].
    history: Vec<Past>,
    next_id: u64,
    /// When the pointer came onto the stack, while it is there.
    held_since: Option<f64>,
}

pub static TOASTS: Slot<Toasts> = Slot::new();

/// Shows a toast with a title.
pub fn say(s: &mut App, title: impl Into<String>) {
    notify(s, title, String::new());
}

/// Shows a toast with a title and a body.
pub fn notify(s: &mut App, title: impl Into<String>, body: impl Into<String>) {
    show(s, Notice::new(title).body(body));
}

/// Where a toast shows besides the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// On the app's window (none open: nowhere, as a headless run draws it).
    Window,
    /// In the system's notifications too: no window of the app is open.
    System,
}

/// Where a toast shows with `open_windows` of the app's windows open, in a `headless` run or
/// not: the system's notifications only while none is, and never headless.
pub fn route(open_windows: usize, headless: bool) -> Route {
    if open_windows == 0 && !headless { Route::System } else { Route::Window }
}

/// The system notification for toast `id` of app `app_id` in run `run` ([`run_token`]): an id of
/// its own, so neither a later toast nor a later run's (toast ids start over) replaces it, its
/// title and its body. A plugin's says whose it is, `<plugin>: <title>`, by the plugin's
/// `name` (its id when none is known): the system shows it as the app's.
pub fn system_notification(app_id: &str, run: &str, id: u64, n: &Notice, plugin_name: Option<&str>) -> rune_notify::Notification {
    let title = match plugin_name.or(n.plugin.as_deref()) {
        Some(from) => format!("{from}: {}", n.title),
        None => n.title.clone(),
    };
    rune_notify::Notification::new(format!("{app_id}-{run}-{id}"), title).body(n.body.clone())
}

/// How long a plugin's label on a system notification may be, in characters.
pub const PLUGIN_LABEL_MAX: usize = 32;

/// What a plugin's post is labelled with: its manifest `name` on one line, cut to
/// [`PLUGIN_LABEL_MAX`], or its `id` when the name is empty or would pass for the app's own
/// (`app_name`, or one starting with it).
pub fn plugin_label(app_name: &str, id: &str, name: &str) -> String {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let passes = name.to_lowercase().starts_with(&app_name.trim().to_lowercase());
    let label = if name.is_empty() || passes { id.to_owned() } else { name };
    if label.chars().count() <= PLUGIN_LABEL_MAX {
        return label;
    }
    label.chars().take(PLUGIN_LABEL_MAX - 1).chain(std::iter::once('…')).collect()
}

/// Who the app's notifications come from: its id and name (Linux shows the name as the sender).
pub fn identity(def: &AppDef) -> rune_notify::Identity {
    rune_notify::Identity::new(def.id(), def.name())
}

/// This run's part of a notification's id: when it started, in milliseconds, in hex.
pub fn run_token() -> &'static str {
    static TOKEN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TOKEN.get_or_init(|| {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        format!("{:x}", since.as_millis())
    })
}

/// How many posts wait for the system at most: a burst of toasts (a plugin's loop) drops the
/// rest rather than queueing without end. Each toast is in the history either way.
pub const POST_QUEUE: usize = 16;

type Posts = std::sync::mpsc::SyncSender<rune_notify::Notification>;

/// A queue of posts, [`POST_QUEUE`] long.
pub fn post_queue() -> (Posts, std::sync::mpsc::Receiver<rune_notify::Notification>) {
    std::sync::mpsc::sync_channel(POST_QUEUE)
}

/// What became of a post handed to the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Queued {
    Taken,
    /// Dropped: [`POST_QUEUE`] posts already wait.
    Full,
    /// Dropped: the notifications thread is gone.
    Gone,
}

/// Queues `n` on `posts`.
pub fn enqueue(posts: &Posts, n: rune_notify::Notification) -> Queued {
    match posts.try_send(n) {
        Ok(()) => Queued::Taken,
        Err(std::sync::mpsc::TrySendError::Full(_)) => Queued::Full,
        Err(std::sync::mpsc::TrySendError::Disconnected(_)) => Queued::Gone,
    }
}

/// The causes of dropped posts already logged: each is said once, as a burst would say it for
/// every toast.
#[derive(Debug, Default)]
pub struct Drops {
    full: bool,
    gone: bool,
}

impl Drops {
    /// What to log about `queued`, the first time its cause comes up.
    pub fn note(&mut self, queued: Queued) -> Option<&'static str> {
        let (said, why) = match queued {
            Queued::Taken => return None,
            Queued::Full => (&mut self.full, "notification: dropped a post: the queue is full (a burst of toasts); each stays in the app's history"),
            Queued::Gone => (&mut self.gone, "notification: dropped a post: the notifications thread is gone; each toast stays in the app's history"),
        };
        (!std::mem::replace(said, true)).then_some(why)
    }
}

/// How one post went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Posted {
    Shown,
    /// The system took none ([`rune_notify::post`] said no).
    Refused,
    /// It panicked, with this message; caught, so the thread goes on.
    Panicked(String),
}

/// Runs one `post`, catching a panic so the notifications thread outlives it.
pub fn post_caught(post: impl FnOnce() -> bool) -> Posted {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(post)) {
        Ok(true) => Posted::Shown,
        Ok(false) => Posted::Refused,
        Err(payload) => Posted::Panicked(
            payload
                .downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "a panic".into()),
        ),
    }
}

/// Whether a post reaches the system's notifications: not in a test or with the `testing`
/// feature (apps' tests), which keep it for `take_posted`.
pub const fn reaches_system() -> bool {
    !cfg!(any(test, feature = "testing"))
}

#[cfg(any(test, feature = "testing"))]
thread_local! {
    static POSTED: std::cell::RefCell<Vec<rune_notify::Notification>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What this thread's toasts posted since the last call, in a test (where nothing reaches the
/// system).
#[cfg(any(test, feature = "testing"))]
pub fn take_posted() -> Vec<rune_notify::Notification> {
    POSTED.with(|p| std::mem::take(&mut *p.borrow_mut()))
}

/// Posts `n`: in a test, to `take_posted`.
#[cfg(any(test, feature = "testing"))]
fn post(n: rune_notify::Notification, _: impl FnOnce() -> rune_notify::Identity) {
    POSTED.with(|p| p.borrow_mut().push(n));
}

/// Posts `n` on the app's one notifications thread, off the UI thread (Linux's first post
/// connects to the session bus, which can take seconds), through a queue [`POST_QUEUE`] long.
/// The first call gives the process the app's `identity` on Linux, where the server names the
/// sender from it (elsewhere it would write the registry, or does nothing).
#[cfg(not(any(test, feature = "testing")))]
fn post(n: rune_notify::Notification, identity: impl FnOnce() -> rune_notify::Identity) {
    static POSTS: std::sync::OnceLock<Option<Posts>> = std::sync::OnceLock::new();
    static DROPS: std::sync::Mutex<Drops> = std::sync::Mutex::new(Drops { full: false, gone: false });
    let posts = POSTS.get_or_init(|| {
        // `cfg!`, not `#[cfg]`: the branch type-checks on every OS a build runs on.
        if cfg!(target_os = "linux")
            && let Err(e) = rune_notify::register(&identity())
        {
            crate::log::warn(format_args!("notification: no identity: {e}"));
        }
        let (posts, queued) = post_queue();
        let thread = std::thread::Builder::new().name("notifications".into()).spawn(move || {
            // Said once: a run the system takes none from would say it for every toast.
            let (mut said, mut panicked) = (false, false);
            for n in queued {
                let posted = post_caught(|| rune_notify::post(&n));
                if let Posted::Panicked(why) = &posted
                    && !std::mem::replace(&mut panicked, true)
                {
                    crate::log::warn(format_args!("notification: posting panicked ({why}); carrying on"));
                }
                if posted == Posted::Refused && !std::mem::replace(&mut said, true) {
                    let why = if cfg!(target_os = "macos") {
                        "a run outside a .app bundle"
                    } else if cfg!(target_os = "windows") {
                        "no registered notification identity"
                    } else {
                        "no notification server on the session bus"
                    };
                    crate::log::warn(format_args!("notification: the system takes none from this app ({why})"));
                }
            }
        });
        thread.inspect_err(|e| crate::log::warn(format_args!("notification: no thread to post from: {e}"))).ok().map(|_| posts)
    });
    let queued = posts.as_ref().map_or(Queued::Gone, |posts| enqueue(posts, n));
    if let Some(why) = DROPS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).note(queued) {
        crate::log::warn(why);
    }
}

/// Shows `notice`; returns its toast's id. Also posts it to the system's notifications while no
/// window of the app is open, in an app [`run`](crate::run) with a window
/// ([`App::system_notices`]).
pub fn show(s: &mut App, notice: Notice) -> u64 {
    let route = route(crate::dock::open_windows(s), !s.system_notices);
    let def = s.def;
    let app_id = def.id();
    let plugin_name =
        notice.plugin.as_deref().map(|id| plugin_label(def.name(), id, s.plugins.get(id).map_or("", |p| p.plugin.manifest.name.as_str())));
    let t = s.kernel.slots.get_mut(&TOASTS);
    let id = t.next_id;
    t.next_id += 1;
    t.history.insert(0, Past { id, kind: notice.kind, title: notice.title.clone(), body: notice.body.clone() });
    t.history.truncate(HISTORY);
    if route == Route::System {
        post(system_notification(app_id, run_token(), id, &notice, plugin_name.as_deref()), || identity(def));
    }
    t.items.push(Toast { id, notice, until: None });
    let overflow = t.items.len().saturating_sub(MAX);
    t.items.drain(..overflow);
    id
}

/// Every toast shown, newest first.
pub fn history(s: &App) -> &[Past] {
    &s.kernel.slots.get(&TOASTS).history
}

pub fn clear_history(s: &mut App) {
    s.kernel.slots.get_mut(&TOASTS).history.clear();
}

/// Closes toast `id`.
pub fn dismiss(s: &mut App, id: u64) {
    s.kernel.slots.get_mut(&TOASTS).items.retain(|t| t.id != id);
}

/// The pointer came onto the stack or left it.
fn hold(s: &mut App, inside: bool, now: f64) {
    let t = s.kernel.slots.get_mut(&TOASTS);
    match (inside, t.held_since.take()) {
        (true, since) => t.held_since = Some(since.unwrap_or(now)),
        (false, Some(since)) => {
            for item in &mut t.items {
                item.until = item.until.map(|u| u + (now - since));
            }
        }
        (false, None) => {}
    }
}

/// React-stage system: stamps new toasts' expiry, drops the expired, and wakes for the next.
/// Nothing expires while the pointer is on the stack.
pub fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    let t = s.kernel.slots.untracked(&TOASTS);
    let held = t.held_since.is_some();
    let fresh = t.items.iter().any(|i| i.until.is_none());
    let due = !held && t.items.iter().any(|i| i.until.is_some_and(|u| u <= now));
    if !fresh && !due {
        if let Some(next) = next_due(&t.items).filter(|_| !held) {
            crate::tick::wake_in(tx, now, next);
        }
        return false;
    }
    // Set to stay until closed: a deadline that never comes, and never wakes the loop.
    let secs = match s.settings.toast_secs {
        0 => f64::INFINITY,
        n => f64::from(n),
    };
    let t = s.kernel.slots.get_mut(&TOASTS);
    for item in &mut t.items {
        let stays = item.notice.kind == Kind::Error;
        item.until.get_or_insert(if stays { f64::INFINITY } else { now + secs });
    }
    if due {
        t.items.retain(|i| i.until.is_some_and(|u| u > now));
        // A timeout is no input, but the toast still fades out rather than vanishing.
        tx.animated();
    }
    if let Some(next) = next_due(&t.items).filter(|_| !held) {
        crate::tick::wake_in(tx, now, next);
    }
    true
}

/// The soonest deadline that will come.
fn next_due(items: &[Toast]) -> Option<f64> {
    items.iter().filter_map(|i| i.until).filter(|u| u.is_finite()).reduce(f64::min)
}

/// Whether toasts show in the corner the key hint card shows in: then the hint, while it's up,
/// is drawn in their layer, nearest the edge.
pub fn shares_corner_with_hint(s: &App) -> bool {
    !s.kernel.slots.get(&TOASTS).items.is_empty() && s.settings.toast_spot == s.settings.key_hints
}

pub fn render(s: &App, cx: &mut Cx<App>) -> Vec<El> {
    let items = &s.kernel.slots.get(&TOASTS).items;
    if items.is_empty() {
        return Vec::new();
    }
    let p = pal(crate::settings::dark(s, cx));
    let t = Theme::of(p, cx);
    let spot = s.settings.toast_spot;
    // The newest sits nearest the edge, and comes in from it.
    let top = matches!(spot, Corner::TopLeft | Corner::TopRight);
    let cards: Vec<El> = if top { items.iter().rev().map(|i| card(t, i, top)).collect() } else { items.iter().map(|i| card(t, i, top)).collect() };
    let stack = col()
        .key("toast-stack")
        .role("status")
        .gap(SPACE.sm)
        .on_hover_change(|s: &mut App, inside, tx: &mut Tx| hold(s, inside, tx.clock()))
        .children(cards);
    let hint = shares_corner_with_hint(s).then(|| super::sequence::card(s, t)).flatten();
    let layer = super::floating_layer("toast-layer", spot, s.zoom());
    let layer = match hint {
        Some(hint) if top => layer.gap(SPACE.sm).child(hint).child(stack),
        Some(hint) => layer.gap(SPACE.sm).child(stack).child(hint),
        None => layer.child(stack),
    };
    vec![layer]
}

/// Runs the action's command, then closes toast `id`.
fn act(s: &mut App, id: u64, a: &Action, tx: &mut Tx) {
    let ran = if a.plugins_only { crate::plugins::run_command(s, &a.command, tx) } else { crate::commands::run(s, &a.command, tx) };
    if !ran {
        crate::log::warn(format_args!("toast action: no command {:?}", a.command));
    }
    dismiss(s, id);
}

/// A card: the library's [`ToastCard`], keyed `toast-{id}`, its action running the notice's
/// command and its cross closing it.
fn card(t: Theme, toast: &Toast, top: bool) -> El {
    let (id, n) = (toast.id, &toast.notice);
    let card = ToastCard::new(format!("toast-{id}"), n.title.clone())
        .tone(n.kind.tone())
        .body(n.body.clone())
        .from_top(top)
        .on_dismiss(move |s: &mut App, _tx: &mut Tx| dismiss(s, id));
    let card = match n.action.clone() {
        Some(a) => card.on_action(a.label.clone(), move |s: &mut App, tx: &mut Tx| act(s, id, &a, tx)),
        None => card,
    };
    card.build(t)
}
