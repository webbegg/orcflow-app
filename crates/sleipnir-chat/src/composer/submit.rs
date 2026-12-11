//! SubmitButton: Send while idle, Stop while busy.
//!
//! Ported from opencode-rune's session-view `composer/mod.rs` (`submit_button`,
//! `stop_glyph_swap`; MIT, see `NOTICE`). One round icon button on the kit's submit skin: an
//! arrow-up while idle, a square while busy. The two glyphs trade places by scale (the leaving
//! one shrinks away as the arriving one grows in, quickly and without bounce, on
//! [`motion::SWAP_IN`] and [`motion::SWAP_OUT`]), so the button never changes size or place.
//! Under Reduce motion (`.reduced_motion(cx.is_reduced_motion())`) the swap lands at once, with
//! no scale; without the flag Rune still shortens the springs itself.
//!
//! ```ignore
//! SubmitButton::new("send")
//!     .busy(s.running)
//!     .enabled(!s.draft.text.trim().is_empty())
//!     .on_send(|s: &mut App, _| s.send())
//!     .on_stop(|s: &mut App, _| s.stop())
//!     .build(t)
//! ```
//!
//! - **Idle**: named "Send"; with `enabled(false)` (nothing to send) it is dimmed, disabled and
//!   not a Tab stop, and `on_send` never runs.
//! - **Busy**: named "Stop"; always enabled (`enabled` is about Send), and `on_stop` runs.
//! - **Accessibility**: one `button`, its name and tooltip the current state's word; the glyphs
//!   are hidden.
//!
//! Keyed `<key>`; its glyphs `<key>-send-glyph` and `<key>-stop-glyph`.

use rune::{El, Icon, SpringPair, Transition, Tx, icon, row};
use rune_kit::{Acts, ButtonSkin, ButtonVariant, State};
use sleipnir_i18n::t;
use sleipnir_ui::foundations::{METRICS, Theme, motion};
use sleipnir_ui::icons;

/// The button's side; it is a circle, so half of it is its radius.
pub const SIDE: f32 = METRICS.control_h;
/// The glyph's side.
pub const GLYPH: f32 = METRICS.icon;
/// The scale a glyph grows from as it arrives and shrinks to as it leaves.
pub const SWAP_SCALE: f32 = 0.5;

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// What the button draws and says while idle (`busy == false`) or busy.
fn face(busy: bool) -> (&'static Icon, &'static str, &'static str) {
    if busy { (&icons::STOP, "stop-glyph", t!("chat.stop")) } else { (&icons::ARROW_UP, "send-glyph", t!("chat.send")) }
}

/// The glyphs changing places: the leaving one shrinks away as the arriving one grows in.
fn swap() -> Transition {
    Transition::scale(SWAP_SCALE).allow_small_scale().springs(SpringPair::new(motion::SWAP_IN, motion::SWAP_OUT))
}

/// `SubmitButton::new("send").busy(false).enabled(true).on_send(..).on_stop(..).build(t)`.
pub struct SubmitButton {
    key: String,
    busy: bool,
    enabled: bool,
    reduced: bool,
    send: Acts,
    stop: Acts,
}

impl SubmitButton {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), busy: false, enabled: true, reduced: false, send: Acts::new(), stop: Acts::new() }
    }

    /// Under Reduce motion the glyphs swap at once: a view passes `cx.is_reduced_motion()`.
    pub fn reduced_motion(mut self, on: bool) -> Self {
        self.reduced = on;
        self
    }

    /// Whether a reply is running: the button shows Stop in place of Send.
    pub fn busy(mut self, on: bool) -> Self {
        self.busy = on;
        self
    }

    /// Whether there is something to send. Without it Send is disabled; Stop is not affected.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    /// Send, by pointer or keyboard, while idle.
    pub fn on_send<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.send.press_tx(f);
        self
    }

    /// Stop, by pointer or keyboard, while busy.
    pub fn on_stop<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.stop.press_tx(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let live = self.busy || self.enabled;
        let (glyph, glyph_key, name) = face(self.busy);
        let skin = ButtonSkin::for_variant(t.k, ButtonVariant::Submit);
        let (ink, dim) = (skin.icon, skin.disabled_opacity);
        let button = row().key(self.key.clone()).role("button").label(name).help(name).size(SIDE, SIDE).center().radius(SIDE / 2.0);
        let state = if live { State::Rest } else { State::Disabled };
        let button = skin.paint(t.k, button, state, true).child(
            icon(glyph, GLYPH)
                .key(part(&self.key, glyph_key))
                .color(ink)
                .transition(if self.reduced { Transition::none() } else { swap() })
                .a11y_hidden(),
        );
        let button = t.k.disabled_dim_alpha(button, !live, dim).disabled(!live);
        let acts = if self.busy { self.stop } else { self.send };
        acts.apply(button, live)
    }
}

#[cfg(test)]
mod tests;
