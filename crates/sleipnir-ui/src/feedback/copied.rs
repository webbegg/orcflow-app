//! CopiedTick: a copy button that says it copied (opencode's copy button feedback).
//!
//! A small ghost icon button showing the copy glyph. While `copied` (passed in) it shows a check
//! in the success ink instead, grown in on a spring (no bounce), and its name and tooltip read
//! "Copied". The app owns the timer: it sets `copied` in the press handler and clears it after
//! about 1.5 seconds ([`SHOW_SECS`]), waking itself with `Tx::wake_at`. Reads as a `button`.
//!
//! ```ignore
//! CopiedTick::new("copy-id", s.copied).on_copy(|s: &mut App, tx| { copy(s); s.copied = true; }).build(t)
//! ```

use rune::{El, Spring, SpringPair, Transition, Tx, icon, row};
use rune_kit::Acts;

use crate::focus::FocusExt;
use crate::foundations::{METRICS, RADIUS, Theme, Tone, motion};
use crate::icons;

/// How long an app should keep `copied` set: long enough to read the tick, short enough that
/// the button is soon ready to copy again.
pub const SHOW_SECS: f32 = 1.5;
/// The button's square, and its glyph.
pub const SIZE: f32 = 24.0;
pub const GLYPH: f32 = METRICS.icon;
/// The scale the check grows from as it fades in.
pub const TICK_FROM: f32 = 0.7;
/// The check arriving: a spring without bounce. It leaves at once.
const GROW: Spring = motion::SWAP_IN;

/// `CopiedTick::new("copy-id", copied).on_copy(..).build(t)`.
pub struct CopiedTick {
    key: String,
    copied: bool,
    copy_label: String,
    copied_label: String,
    copy: Acts,
}

impl CopiedTick {
    /// A copy button keyed `key`; `copied` is whether it shows its check now.
    pub fn new(key: impl Into<String>, copied: bool) -> Self {
        Self {
            key: key.into(),
            copied,
            copy_label: sleipnir_i18n::t!("feedback.copy").into(),
            copied_label: sleipnir_i18n::t!("feedback.copied").into(),
            copy: Acts::new(),
        }
    }

    /// The button's name and tooltip at rest and once copied, for another language.
    pub fn labels(mut self, copy: impl Into<String>, copied: impl Into<String>) -> Self {
        self.copy_label = copy.into();
        self.copied_label = copied.into();
        self
    }

    /// Copying, by pointer or keyboard.
    pub fn on_copy<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.copy.press_tx(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let name = if self.copied { self.copied_label } else { self.copy_label };
        let glyph = if self.copied {
            icon(&icons::CHECK, GLYPH).key("tick").color(t.tone(Tone::Success).icon).transition(grow())
        } else {
            icon(&icons::OUTLINE_COPY, GLYPH).key("copy-glyph").color(c.icon_muted).transition(Transition::none())
        };
        let button = row()
            .key(self.key)
            .role("button")
            .label(name.clone())
            .help(name)
            .focusable(true)
            .focus_default(t.p)
            .size(SIZE, SIZE)
            .radius(RADIUS.sm)
            .center()
            .hover(c.hover)
            .press(c.pressed)
            .hover_motion(motion::INSTANT, motion::INSTANT)
            .child(glyph.a11y_hidden());
        self.copy.apply(button, true)
    }
}

/// The check: scales up from [`TICK_FROM`] and fades in on a spring, and leaves at once.
fn grow() -> Transition {
    Transition::asymmetric(Transition::scale(TICK_FROM).combined(Transition::opacity()).allow_small_scale(), Transition::none())
        .springs(SpringPair::new(GROW, Spring::NONE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount};

    fn at_rest(t: Theme<'static>) -> El {
        CopiedTick::new("btn", false).on_copy(|s: &mut Mounted, _: &mut Tx| s.log.push("copy")).build(t)
    }

    fn copied(t: Theme<'static>) -> El {
        CopiedTick::new("btn", true).on_copy(|s: &mut Mounted, _: &mut Tx| s.log.push("copy")).build(t)
    }

    fn has(rt: &rune::Runtime<Mounted>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
    }

    #[test]
    fn feedback_copied_tick_name_flips_to_copied() {
        for t in both() {
            let (rest, done) = (mount(t, at_rest), mount(t, copied));
            let (a, b) = (info(&rest, "btn"), info(&done, "btn"));
            assert_eq!((a.role, a.label.as_deref(), a.help.as_deref()), ("button", Some("Copy"), Some("Copy")));
            assert_eq!((b.role, b.label.as_deref(), b.help.as_deref()), ("button", Some("Copied"), Some("Copied")));
            assert_eq!((a.rect[2], a.rect[3]), (SIZE, SIZE));
            assert!(a.focusable && b.focusable);
            assert_eq!(a11y(&done, "btn").and_then(|n| n.get("name").cloned()), Some("Copied".into()));
        }
    }

    #[test]
    fn feedback_copied_tick_shows_the_check_only_while_copied() {
        for t in both() {
            let (rest, done) = (mount(t, at_rest), mount(t, copied));
            assert!(has(&rest, "copy-glyph") && !has(&rest, "tick"));
            assert!(has(&done, "tick") && !has(&done, "copy-glyph"));
            assert_eq!(inside(&done, "btn", "tick").rect[2], GLYPH);
            assert!(a11y(&done, "tick").is_none(), "the button's name says it: the glyph is decoration");
        }
    }

    #[test]
    fn feedback_copied_tick_press_fires_in_both_states() {
        for view in [at_rest as fn(Theme<'static>) -> El, copied] {
            let mut rt = mount(both()[0], view);
            click(&mut rt, "btn");
            assert_eq!(rt.state.log, ["copy"]);
        }
    }

    #[test]
    fn feedback_copied_tick_labels_can_be_translated() {
        fn es(t: Theme<'static>) -> El {
            CopiedTick::new("btn", true).labels("Copiar", "Copiado").build(t)
        }
        let rt = mount(both()[0], es);
        assert_eq!(info(&rt, "btn").label.as_deref(), Some("Copiado"));
    }
}
