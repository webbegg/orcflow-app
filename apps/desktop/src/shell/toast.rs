//! Toasts: short notices stacked where `settings.toast_spot` puts them (the bottom-trailing corner
//! by default) that expire after `settings.toast_secs` (`0`: once closed). Each slides and fades
//! in, closes from its cross, and waits while the pointer is on the stack: a pause pushes every
//! deadline back by as long as it lasted. Every toast also goes into a history, newest first,
//! that Settings › Notifications lists.

use orcflow_kernel::Slot;
use orcflow_settings::Corner;
use orcflow_ui::palette::{Elevate as _, Pal, pal};
use orcflow_ui::style::HOVER_FADE;
use orcflow_ui::widgets::DIALOG_CLOSE;
use rune::{Curve, Cx, Easing, El, TextStyle, Transition, Tx, col, icon, row, text};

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

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub title: String,
    pub body: String,
    /// The clock time it expires at; `None` until the next poll stamps it.
    pub until: Option<f64>,
}

/// A toast as the history keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct Past {
    pub id: u64,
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
    let t = s.kernel.slots.get_mut(&TOASTS);
    let id = t.next_id;
    t.next_id += 1;
    let (title, body) = (title.into(), body.into());
    t.history.insert(0, Past { id, title: title.clone(), body: body.clone() });
    t.history.truncate(HISTORY);
    t.items.push(Toast { id, title, body, until: None });
    let overflow = t.items.len().saturating_sub(MAX);
    t.items.drain(..overflow);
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
            tx.wake_at(next);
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
        item.until.get_or_insert(now + secs);
    }
    if due {
        t.items.retain(|i| i.until.is_some_and(|u| u > now));
        // A timeout is no input, but the toast still fades out rather than vanishing.
        tx.animated();
    }
    if let Some(next) = next_due(&t.items).filter(|_| !held) {
        tx.wake_at(next);
    }
    true
}

/// The soonest deadline that will come.
fn next_due(items: &[Toast]) -> Option<f64> {
    items.iter().filter_map(|i| i.until).filter(|u| u.is_finite()).reduce(f64::min)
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
    vec![super::floating_layer("toast-layer", spot, s.zoom()).child(stack)]
}

/// A card: the title over its body, which wraps, and the close cross at the top trailing corner.
fn card(p: &Pal, t: &Toast, top: bool) -> El {
    let id = t.id;
    let body = (!t.body.is_empty()).then(|| text(t.body.clone()).key(format!("toast-{id}-body")).font(BODY).color(p.muted).wrap().w_full());
    let words = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(2.0)
        .child(text(t.title.clone()).key(format!("toast-{id}-title")).font(TITLE).color(p.text).wrap().w_full())
        .children(body);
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
        .label(t.title.clone())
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
        .child(words)
        .child(close)
}
