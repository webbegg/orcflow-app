//! Timeline: dated events down a rail, a tone dot each.
//!
//! ```ignore
//! Timeline::new("history")
//!     .event(TimelineEvent::new("Deployed to production").time("2m ago").tone(Tone::Success))
//!     .event(TimelineEvent::new("Build failed").time("1h ago").detail("Exit code 2").tone(Tone::Danger))
//!     .event(TimelineEvent::new("Branch created").time("Yesterday"))
//!     .build(t)
//! ```
//!
//! - **Event**: a [`StatusDot`](crate::elements::status::StatusDot) in the event's tone, then
//!   its title ([`TextRole::Row`], wrapping) with its time trailing (tabular, faint), and the
//!   detail under them (muted, wrapping). The dot sits on the title's first line.
//! - **Rail**: a `t.hair` wide line in the strong border (a quieter one vanishes between dots) joins each dot to the next one down. It runs
//!   from just under its dot to just over the next, so the last event has none. Events are
//!   listed as given (newest first, or oldest first: the app decides).
//! - **Accessibility**: the whole is a `list` named "Timeline"; each event is a `listitem`
//!   named by its title and described by its time and detail. The dot, rail and texts are
//!   hidden from the tree.
//!
//! Keyed `<key>`; events `<key>-event-<i>` with `-dot-<i>`, `-rail-<i>` (under dot `i`),
//! `-title-<i>`, `-time-<i>` and `-detail-<i>`.

use rune::{El, col, el, row};

use crate::elements::status::{DOT, StatusDot};
use crate::foundations::{SPACE, TextRole, Theme, Tone};

/// The dot's column to the event's text.
const RAIL_GAP: f32 = SPACE.md;
/// Between one event's text and the next dot, which the rail crosses.
const EVENT_GAP: f32 = SPACE.md;
/// A rail's distance from the dots it joins.
const RAIL_INSET: f32 = SPACE.xxs;
/// The title to its time.
const TITLE_GAP: f32 = SPACE.sm;
/// The title's line to the detail under it.
const DETAIL_GAP: f32 = SPACE.xxs;

/// One thing that happened.
pub struct TimelineEvent {
    title: String,
    time: Option<String>,
    detail: Option<String>,
    tone: Tone,
}

impl TimelineEvent {
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), time: None, detail: None, tone: Tone::Neutral }
    }

    /// When: "2m ago", "09:41", as the app formats it.
    pub fn time(mut self, time: impl Into<String>) -> Self {
        self.time = Some(time.into());
        self
    }

    /// A muted line (or several, it wraps) under the title.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The dot's tone (default neutral). The title says the same in words.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// What assistive technology adds to the title: the time, then the detail.
    fn description(&self) -> Option<String> {
        joined(self.time.as_deref(), self.detail.as_deref())
    }
}

/// `Timeline::new("history").event(TimelineEvent::new("Deployed").time("2m ago")).build(t)`.
pub struct Timeline {
    key: String,
    events: Vec<TimelineEvent>,
}

impl Timeline {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), events: Vec::new() }
    }

    pub fn event(mut self, event: TimelineEvent) -> Self {
        self.events.push(event);
        self
    }

    pub fn events(mut self, events: impl IntoIterator<Item = TimelineEvent>) -> Self {
        self.events.extend(events);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let last = self.events.len().saturating_sub(1);
        let mut list = col().key(self.key.clone()).role("list").label(orcflow_i18n::t!("data.timeline")).w_full();
        for (i, event) in self.events.into_iter().enumerate() {
            list = list.child(event_row(t, &self.key, i, i < last, event));
        }
        list
    }
}

/// `a, b`, either alone, or nothing: an event's description from its parts.
pub(super) fn joined(a: Option<&str>, b: Option<&str>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) => Some(format!("{a}, {b}")),
        (Some(x), None) | (None, Some(x)) => Some(x.to_owned()),
        (None, None) => None,
    }
}

/// An event's first line: its wrapping `title`, and its tabular `time` at the end centred on
/// the title's first line; keyed `title_key` and `time_key`, both hidden (the row is named).
/// The timeline's and the activity feed's events share it.
pub(super) fn event_head(t: Theme, title: &str, title_key: String, time: Option<&str>, time_key: String) -> El {
    let head =
        row().w_full().gap(TITLE_GAP).items_start().child(t.typeset(TextRole::Row, title).key(title_key).grow(1.0).min_w(0.0).wrap().a11y_hidden());
    let Some(time) = time else { return head };
    let meta = t.tabular(t.font(TextRole::Meta));
    let top = (t.font(TextRole::Row).line_px() - meta.line_px()) / 2.0;
    head.child(t.typeset(TextRole::Meta, time).key(time_key).font(meta).color(t.faint()).pt(top).a11y_hidden())
}

fn event_row(t: Theme, key: &str, i: usize, rail: bool, event: TimelineEvent) -> El {
    let part = |name: &str| format!("{key}-{name}-{i}");
    let dot = StatusDot::new(event.tone).build(t).key(part("dot")).mt((t.font(TextRole::Row).line_px() - DOT) / 2.0);
    let mut track = col().w(DOT).items_center().a11y_hidden().child(dot);
    if rail {
        track = track.child(el().key(part("rail")).w(t.hair).grow(1.0).mt(RAIL_INSET).mb(RAIL_INSET).fill(t.k.c.border_strong));
    }
    let head = event_head(t, &event.title, part("title"), event.time.as_deref(), part("time"));
    let mut body = col().grow(1.0).min_w(0.0).gap(DETAIL_GAP).child(head);
    if let Some(detail) = &event.detail {
        body = body.child(t.typeset(TextRole::Description, detail.clone()).key(part("detail")).wrap().a11y_hidden());
    }
    if rail {
        body = body.pb(EVENT_GAP);
    }
    let mut item =
        row().key(part("event")).role("listitem").label(event.title.clone()).w_full().gap(RAIL_GAP).items_stretch().child(track).child(body);
    if let Some(description) = event.description() {
        item = item.description(description);
    }
    item
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info, mount};

    fn three(t: Theme<'static>) -> El {
        Timeline::new("tl")
            .event(TimelineEvent::new("Deployed to production").time("2m ago").tone(Tone::Success))
            .event(
                TimelineEvent::new("Build failed")
                    .time("1h ago")
                    .detail("Exit code 2 after the tests ran for a good while, so this wraps")
                    .tone(Tone::Danger),
            )
            .event(TimelineEvent::new("Branch created"))
            .build(t)
            .w(300.0)
    }

    fn one(t: Theme<'static>) -> El {
        Timeline::new("tl").event(TimelineEvent::new("Only")).build(t)
    }

    fn none(t: Theme<'static>) -> El {
        Timeline::new("tl").build(t)
    }

    #[test]
    fn data_timeline_is_a_named_list_of_items_named_by_title_and_described_by_time_and_detail() {
        let rt = mount(both()[0], three);
        let list = a11y(&rt, "tl").unwrap_or_default();
        assert_eq!((list["role"].as_str(), list["name"].as_str()), (Some("list"), Some("Timeline")), "{list}");
        let event = a11y(&rt, "tl-event-1").unwrap_or_default();
        assert_eq!((event["role"].as_str(), event["name"].as_str()), (Some("list-item"), Some("Build failed")), "{event}");
        assert!(event["description"].as_str().is_some_and(|d| d.starts_with("1h ago, Exit code 2")), "{event}");
        assert_eq!(a11y(&rt, "tl-event-0").unwrap_or_default()["description"], "2m ago");
        assert!(a11y(&rt, "tl-event-2").unwrap_or_default().get("description").is_none(), "nothing to add");
        for hidden in ["dot-0", "rail-0", "title-1", "time-1", "detail-1"] {
            assert!(a11y(&rt, &format!("tl-{hidden}")).is_none(), "{hidden} is out of the tree");
        }
        assert_eq!(info(&rt, "tl-event-0").role, "listitem");
    }

    #[test]
    fn data_timeline_each_dot_is_in_its_tones_ink_on_one_column() {
        for t in both() {
            let rt = mount(t, three);
            let dots: Vec<_> = (0..3).map(|i| info(&rt, &format!("tl-dot-{i}"))).collect();
            assert_eq!([dots[0].fill, dots[1].fill, dots[2].fill], [t.tone(Tone::Success).fg, t.tone(Tone::Danger).fg, t.tone(Tone::Neutral).fg]);
            assert!(dots.iter().all(|d| d.rect[0] == dots[0].rect[0] && d.rect[2] == DOT && d.rect[3] == DOT), "one column of 8 pt dots");
            assert!(dots[0].rect[1] < dots[1].rect[1] && dots[1].rect[1] < dots[2].rect[1], "in the order given");
        }
    }

    #[test]
    fn data_timeline_a_rail_joins_each_dot_to_the_next_and_the_last_has_none() {
        for t in both() {
            let rt = mount(t, three);
            for i in 0..2 {
                let (dot, rail, next) =
                    (info(&rt, &format!("tl-dot-{i}")), info(&rt, &format!("tl-rail-{i}")), info(&rt, &format!("tl-dot-{}", i + 1)));
                assert_eq!((rail.rect[2], rail.fill), (t.hair, t.k.c.border_strong), "a hairline in the strong border");
                assert_eq!(rail.rect[0] + rail.rect[2] / 2.0, dot.rect[0] + dot.rect[2] / 2.0, "down the dots' middle");
                let dot_top = (t.font(TextRole::Row).line_px() - DOT) / 2.0;
                assert_eq!(rail.rect[1], dot.rect[1] + dot.rect[3] + RAIL_INSET, "just under its dot");
                assert_eq!(next.rect[1] - (rail.rect[1] + rail.rect[3]), RAIL_INSET + dot_top, "just over the next");
            }
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("tl-rail-2")), "the last event has no rail");
        }
        let rt = mount(both()[0], one);
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("tl-rail-0")), "nor does a lone event");
        let rt = mount(both()[0], none);
        assert_eq!(info(&rt, "tl").role, "list");
    }

    #[test]
    fn data_timeline_the_dot_sits_on_the_titles_first_line_and_the_time_trails() {
        for t in both() {
            let rt = mount(t, three);
            let (dot, title, time, event) = (info(&rt, "tl-dot-1"), info(&rt, "tl-title-1"), info(&rt, "tl-time-1"), info(&rt, "tl-event-1"));
            let line = t.font(TextRole::Row).line_px();
            assert_eq!(dot.rect[1] + DOT / 2.0, title.rect[1] + line / 2.0, "centred on the first line");
            assert_eq!(time.rect[0] + time.rect[2], event.rect[0] + event.rect[2], "the time is at the trailing edge");
            assert_eq!((title.text_color, time.text_color), (Some(t.text()), Some(t.faint())));
            let detail = info(&rt, "tl-detail-1");
            assert_eq!((detail.rect[0], detail.text_color), (title.rect[0], Some(t.muted())));
            assert!(detail.rect[1] >= title.rect[1] + title.rect[3], "the detail is under the title");
        }
    }
}
