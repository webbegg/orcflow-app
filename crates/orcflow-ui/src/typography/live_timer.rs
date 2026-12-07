//! LiveTimer: elapsed or remaining time on a clock face that ticks without a rebuild.
//!
//! The time is a [`LiveText`] the app holds and sets (`live.set(clock_text(secs))`); the face
//! binds it, so a tick repaints the text in its box and rebuilds no view, as hex's recording
//! capsule draws its timer. [`clock_text`] formats seconds: `m:ss` under an hour (`0:05`,
//! `12:34`), `h:mm:ss` from one (`1:00:00`).
//!
//! ```ignore
//! // The app keeps `clock: LiveText` and sets it from its ticker: `clock.set(clock_text(secs))`.
//! LiveTimer::new("recording", &s.clock).label("Recording time").build(t)
//! ```
//!
//! - **No jitter**: the face is a fixed box as wide as its widest digits, in tabular figures,
//!   so a tick never moves what is beside it. The box is built for at least `mm:ss` and for
//!   the shape of the text it was built with, so a clock under an hour never clips (`0:59` to
//!   `1:00`, `9:59` to `10:00`), whatever it held when built, even nothing yet. A tick across
//!   an hour (`59:59` to `1:00:00`) does not rebuild the view, so the box would clip the longer
//!   text: say how long the clock may get with [`LiveTimer::max_secs`] and the box is built for
//!   that from the start, or rebuild the view when the text's length changes (as hex re-lays
//!   out its capsule).
//! - **Accessibility**: a `timer`. [`LiveTimer::label`] names it ("Recording time"); without
//!   one the timer reads as its time.
//!
//! One element, keyed `<key>`.

use rune::{Color, El, LiveText, text};

use crate::foundations::{TextRole, Theme, Tone};

/// Seconds in a minute and in an hour.
const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;

/// The digit a face measures its room with: every digit stands for the widest one.
const WIDEST_DIGIT: char = '8';
/// The least room a face is built with: `mm:ss`, so a clock under an hour never clips, and a
/// face built before its text is set is not empty.
const LEAST_ROOM: &str = "88:88";

/// `secs` as a clock: `m:ss` under an hour (`0:05`, `12:34`), `h:mm:ss` from one (`1:00:00`,
/// `100:00:00`).
pub fn clock_text(secs: u64) -> String {
    let (hours, minutes, seconds) = (secs / HOUR, secs % HOUR / MINUTE, secs % MINUTE);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

/// `shown` with each digit as the widest, the text a face is as wide as.
fn room_for(shown: &str) -> String {
    shown.chars().map(|c| if c.is_ascii_digit() { WIDEST_DIGIT } else { c }).collect()
}

/// `LiveTimer::new("recording", &clock).label("Recording time").build(t)`: `clock` is the
/// app's [`LiveText`].
pub struct LiveTimer {
    key: String,
    live: LiveText,
    role: TextRole,
    tone: Option<Tone>,
    label: Option<String>,
    max_secs: Option<u64>,
}

impl LiveTimer {
    pub fn new(key: impl Into<String>, live: &LiveText) -> Self {
        Self { key: key.into(), live: live.clone(), role: TextRole::Clock, tone: None, label: None, max_secs: None }
    }

    /// The face's type: [`TextRole::Clock`] by default; digits are tabular whichever it is.
    pub fn role(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    /// The ink: the role's usual ink by default; a tone when the time means something (the
    /// last seconds of a countdown, in the danger tone).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// The accessible name ("Recording time"). Without it the timer reads as its time.
    pub fn label(mut self, name: impl Into<String>) -> Self {
        self.label = Some(name.into());
        self
    }

    /// The longest the clock gets, so the face has room for it from the start and a tick across
    /// an hour (`59:59` to `1:00:00`) needs no rebuild. Without it the face is as wide as `mm:ss`
    /// or the text it is built with, whichever is wider: a clock that may reach an hour or more
    /// from less must say so here, or clip its longer text.
    ///
    /// A smaller maximum never narrows the face below what the default reserves.
    pub fn max_secs(mut self, secs: u64) -> Self {
        self.max_secs = Some(secs);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let mut room = room_for(&self.live.get());
        let most = self.max_secs.map(|s| room_for(&clock_text(s)));
        for wider in std::iter::once(LEAST_ROOM.to_owned()).chain(most) {
            if wider.chars().count() > room.chars().count() {
                room = wider;
            }
        }
        let ink: Color = self.tone.map_or_else(|| t.ink(self.role), |tone| t.tone(tone).fg);
        let face = text(room).key(self.key).font(t.tabular(t.font(self.role))).color(ink).live_text(&self.live).role("timer");
        match self.label {
            Some(name) => face.label(name),
            None => face,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use rune::{Cx, Env, Runtime, col};

    use super::*;
    use crate::elements::testing::{a11y, both, info};

    #[test]
    fn typography_live_timer_clock_text_is_m_ss_under_an_hour_and_h_mm_ss_from_one() {
        let table = [
            (0, "0:00"),
            (5, "0:05"),
            (59, "0:59"),
            (60, "1:00"),
            (754, "12:34"),
            (3599, "59:59"),
            (3600, "1:00:00"),
            (3723, "1:02:03"),
            (36_000, "10:00:00"),
            (360_000, "100:00:00"),
        ];
        for (secs, shown) in table {
            assert_eq!(clock_text(secs), shown, "{secs} s");
        }
        assert_eq!(clock_text(u64::MAX).matches(':').count(), 2, "even the largest value is a clock");
    }

    #[test]
    fn typography_live_timer_room_is_the_widest_digits_in_the_texts_shape() {
        for (shown, room) in [("0:01", "8:88"), ("12:34", "88:88"), ("1:02:03", "8:88:88"), ("", "")] {
            assert_eq!(room_for(shown), room, "{shown:?}");
        }
    }

    /// A window with the app's clock in it, and a count of how often its view was built.
    struct Demo {
        t: Theme<'static>,
        live: LiveText,
        builds: Cell<u32>,
        max: Option<u64>,
        label: Option<&'static str>,
    }

    fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
        s.builds.set(s.builds.get() + 1);
        let mut timer = LiveTimer::new("timer", &s.live);
        if let Some(max) = s.max {
            timer = timer.max_secs(max);
        }
        if let Some(label) = s.label {
            timer = timer.label(label);
        }
        col().items_start().child(timer.build(s.t))
    }

    fn mounted(t: Theme<'static>, secs: u64, max: Option<u64>, label: Option<&'static str>) -> Runtime<Demo> {
        mounted_text(t, &clock_text(secs), max, label)
    }

    /// A window whose clock holds `shown` when the view is built.
    fn mounted_text(t: Theme<'static>, shown: &str, max: Option<u64>, label: Option<&'static str>) -> Runtime<Demo> {
        let demo = Demo { t, live: LiveText::new(shown), builds: Cell::new(0), max, label };
        let mut rt = Runtime::new(demo, view, (480.0, 360.0), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn typography_live_timer_a_tick_repaints_without_rebuilding_the_view() {
        for t in both() {
            let mut rt = mounted(t, 1, None, None);
            let builds = rt.state.builds.get();
            assert_eq!(info(&rt, "timer").text.as_deref(), Some("0:01"));
            rt.state.live.set(clock_text(2));
            rt.frame(0.0);
            assert_eq!(info(&rt, "timer").text.as_deref(), Some("0:02"), "the new second is drawn");
            assert_eq!(rt.state.builds.get(), builds, "and no view was built for it");
        }
    }

    #[test]
    fn typography_live_timer_holds_its_width_from_0_01_to_0_59() {
        for t in both() {
            let (first, last) = (mounted(t, 1, None, None), mounted(t, 59, None, None));
            let (a, b) = (info(&first, "timer").rect, info(&last, "timer").rect);
            assert!(a[2] > 0.0, "it has a width");
            assert_eq!((a[2], a[3]), (b[2], b[3]), "0:01 and 0:59 take the same box");
            let mut ticking = mounted(t, 1, None, None);
            ticking.state.live.set("0:59");
            ticking.frame(0.0);
            assert_eq!(info(&ticking, "timer").rect, a, "a tick does not move or resize it");
        }
    }

    fn width_of(rt: &Runtime<Demo>) -> f32 {
        info(rt, "timer").rect[2]
    }

    #[test]
    fn typography_live_timer_by_default_never_clips_under_an_hour() {
        for t in both() {
            let (short, long) = (mounted(t, 5, None, None), mounted(t, 754, None, None));
            assert_eq!(width_of(&short), width_of(&long), "m:ss is built as wide as mm:ss");
            let mut ticking = mounted(t, 599, None, None);
            let nine_fifty_nine = width_of(&ticking);
            ticking.state.live.set(clock_text(600));
            ticking.frame(0.0);
            assert_eq!(info(&ticking, "timer").text.as_deref(), Some("10:00"));
            assert_eq!(width_of(&ticking), nine_fifty_nine, "9:59 to 10:00 holds the width");
            assert_eq!(nine_fifty_nine, width_of(&mounted(t, 600, None, None)), "and it is the width of 10:00");
        }
    }

    #[test]
    fn typography_live_timer_an_empty_text_still_reserves_mm_ss() {
        for t in both() {
            let empty = mounted_text(t, "", None, None);
            assert!(width_of(&empty) > 0.0, "the face has a width");
            assert_eq!(width_of(&empty), width_of(&mounted(t, 754, None, None)), "that of mm:ss");
        }
    }

    #[test]
    fn typography_live_timer_max_secs_covers_the_hour() {
        for t in both() {
            let mut ticking = mounted(t, 3599, Some(3600), None);
            let before = width_of(&ticking);
            ticking.state.live.set(clock_text(3600));
            ticking.frame(0.0);
            assert_eq!(width_of(&ticking), before, "59:59 to 1:00:00 holds the width");
            assert_eq!(before, width_of(&mounted(t, 3600, None, None)), "it is that of h:mm:ss");
            assert!(before > width_of(&mounted(t, 3599, None, None)), "wider than what an hour-less timer reserves");
        }
    }

    #[test]
    fn typography_live_timer_reserves_the_widest_shape_it_may_reach() {
        for t in both() {
            let long = mounted(t, 754, None, None);
            let hour = mounted(t, 5, Some(3600), None);
            let hours = mounted(t, 3723, None, None);
            assert_eq!(info(&hour, "timer").rect[2], info(&hours, "timer").rect[2], "m:ss with room to reach h:mm:ss is as wide as it");
            let low = mounted(t, 754, Some(60), None);
            assert_eq!(info(&low, "timer").rect[2], info(&long, "timer").rect[2], "a smaller maximum never narrows it");
        }
    }

    #[test]
    fn typography_live_timer_is_a_timer_named_by_its_label_or_its_time() {
        for t in both() {
            let named = mounted(t, 754, None, Some("Recording time"));
            let node = a11y(&named, "timer").expect("in the accessibility tree");
            assert_eq!((node["role"].as_str(), node["name"].as_str()), (Some("timer"), Some("Recording time")));
            assert_eq!(info(&named, "timer").role, "timer");
            let bare = mounted(t, 754, None, None);
            let node = a11y(&bare, "timer").expect("in the accessibility tree");
            assert_eq!(node["role"].as_str(), Some("timer"));
            assert!(node.to_string().contains("12:34"), "it reads as its time: {node}");
        }
    }

    #[test]
    fn typography_live_timer_draws_in_the_roles_type_and_ink_or_a_tone() {
        fn toned(s: &Demo, _: &mut Cx<Demo>) -> El {
            col().items_start().child(LiveTimer::new("timer", &s.live).role(TextRole::Title).tone(Tone::Danger).build(s.t))
        }
        for t in both() {
            let plain = mounted(t, 5, None, None);
            assert_eq!(info(&plain, "timer").text_color, Some(t.ink(TextRole::Clock)));
            let mut rt = Runtime::new(
                Demo { t, live: LiveText::new("0:05"), builds: Cell::new(0), max: None, label: None },
                toned,
                (480.0, 360.0),
                Env::new(t.dark(), 2.0),
            );
            rt.frame(0.0);
            assert_eq!(info(&rt, "timer").text_color, Some(t.tone(Tone::Danger).fg));
            assert!(info(&rt, "timer").rect[3] > info(&plain, "timer").rect[3] - 0.01, "a larger role is not shorter");
        }
    }
}
