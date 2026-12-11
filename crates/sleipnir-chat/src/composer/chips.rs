//! The composer's attachment chips: what the message will carry, each removable.
//!
//! Ported from opencode-rune's session-view `composer/attachments.rs` (MIT, see `NOTICE`): its
//! 160 pt cards, a name over a faint kind, with a small round remove button that shows when the
//! pointer is over the card or keyboard focus is in it. Cut: image thumbnails, uploads in
//! progress, quote cards and the fades at the strip's edges.
//!
//! ```ignore
//! AttachmentChips::new("draft-chips", vec![Attachment::new("a", "notes.md", "Markdown")])
//!     .on_remove(|s: &mut App, id: &str, _| s.draft.remove(id))
//!     .build(t)
//! ```
//!
//! - **Parts**: the strip keyed `<key>`, a chip `<key>-chip-<id>` with `-name`, `-kind` and
//!   `-remove` after it. Chips run in reading order, so under right-to-left text the first is at
//!   the right ([`in_reading_order`]); a strip wider than its room scrolls sideways.
//! - **Accessibility**: a chip is a `group` named by the attachment's name (its words are
//!   hidden); the remove button is a `button` named "Remove" and the attachment's name.
//! - **Keyboard**: every remove button is a Tab stop and Enter or Space presses it; it shows
//!   while it has focus, though the pointer is elsewhere. Without
//!   [`on_remove`](AttachmentChips::on_remove) the chips carry no button.
//! - **State**: the app's. The strip only says which id was asked to go.

use std::rc::Rc;

use rune::{El, Tx, col, el, icon, row};
use rune_kit::Acts;
use sleipnir_i18n::t;
use sleipnir_ui::focus::FocusExt;
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::icons;
use sleipnir_ui::style::hover_reveal;

/// A chip's width: the opencode card's 160 pt, its name truncated to fit.
pub const CHIP_W: f32 = 160.0;
/// The round remove button's side, and the cross inside it.
pub const REMOVE_SIDE: f32 = 16.0;
const REMOVE_ICON: f32 = 12.0;

const _: () = assert!(REMOVE_SIDE / 2.0 == RADIUS.lg);

/// One thing the message carries: an id the app tells it apart by, the name it shows and the
/// kind under it (`PDF`, `Markdown`, `Image`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    pub id: String,
    pub name: String,
    pub kind: String,
}

impl Attachment {
    pub fn new(id: impl Into<String>, name: impl Into<String>, kind: impl Into<String>) -> Self {
        Self { id: id.into(), name: name.into(), kind: kind.into() }
    }
}

/// `items` as a row lays them out left to right: reading order, so under right-to-left text
/// (`rtl`) the first comes last, at the right.
pub fn in_reading_order<T>(rtl: bool, mut items: Vec<T>) -> Vec<T> {
    if rtl {
        items.reverse();
    }
    items
}

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// The press handlers of the remove button of the attachment `id`.
type RemoveFor = Box<dyn Fn(&str) -> Acts>;

/// `AttachmentChips::new("chips", items).on_remove(|s: &mut App, id: &str, tx| ..).build(t)`.
pub struct AttachmentChips {
    key: String,
    items: Vec<Attachment>,
    remove: Option<RemoveFor>,
}

impl AttachmentChips {
    pub fn new(key: impl Into<String>, items: Vec<Attachment>) -> Self {
        Self { key: key.into(), items, remove: None }
    }

    /// Gives each chip a remove button; `f` gets the id of the one pressed.
    pub fn on_remove<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        self.remove = Some(Box::new(move |id: &str| {
            let (f, id) = (f.clone(), id.to_owned());
            let mut acts = Acts::new();
            acts.press_tx(move |s: &mut S, tx: &mut Tx| f(s, &id, tx));
            acts
        }));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let rtl = sleipnir_i18n::direction() == sleipnir_i18n::Direction::Rtl;
        let Self { key, items, remove } = self;
        let chips = items.iter().map(|a| chip(t, &key, a, remove.as_ref().map(|f| f(&a.id)))).collect();
        let strip = row().key(key).w_full().gap(SPACE.sm).scroll_x().children(in_reading_order(rtl, chips));
        if rtl { strip.justify_end() } else { strip }
    }
}

/// One chip: the name over the kind, and the remove button at the end of the card.
fn chip(t: Theme, key: &str, a: &Attachment, remove: Option<Acts>) -> El {
    let c = &t.k.c;
    let key = part(key, &format!("chip-{}", a.id));
    let name = t.typeset(TextRole::Row, a.name.clone()).key(part(&key, "name")).color(t.text()).truncate().a11y_hidden();
    let kind = t.typeset(TextRole::Meta, a.kind.clone()).key(part(&key, "kind")).color(t.muted()).truncate().a11y_hidden();
    let words = col().key(part(&key, "words")).gap(SPACE.xxs).grow(1.0).shrink().min_w(0.0).child(name).child(kind);
    let mut card = row()
        .key(key.clone())
        .role("group")
        .label(a.name.clone())
        .w(CHIP_W)
        .padding(SPACE.sm)
        .gap(SPACE.sm)
        .center_y()
        .radius(RADIUS.md)
        .fill(c.layer_02)
        .border(t.hair, t.border_muted())
        .hover_group()
        .child(words);
    if let Some(acts) = remove {
        let label = t!("chat.attachment.remove", name = a.name);
        let button = el()
            .key(part(&key, "remove"))
            .role("button")
            .label(label.clone())
            .help(label)
            .size(REMOVE_SIDE, REMOVE_SIDE)
            .center()
            .radius(RADIUS.lg)
            .fill(c.bg_contrast)
            .focusable(true)
            .focus_default(t.p)
            .child(icon(&icons::CLOSE, REMOVE_ICON).key(part(&key, "remove-icon")).color(c.text_contrast).a11y_hidden());
        card = card.child(hover_reveal(acts.apply(button, true)));
    }
    card
}

#[cfg(test)]
mod tests;
