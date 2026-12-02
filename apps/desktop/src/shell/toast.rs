//! Toasts: short notices stacked at the window's bottom-trailing corner that expire on their own.

use orcflow_kernel::Slot;
use orcflow_ui::palette::{Elevate as _, pal};
use orcflow_ui::style::{UI, UI_MED};
use rune::{Cx, El, Tx, col, text};

use crate::App;

pub const ID: &str = "toasts";
/// How long a toast stays.
pub const TOAST_SECS: f64 = 4.0;
const MAX: usize = 3;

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

/// React-stage system: stamps new toasts' expiry, drops the expired, and wakes for the next.
pub fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    let t = s.kernel.slots.untracked(&TOASTS);
    if t.items.is_empty() || t.items.iter().all(|i| i.until.is_some_and(|u| u > now)) {
        if let Some(next) = t.items.iter().filter_map(|i| i.until).reduce(f64::min) {
            tx.wake_at(next);
        }
        return false;
    }
    let t = s.kernel.slots.get_mut(&TOASTS);
    for item in &mut t.items {
        item.until.get_or_insert(now + TOAST_SECS);
    }
    t.items.retain(|i| i.until.is_some_and(|u| u > now));
    if let Some(next) = t.items.iter().filter_map(|i| i.until).reduce(f64::min) {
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
    let stack = col().key("toast-stack").role("status").gap(8.0).children(items.iter().map(|t| {
        let body = (!t.body.is_empty()).then(|| text(t.body.clone()).font(UI).color(p.muted));
        col()
            .key(format!("toast-{}", t.id))
            .w(320.0)
            .padding(12.0)
            .gap(2.0)
            .radius(10.0)
            .fill(p.bg_base)
            .elevate(p.overlay)
            .child(text(t.title.clone()).font(UI_MED).color(p.text))
            .children(body)
    }));
    vec![col().key("toast-layer").absolute(0.0, 0.0).w_full().h_full().justify_end().items_end().padding(16.0).child(stack)]
}
