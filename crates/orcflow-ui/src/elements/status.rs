//! Status: a dot beside a word, and a pill for a live state (hex's `status_dot`,
//! `pulsing_dot` and `status_pill`; opencode's hollow dot for something switched off).
//!
//! Colour never carries the meaning alone: a dot sits beside the text that says it, so it is
//! hidden from assistive technology; a pill carries its own label.

use rune::{El, LoopSpec, el, row, text};

use crate::foundations::{SPACE, TextRole, Theme, Tone};

/// A status dot.
pub const DOT: f32 = 8.0;
/// A pill's dot.
const PILL_DOT: f32 = 6.0;
/// A pill's height.
pub const PILL_H: f32 = 20.0;
/// How strongly a pill's wash shows its ink: a little more in the dark, where the ink is
/// lighter than the ground.
const WASH_DARK: f32 = 0.16;
const WASH_LIGHT: f32 = 0.12;
/// A live dot breathes from full down to 0.45 opacity and back every two seconds. It starts
/// full, and Rune holds its first value under Reduce Motion, so a still frame shows it full.
pub const PULSE: LoopSpec = LoopSpec::opacity(2.0, 0.0, 1.0, 0.45);

/// `StatusDot::new(Tone::Success).build(t)`: an 8 pt dot in the tone's ink. `pulsing` for
/// something live (recording, waiting); `hollow` for something off or disabled.
pub struct StatusDot {
    tone: Tone,
    pulsing: bool,
    hollow: bool,
}

impl StatusDot {
    pub fn new(tone: Tone) -> Self {
        Self { tone, pulsing: false, hollow: false }
    }

    /// Breathing, for a state that is happening now.
    pub fn pulsing(mut self, on: bool) -> Self {
        self.pulsing = on;
        self
    }

    /// A ring instead of a disc: the thing is off, or can't be reached.
    pub fn hollow(mut self, on: bool) -> Self {
        self.hollow = on;
        self
    }

    pub fn build(self, t: Theme) -> El {
        dot(t, self.tone, DOT, self.hollow, self.pulsing)
    }
}

fn dot(t: Theme, tone: Tone, size: f32, hollow: bool, pulsing: bool) -> El {
    let ink = t.tone(tone).fg;
    let mut e = el().key("dot").size(size, size).radius(size / 2.0).a11y_hidden();
    e = if hollow { e.border(1.0, ink) } else { e.fill(ink) };
    if pulsing { e.looping(PULSE) } else { e }
}

/// `StatusPill::new("Recording").tone(Tone::Danger).live(true).build(t)`: a borderless
/// capsule washed in the tone's ink, a dot and the label in that ink. It reports a state that
/// holds now (Recording, Connected), where a [`Tag`](super::Tag) names a kind.
pub struct StatusPill {
    label: String,
    tone: Tone,
    live: bool,
}

impl StatusPill {
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), tone: Tone::Neutral, live: false }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// The dot breathes: the state is happening now.
    pub fn live(mut self, on: bool) -> Self {
        self.live = on;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let ink = t.tone(self.tone).fg;
        let wash = if t.dark() { WASH_DARK } else { WASH_LIGHT };
        row()
            .role("status")
            .label(self.label.clone())
            .h(PILL_H)
            .px(SPACE.sm)
            .gap(SPACE.xs)
            .center_y()
            .radius(PILL_H / 2.0)
            .fill(ink.alpha(ink.a * wash))
            .child(dot(t, self.tone, PILL_DOT, false, self.live))
            .child(text(self.label).key("label").font(t.font(TextRole::Group)).color(ink).a11y_hidden())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{both, info, inside, mount};
    use rune::Color;

    #[test]
    fn elements_status_dot_is_a_disc_a_ring_or_breathing() {
        fn view(t: Theme<'static>) -> El {
            rune::row()
                .child(StatusDot::new(Tone::Success).build(t).key("on"))
                .child(StatusDot::new(Tone::Neutral).hollow(true).build(t).key("off"))
                .child(StatusDot::new(Tone::Danger).pulsing(true).build(t).key("live"))
        }
        for t in both() {
            let rt = mount(t, view);
            let (on, off, live) = (info(&rt, "on"), info(&rt, "off"), info(&rt, "live"));
            assert_eq!((on.rect[2], on.rect[3], on.fill), (DOT, DOT, t.tone(Tone::Success).fg));
            assert_eq!((off.fill, off.border_color), (Color::TRANSPARENT, Some(t.tone(Tone::Neutral).fg)));
            assert!(on.loop_phase.is_none() && live.loop_phase.is_some(), "only the live dot breathes");
        }
    }

    #[test]
    fn elements_status_pill_washes_its_ink_and_says_its_state() {
        fn view(t: Theme<'static>) -> El {
            StatusPill::new("Recording").tone(Tone::Danger).live(true).build(t).key("pill")
        }
        for t in both() {
            let rt = mount(t, view);
            let (pill, ink) = (info(&rt, "pill"), t.tone(Tone::Danger).fg);
            assert_eq!((pill.role, pill.label.as_deref(), pill.rect[3]), ("status", Some("Recording"), PILL_H));
            assert_eq!(pill.fill.a, ink.a * if t.dark() { WASH_DARK } else { WASH_LIGHT });
            assert_eq!(inside(&rt, "pill", "label").text_color, Some(ink));
            assert!(inside(&rt, "pill", "dot").loop_phase.is_some(), "a live pill's dot breathes");
        }
    }
}
