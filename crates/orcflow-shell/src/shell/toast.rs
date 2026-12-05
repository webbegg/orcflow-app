//! Toasts: short notices stacked where `settings.toast_spot` puts them (the bottom-trailing corner
//! by default) that expire after `settings.toast_secs` (`0`: once closed). Each slides and fades
//! in, closes from its cross, and waits while the pointer is on the stack: a pause pushes every
//! deadline back by as long as it lasted. Every toast also goes into a history, newest first,
//! that Settings › Notifications lists.
//!
//! A [`Notice`] may have a [`Kind`], which leads the card with its icon (an error also stays
//! until closed), and an [`Action`]: a button that runs a command and closes the toast.
//!
//! With no window of the app open (a tray app, its window closed) a toast has nowhere to show,
//! so it also goes to the system's notifications ([`route`]): its title and body, without its
//! action. Never in a headless run or a test. Where the system takes none from this app (a
//! macOS run outside a `.app`; Windows, which needs a registered identity the repo doesn't make)
//! nothing posts; the history has it either way.

use orcflow_kernel::Slot;
use orcflow_settings::Corner;
use orcflow_ui::palette::{Elevate as _, Pal, pal};
use orcflow_ui::style::HOVER_FADE;
use orcflow_ui::widgets::DIALOG_CLOSE;
use rune::{Color, Curve, Cx, Easing, El, Icon, TextStyle, Transition, Tx, col, icon, row, text};
use rune_theme_opencode::icons as ic;

use crate::App;

pub const ID: &str = "toasts";
/// How long a toast stays by default.
pub const TOAST_SECS: f64 = orcflow_settings::TOAST_SECS as f64;
const MAX: usize = 3;
/// How many past toasts the history keeps.
const HISTORY: usize = 50;
const W: f32 = 340.0;
const TITLE: TextStyle = TextStyle::new(13.0, 530.0).lh(20.0).tracking(-0.04);
const BODY: TextStyle = TextStyle::new(13.0, 440.0).lh(20.0).tracking(-0.04);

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

    /// Its icon and that icon's colour.
    pub fn icon(self, p: &Pal) -> Option<(&'static Icon, Color)> {
        match self {
            Self::Plain => None,
            Self::Info => Some((&ic::INFO, p.icon)),
            Self::Success => Some((&ic::CIRCLE_CHECK, p.success)),
            Self::Warning => Some((&ic::WARNING, p.warning)),
            Self::Error => Some((&ic::CIRCLE_X, p.danger)),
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
/// title and its body.
pub fn system_notification(app_id: &str, run: &str, id: u64, n: &Notice) -> rune_notify::Notification {
    rune_notify::Notification::new(format!("{app_id}-{run}-{id}"), n.title.clone()).body(n.body.clone())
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

/// Queues `n` on `posts`; false when the queue is full (or its thread is gone).
pub fn enqueue(posts: &Posts, n: rune_notify::Notification) -> bool {
    posts.try_send(n).is_ok()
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
fn post(n: rune_notify::Notification) {
    POSTED.with(|p| p.borrow_mut().push(n));
}

/// Posts `n` on the app's one notifications thread, off the UI thread (Linux's first post
/// connects to the session bus, which can take seconds), through a queue [`POST_QUEUE`] long.
#[cfg(not(any(test, feature = "testing")))]
fn post(n: rune_notify::Notification) {
    static POSTS: std::sync::OnceLock<Option<Posts>> = std::sync::OnceLock::new();
    let posts = POSTS.get_or_init(|| {
        let (posts, queued) = post_queue();
        let thread = std::thread::Builder::new().name("notifications".into()).spawn(move || {
            // Said once: a run the system takes none from would say it for every toast.
            let mut said = false;
            for n in queued {
                if !rune_notify::post(&n) && !std::mem::replace(&mut said, true) {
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
    if let Some(posts) = posts {
        enqueue(posts, n);
    }
}

/// Shows `notice`; returns its toast's id. Also posts it to the system's notifications while no
/// window of the app is open, in an app [`run`](crate::run) with a window
/// ([`App::system_notices`]).
pub fn show(s: &mut App, notice: Notice) -> u64 {
    let route = route(crate::dock::open_windows(s), !s.system_notices);
    let app_id = s.def.id();
    let t = s.kernel.slots.get_mut(&TOASTS);
    let id = t.next_id;
    t.next_id += 1;
    t.history.insert(0, Past { id, kind: notice.kind, title: notice.title.clone(), body: notice.body.clone() });
    t.history.truncate(HISTORY);
    if route == Route::System {
        post(system_notification(app_id, run_token(), id, &notice));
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
    let spot = s.settings.toast_spot;
    // The newest sits nearest the edge, and comes in from it.
    let top = matches!(spot, Corner::TopLeft | Corner::TopRight);
    let cards: Vec<El> = if top { items.iter().rev().map(|t| card(p, t, top)).collect() } else { items.iter().map(|t| card(p, t, top)).collect() };
    let stack = col()
        .key("toast-stack")
        .role("status")
        .gap(8.0)
        .on_hover_change(|s: &mut App, inside, tx: &mut Tx| hold(s, inside, tx.clock()))
        .children(cards);
    let hint = shares_corner_with_hint(s).then(|| super::sequence::card(s, p)).flatten();
    let layer = super::floating_layer("toast-layer", spot, s.zoom());
    let layer = match hint {
        Some(hint) if top => layer.gap(8.0).child(hint).child(stack),
        Some(hint) => layer.gap(8.0).child(stack).child(hint),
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

/// A card: its kind's icon, the title over its body, which wraps, and its action under them;
/// the close cross at the top trailing corner.
fn card(p: &Pal, t: &Toast, top: bool) -> El {
    let (id, n) = (t.id, &t.notice);
    let lead = n.kind.icon(p).map(|(glyph, color)| {
        // As tall as the title's first line, so the two sit centred on each other.
        row().key(format!("toast-{id}-icon")).w(16.0).h(20.0).center().child(icon(glyph, 16.0).color(color))
    });
    let body = (!n.body.is_empty()).then(|| text(n.body.clone()).key(format!("toast-{id}-body")).font(BODY).color(p.muted).wrap().w_full());
    let action = n.action.as_ref().map(|a| {
        let action = a.clone();
        row()
            .key(format!("toast-{id}-action"))
            .role("button")
            .label(a.label.clone())
            .focusable(true)
            .mt(6.0)
            .h(26.0)
            .px(10.0)
            .radius(6.0)
            .center_y()
            .border(1.0, p.border_muted)
            .hover(p.hover)
            .press(p.pressed)
            .hover_motion(HOVER_FADE, HOVER_FADE)
            .on_press_tx(move |s: &mut App, tx: &mut Tx| act(s, id, &action, tx))
            .child(text(a.label.clone()).font(TITLE).color(p.text))
    });
    let words = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(2.0)
        .child(text(n.title.clone()).key(format!("toast-{id}-title")).font(TITLE).color(p.text).wrap().w_full())
        .children(body)
        .children(action.map(|a| row().child(a)));
    let close = row()
        .key(format!("toast-{id}-dismiss"))
        .role("button")
        .label(orcflow_i18n::t!("common.dismiss"))
        .size(20.0, 20.0)
        .radius(4.0)
        .center()
        .hover(p.hover)
        .press(p.pressed)
        .hover_motion(HOVER_FADE, HOVER_FADE)
        .on_press_tx(move |s: &mut App, _tx: &mut Tx| dismiss(s, id))
        .child(icon(&DIALOG_CLOSE, 14.0).color(p.icon_muted));
    row()
        .key(format!("toast-{id}"))
        .role("group")
        .label(n.title.clone())
        .w(W)
        .gap(12.0)
        .pl(14.0)
        .pr(10.0)
        .py(10.0)
        .radius(8.0)
        .fill(p.layer1)
        .elevate(p.floating)
        .transition(Transition::offset(0.0, if top { -8.0 } else { 8.0 }).combined(Transition::opacity()))
        .transition_motion(Curve::tween(0.2, Easing::EASE_OUT), Curve::tween(0.15, Easing::EASE_IN))
        .children(lead)
        .child(words)
        .child(close)
}
