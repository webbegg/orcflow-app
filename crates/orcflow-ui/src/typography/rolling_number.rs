//! RollingNumber: a number whose digits roll to a new value.
//!
//! rune-kit's [`RollingText`] on our type, ink and kit: each digit place
//! is a wheel that rolls through the faces between its old and new place (up as the number
//! grows, down as it shrinks), a new digit rises into room that opens for it, and the digits
//! around it glide to their places. The text is the app's: it formats the number
//! (`1,284`, `12.5 GB`, `3 of 8`), so grouping and decimals follow its locale.
//!
//! ```ignore
//! RollingNumber::new("unread", format_count(s.unread))
//!     .reduced_motion(cx.is_reduced_motion())
//!     .build(t)
//! ```
//!
//! - **Stateless**: the value is the app's. Rune remembers the last text drawn under the key,
//!   so rebuild it with the new text and the digits roll; rebuild with the same text and
//!   nothing happens.
//! - **Tabular**: digits are tabular whichever role it draws in ([`TextRole::Clock`] by
//!   default), so a digit changing never changes the width of the others.
//! - **Trailing**: [`RollingNumber::trailing`] sits it against its trailing edge, so a count
//!   that grows widens to the left and the new digit rolls in where it rests.
//! - **Reduce motion**: Rune already lands a digit that changes at once when its runtime is in
//!   Reduce Motion, whether by the system preference or by the app's override
//!   (`cx.reduced_motion(..)`, as the shell sets it), with no flag on the builder. What it
//!   keeps is the entrance of a new digit (`999` → `1,000`): a short fade after the cascade's
//!   hold. [`RollingNumber::reduced_motion`] only forces more: pass `cx.is_reduced_motion()` and
//!   those holds go too, and so does a roll in a window Rune does not consider reduced (an app
//!   preference of its own).
//! - **Accessibility**: one `text` named by the number as written; the wheels are drawing and
//!   hidden. [`RollingNumber::announce`] makes it a polite live region, for a count the person
//!   waits on; by default a change is not announced.
//!
//! One element, keyed `<key>`; its columns are keyed `<key>.<place>` by the kit.

use rune::{Color, El, LiveRegion};
use rune_kit::RollingText;

use crate::foundations::{TextRole, Theme, Tone};

/// `RollingNumber::new("unread", "1,284").trailing().build(t)`.
pub struct RollingNumber {
    key: String,
    text: String,
    role: TextRole,
    tone: Option<Tone>,
    trailing: bool,
    reduced: bool,
    announce: bool,
    duration: Option<f32>,
}

impl RollingNumber {
    /// `key` must be unique in the window and stable between builds: Rune remembers the last
    /// text under it. `text` is the number as the app writes it.
    pub fn new(key: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            text: text.into(),
            role: TextRole::Clock,
            tone: None,
            trailing: false,
            reduced: false,
            announce: false,
            duration: None,
        }
    }

    /// The type: [`TextRole::Clock`] by default; digits are tabular whichever it is.
    pub fn role(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    /// The ink: the role's usual ink by default; a tone when the number means something (a
    /// balance gone negative, in the danger tone).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Sits it against its trailing edge, so it widens to the left as a count grows.
    pub fn trailing(mut self) -> Self {
        self.trailing = true;
        self
    }

    /// Lands a change at once, with no cascade or hold for a digit that enters. Rune already
    /// lands a rolling digit at once under Reduce Motion (system or `cx.reduced_motion(..)`) without
    /// this; it forces the rest, so a view passes `cx.is_reduced_motion()`.
    pub fn reduced_motion(mut self, on: bool) -> Self {
        self.reduced = on;
        self
    }

    /// How long a roll takes, in seconds (0.5 by default; 0.36 suits a small inline counter).
    pub fn duration(mut self, secs: f32) -> Self {
        self.duration = Some(secs);
        self
    }

    /// Announces a change politely to assistive technology.
    pub fn announce(mut self) -> Self {
        self.announce = true;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let ink: Color = self.tone.map_or_else(|| t.ink(self.role), |tone| t.tone(tone).fg);
        let mut rolling = RollingText::new(self.key, self.text).font(t.tabular(t.font(self.role))).color(ink).reduced_motion(self.reduced);
        if self.trailing {
            rolling = rolling.trailing();
        }
        if let Some(secs) = self.duration {
            rolling = rolling.duration(secs);
        }
        let number = rolling.build(t.k);
        if self.announce { number.live_region(LiveRegion::Polite) } else { number }
    }
}

#[cfg(test)]
mod tests {
    use rune::{Cx, ElementInfo, Env, Runtime, col};

    use super::*;
    use crate::elements::testing::{a11y, both, info};

    /// The frame the tests step by.
    const FRAME: f64 = 1.0 / 60.0;
    /// More frames than any roll takes.
    const LIMIT: usize = 240;

    /// A window with the app's count in it.
    struct Demo {
        t: Theme<'static>,
        text: String,
        role: TextRole,
        tone: Option<Tone>,
        trailing: bool,
        announce: bool,
        /// The view asks for it itself, whatever the system says.
        reduce: bool,
        /// The view hands `cx.is_reduced_motion()` to the builder, as the docs say to.
        forward: bool,
        /// The view overrides the system preference with `cx.reduced_motion(true)`, as the
        /// shell does with its own setting.
        shell: bool,
    }

    fn view(s: &Demo, cx: &mut Cx<Demo>) -> El {
        if s.shell {
            cx.reduced_motion(true);
        }
        let mut n = RollingNumber::new("count", s.text.clone()).role(s.role).reduced_motion(s.reduce || (s.forward && cx.is_reduced_motion()));
        if let Some(tone) = s.tone {
            n = n.tone(tone);
        }
        if s.trailing {
            n = n.trailing();
        }
        if s.announce {
            n = n.announce();
        }
        col().items_start().child(n.build(s.t))
    }

    fn demo(t: Theme<'static>, text: &str) -> Demo {
        Demo { t, text: text.into(), role: TextRole::Clock, tone: None, trailing: false, announce: false, reduce: false, forward: true, shell: false }
    }

    fn mounted(demo: Demo) -> Runtime<Demo> {
        let t = demo.t;
        let mut rt = Runtime::new(demo, view, (480.0, 360.0), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt
    }

    fn retext(rt: &mut Runtime<Demo>, text: &str) {
        rt.update(|s, _| s.text = text.into());
        rt.frame(0.0);
    }

    /// The columns of the number, leaving ones included, in tree order.
    fn columns(rt: &Runtime<Demo>) -> Vec<ElementInfo> {
        rt.elements()
            .into_iter()
            .filter(|e| e.key.as_deref().and_then(|k| k.strip_prefix("count.")).is_some_and(|id| id.bytes().all(|b| b.is_ascii_digit())))
            .collect()
    }

    /// What a column shows in its slot: its symbol, or the wheel face nearest the slot.
    fn face(rt: &Runtime<Demo>, column: &ElementInfo) -> String {
        let key = column.key.as_deref().unwrap_or_default();
        let find = |k: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k));
        if let Some(text) = find(&format!("{key}.t")).and_then(|e| e.text) {
            return text;
        }
        let prefix = format!("{key}.t.");
        rt.elements()
            .into_iter()
            .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with(&prefix)))
            .min_by(|a, b| (a.rect[1] - column.rect[1]).abs().total_cmp(&(b.rect[1] - column.rect[1]).abs()))
            .and_then(|e| e.text)
            .unwrap_or_default()
    }

    /// What the number shows once its leaving columns are gone.
    fn shown(rt: &Runtime<Demo>) -> String {
        columns(rt).iter().filter(|c| !c.exiting).map(|c| face(rt, c)).collect()
    }

    /// Frames until the window rests.
    fn frames_to_rest(rt: &mut Runtime<Demo>) -> usize {
        (0..LIMIT).position(|_| !rt.frame(FRAME)).unwrap_or(LIMIT)
    }

    #[test]
    fn typography_rolling_number_rolls_to_the_new_value_and_settles_on_it() {
        for t in both() {
            let mut rt = mounted(demo(t, "1,284"));
            assert_eq!(shown(&rt), "1,284");
            retext(&mut rt, "1,285");
            let frames = frames_to_rest(&mut rt);
            assert!((5..LIMIT).contains(&frames), "it rolls, then rests: {frames} frames");
            assert_eq!(shown(&rt), "1,285", "settled on the new value");
            retext(&mut rt, "999");
            frames_to_rest(&mut rt);
            assert_eq!(shown(&rt), "999", "a number that shrinks settles too");
            retext(&mut rt, "12,000");
            frames_to_rest(&mut rt);
            assert_eq!(shown(&rt), "12,000", "and one that gains digits and a separator");
        }
    }

    #[test]
    fn typography_rolling_number_a_trailing_number_settles_on_the_new_value() {
        for t in both() {
            let mut rt = mounted(Demo { trailing: true, ..demo(t, "9") });
            retext(&mut rt, "10");
            frames_to_rest(&mut rt);
            assert_eq!(shown(&rt), "10");
            retext(&mut rt, "9");
            frames_to_rest(&mut rt);
            assert_eq!(shown(&rt), "9");
        }
    }

    #[test]
    fn typography_rolling_number_lands_at_once_under_reduce_motion() {
        for t in both() {
            let frames = |reduced: bool| {
                let mut rt = mounted(demo(t, "1,284"));
                rt.set_system_reduced_motion(reduced);
                rt.frame(0.0);
                retext(&mut rt, "1,299");
                let n = frames_to_rest(&mut rt);
                assert_eq!(shown(&rt), "1,299");
                n
            };
            let (rolling, reduced) = (frames(false), frames(true));
            assert!(rolling >= 5, "it rolls: {rolling} frames");
            assert!(reduced < rolling, "and under Reduce motion it is quicker: {reduced} against {rolling}");
            assert!(reduced <= 2, "at once: {reduced} frames");
        }
    }

    #[test]
    fn typography_rolling_number_lands_at_once_under_reduce_motion_without_the_builder_flag() {
        for t in both() {
            let frames = |system: bool, shell: bool| {
                let mut rt = mounted(Demo { forward: false, shell, ..demo(t, "1,284") });
                rt.set_system_reduced_motion(system);
                rt.frame(0.0);
                retext(&mut rt, "1,299");
                let n = frames_to_rest(&mut rt);
                assert_eq!(shown(&rt), "1,299");
                n
            };
            let (rolling, system, shell) = (frames(false, false), frames(true, false), frames(false, true));
            assert!(rolling >= 5, "it rolls: {rolling} frames");
            assert!(system <= 2, "the system flag alone lands it at once: {system} frames");
            assert!(shell <= 2, "and so does the shell's override (`cx.reduced_motion`): {shell} frames");
        }
    }

    #[test]
    fn typography_rolling_number_the_flag_also_ends_the_holds_of_digits_that_enter() {
        let t = both()[0];
        let frames = |forward: bool| {
            let mut rt = mounted(Demo { forward, ..demo(t, "999") });
            rt.set_system_reduced_motion(true);
            rt.frame(0.0);
            retext(&mut rt, "1,000");
            let n = frames_to_rest(&mut rt);
            assert_eq!(shown(&rt), "1,000");
            n
        };
        let (rune_alone, flagged) = (frames(false), frames(true));
        assert!(flagged < rune_alone, "new digits still fade and wait without the flag: {rune_alone} frames against {flagged}");
    }

    #[test]
    fn typography_rolling_number_reduced_motion_is_the_builders_to_pass_on() {
        for t in both() {
            let frames = |reduce: bool| {
                let mut rt = mounted(Demo { reduce, ..demo(t, "1,284") });
                retext(&mut rt, "1,299");
                frames_to_rest(&mut rt)
            };
            let (rolling, reduced) = (frames(false), frames(true));
            assert!(rolling >= 5 && reduced <= 2, "the flag alone lands it at once: {reduced} frames against {rolling}");
        }
    }

    #[test]
    fn typography_rolling_number_is_one_text_named_by_the_number() {
        for t in both() {
            let rt = mounted(demo(t, "1,284"));
            let number = info(&rt, "count");
            assert_eq!((number.role, number.label.as_deref(), number.text.as_deref()), ("text", Some("1,284"), Some("1,284")));
            let node = a11y(&rt, "count").expect("in the accessibility tree");
            assert!(node.to_string().contains("1,284"), "it reads as the number: {node}");
            assert!(columns(&rt).iter().all(|c| a11y(&rt, c.key.as_deref().unwrap_or_default()).is_none()), "the wheels are only drawing");
            assert!(!node.to_string().contains("live"), "a change is not announced by default: {node}");
        }
    }

    #[test]
    fn typography_rolling_number_announces_only_when_asked() {
        let t = both()[0];
        let quiet = mounted(demo(t, "3"));
        let loud = mounted(Demo { announce: true, ..demo(t, "3") });
        let live = |rt: &Runtime<Demo>| a11y(rt, "count").map(|n| n.to_string()).unwrap_or_default();
        assert!(live(&loud).to_lowercase().contains("polite"), "a polite live region: {}", live(&loud));
        assert_ne!(live(&quiet), live(&loud));
    }

    #[test]
    fn typography_rolling_number_draws_tabular_digits_in_the_roles_ink_or_a_tone() {
        for t in both() {
            let width = |text: &str, role: TextRole| info(&mounted(Demo { role, ..demo(t, text) }), "count").rect[2];
            for role in [TextRole::Clock, TextRole::Row, TextRole::Title] {
                assert_eq!(width("1111", role), width("0000", role), "digits are tabular in {}", role.name());
            }
            assert!(width("0000", TextRole::Title) > width("0000", TextRole::Meta), "the role sets the size");
        }
    }

    #[test]
    fn typography_rolling_number_ink_is_the_roles_or_the_tones() {
        for t in both() {
            let colours = |demo: Demo| {
                let rt = mounted(demo);
                let c = columns(&rt);
                let first = c.first().and_then(|c| c.key.clone()).unwrap_or_default();
                rt.elements()
                    .into_iter()
                    .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with(&format!("{first}.t"))))
                    .filter_map(|e| e.text_color)
                    .collect::<Vec<_>>()
            };
            let plain = colours(demo(t, "7"));
            let toned = colours(Demo { tone: Some(Tone::Danger), ..demo(t, "7") });
            assert!(!plain.is_empty() && plain.iter().all(|c| *c == t.ink(TextRole::Clock)), "the role's ink: {plain:?}");
            assert!(!toned.is_empty() && toned.iter().all(|c| *c == t.tone(Tone::Danger).fg), "the tone's ink: {toned:?}");
        }
    }
}
