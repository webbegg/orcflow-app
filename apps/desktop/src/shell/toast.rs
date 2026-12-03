//! Toasts: short notices stacked at the window's bottom-trailing corner that expire on their own.
//! Each slides and fades in, closes from its cross, and waits while the pointer is on the stack:
//! a pause pushes every deadline back by as long as it lasted.

use orcflow_kernel::Slot;
use orcflow_ui::palette::{Elevate as _, Pal, pal};
use orcflow_ui::style::HOVER_FADE;
use orcflow_ui::widgets::DIALOG_CLOSE;
use rune::{Curve, Cx, Easing, El, TextStyle, Transition, Tx, col, icon, row, text};

use crate::App;

pub const ID: &str = "toasts";
/// How long a toast stays.
pub const TOAST_SECS: f64 = 4.0;
const MAX: usize = 3;
const W: f32 = 340.0;
/// From the window's bottom and trailing edges.
const INSET: f32 = 20.0;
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

#[derive(Default)]
pub struct Toasts {
    pub items: Vec<Toast>,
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
    t.items.push(Toast { id, title: title.into(), body: body.into(), until: None });
    let overflow = t.items.len().saturating_sub(MAX);
    t.items.drain(..overflow);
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
        if let Some(next) = t.items.iter().filter_map(|i| i.until).reduce(f64::min).filter(|_| !held) {
            tx.wake_at(next);
        }
        return false;
    }
    let t = s.kernel.slots.get_mut(&TOASTS);
    for item in &mut t.items {
        item.until.get_or_insert(now + TOAST_SECS);
    }
    if due {
        t.items.retain(|i| i.until.is_some_and(|u| u > now));
        // A timeout is no input, but the toast still fades out rather than vanishing.
        tx.animated();
    }
    if let Some(next) = t.items.iter().filter_map(|i| i.until).reduce(f64::min).filter(|_| !held) {
        tx.wake_at(next);
    }
    true
}

pub fn render(s: &App, cx: &mut Cx<App>) -> Vec<El> {
    let items = &s.kernel.slots.get(&TOASTS).items;
    if items.is_empty() {
        return Vec::new();
    }
    let p = pal(crate::settings::dark(s, cx));
    let stack = col()
        .key("toast-stack")
        .role("status")
        .gap(8.0)
        .on_hover_change(|s: &mut App, inside, tx: &mut Tx| hold(s, inside, tx.clock()))
        .children(items.iter().map(|t| card(p, t)));
    vec![col().key("toast-layer").absolute(0.0, 0.0).w_full().h_full().justify_end().items_end().padding(INSET).child(stack)]
}

/// A card: the title over its body, which wraps, and the close cross at the top trailing corner.
fn card(p: &Pal, t: &Toast) -> El {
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
        .transition(Transition::offset(0.0, 8.0).combined(Transition::opacity()))
        .transition_motion(Curve::tween(0.2, Easing::EASE_OUT), Curve::tween(0.15, Easing::EASE_IN))
        .child(words)
        .child(close)
}
