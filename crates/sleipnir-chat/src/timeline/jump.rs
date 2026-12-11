//! JumpToLatest: the button back to the end.
//!
//! Ported from opencode-rune's session-view `jump.rs` (MIT, see `NOTICE`): its face and its
//! entrance. What it cut: the host and session types, the pills lane and where it sits, the
//! frosted backdrop, and the hand-kept fade and rise (`Look`) that crossing the threshold moved
//! without a view; the entrance here is a `Transition` on the button, so Rune plays it when the
//! button is added and removed.
//!
//! ```ignore
//! JumpToLatest::new("chat-jump")
//!     .shown(state.follow.far())
//!     .on_press_tx(|s: &mut App, tx| {
//!         s.follow = Follow::Following;
//!         timeline::jump_to_end(tx, "chat");
//!     })
//!     .build(t)
//! ```
//!
//! - **Shown only when far**: the app passes [`Follow::far`](super::follow::Follow::far). Hidden,
//!   the button is not in the view at all: no Tab stop, nothing in the accessibility tree, and
//!   clicks reach the timeline under it.
//! - **A small raised button**: [`SIZE`] square on the surface layer at the raised elevation,
//!   corners on the capsule radius, an arrow pointing down.
//! - **Rises in**: on [`presence::fade`] with a travel of [`RISE`] up from below, out the same
//!   way, quicker (the library's swap springs). Under Reduce Motion Rune drops the travel and
//!   the button crossfades in place.
//! - **Accessibility**: a `button` named "Jump to latest" (`chat.jump`); the arrow is hidden.
//!
//! Keyed `<key>` (a holder with no look of its own, there while hidden too); the button is
//! `<key>-button` and its arrow `<key>-arrow`. Place it over the timeline's bottom edge with
//! [`Timeline::over`](super::scroll::Timeline::over).

use rune::{El, Icon, Transition, Tx, el, icon};
use rune_kit::Acts;
use sleipnir_i18n::t;

use sleipnir_ui::focus::FocusExt;
use sleipnir_ui::foundations::{Elevation, RADIUS, SPACE, Theme, motion};
use sleipnir_ui::motion::presence;

/// The button's side.
pub const SIZE: f32 = SPACE.xxl;
/// The arrow's side.
const ARROW: f32 = SPACE.lg;
/// How far below its place the button starts, and leaves to.
pub const RISE: f32 = SPACE.sm;

/// An arrow pointing down (the theme has none): a shaft with its head, on a 16 pt grid.
static ARROW_DOWN: Icon = Icon {
    name: "arrow-down",
    view: 16.0,
    body: r#"<path d="M12.3333 8.66665L8 13L3.66667 8.66665M8 12.6667V2.83332" stroke="currentColor" stroke-linecap="square"/>"#,
};

/// What the button enters and leaves on: [`presence::fade`] and a rise from below.
fn entrance() -> Transition {
    presence::fade().combined(Transition::offset(0.0, RISE))
}

/// `JumpToLatest::new("chat-jump").shown(far).on_press_tx(..).build(t)`.
pub struct JumpToLatest {
    key: String,
    shown: bool,
    on_press: Acts,
}

impl JumpToLatest {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), shown: false, on_press: Acts::new() }
    }

    /// Whether the button shows: the app's [`Follow::far`](super::follow::Follow::far).
    pub fn shown(mut self, shown: bool) -> Self {
        self.shown = shown;
        self
    }

    /// What a press runs: the app follows its end again and asks the timeline to glide there.
    pub fn on_press_tx<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_press.press_tx(f);
        self
    }

    /// What a press runs, when it needs no `Tx`.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.on_press.press(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let holder = el().key(self.key.clone());
        if !self.shown {
            return holder;
        }
        let c = &t.k.c;
        let button = el()
            .key(format!("{}-button", self.key))
            .role("button")
            .label(t!("chat.jump"))
            .focusable(true)
            .focus_default(t.p)
            .size(SIZE, SIZE)
            .radius(RADIUS.capsule)
            .center()
            .fill(c.layer_01)
            .hover(c.hover)
            .press(c.pressed)
            .hover_motion(motion::INSTANT, motion::INSTANT)
            .transition(entrance())
            .child(icon(&ARROW_DOWN, ARROW).key(format!("{}-arrow", self.key)).color(c.icon_base).a11y_hidden());
        holder.child(self.on_press.apply(t.elevate(button, Elevation::Raised), true))
    }
}

#[cfg(test)]
mod tests;
