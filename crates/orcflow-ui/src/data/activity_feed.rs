//! ActivityFeed: what happened, day by day, newest first (hex's What's new and Activity).
//!
//! ```ignore
//! ActivityFeed::new("feed", today)
//!     .event(ActivityEvent::new(today, "Exported the report").meta("report.pdf").time("09:41").icon(&icons::FILE_DOCUMENT))
//!     .event(ActivityEvent::new(today - 1, "Signed in").meta("From Lisbon").time("18:02"))
//!     .build(t)
//! ```
//!
//! - **Days**: the app passes `today` and each event's `day`, both days since 1970-01-01 in its
//!   own calendar (see [`relative_day`]); the feed reads no clock. Events are grouped by day,
//!   the newest day first; within a day they keep the order given. Each group has a
//!   [`GroupHeading`] reading [`relative_day`]`(day, today).text()` (Today, Yesterday, a
//!   weekday, a date); the first group sits close under what is above it.
//! - **Row**: an optional [`IconTile`] ([`TILE_SM`], neutral or in the event's
//!   [`tone`](ActivityEvent::tone)), the title ([`TextRole::Row`], wrapping) with its time
//!   trailing (tabular, faint), and the meta line under the title (muted, wrapping). A row is
//!   at least `t.metrics().item_h` tall.
//! - **Accessibility**: the whole is a `group` named "Activity"; each day is a `list` named by
//!   its heading, its rows `listitem`s named by their title and described by their meta and
//!   time. The icon and texts are hidden from the tree.
//!
//! Keyed `<key>`; a day `<key>-day-<n>` (n the day number) with `-heading-<n>` and `-list-<n>`;
//! rows `<key>-event-<i>` (i is the event's place in the order given, whatever its day) with
//! `-icon-<i>`, `-title-<i>`, `-meta-<i>` and `-time-<i>`.

use std::collections::BTreeMap;

use rune::{El, Icon, TextStyle, col, row};

use super::group_heading::{GroupHeading, relative_day};
use crate::elements::icon_tile::{IconTile, TILE_SM};
use crate::foundations::{SPACE, TextRole, Theme, Tone};

/// An icon tile to the text.
const ICON_GAP: f32 = SPACE.md;
/// The title to its time.
const TITLE_GAP: f32 = SPACE.sm;
/// A title's line to the meta under it.
const META_GAP: f32 = SPACE.xxs;
/// Above and below a row's content.
const ROW_PY: f32 = SPACE.sm;

/// One thing that happened, on a day.
pub struct ActivityEvent {
    day: i64,
    title: String,
    meta: Option<String>,
    time: Option<String>,
    icon: Option<&'static Icon>,
    tone: Option<Tone>,
}

impl ActivityEvent {
    /// `ActivityEvent::new(day, "Exported the report")`: `day` counts days since 1970-01-01.
    pub fn new(day: i64, title: impl Into<String>) -> Self {
        Self { day, title: title.into(), meta: None, time: None, icon: None, tone: None }
    }

    /// A muted line under the title: where, who, what.
    pub fn meta(mut self, meta: impl Into<String>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// The time of day ("09:41"), as the app formats it.
    pub fn time(mut self, time: impl Into<String>) -> Self {
        self.time = Some(time.into());
        self
    }

    /// An icon tile leading the row.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Tints the icon tile with a tone (a failure, a success) instead of the neutral layer.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// What assistive technology adds to the title: the meta, then the time.
    fn description(&self) -> Option<String> {
        match (&self.meta, &self.time) {
            (Some(m), Some(t)) => Some(format!("{m}, {t}")),
            (Some(x), None) | (None, Some(x)) => Some(x.clone()),
            (None, None) => None,
        }
    }
}

/// `ActivityFeed::new("feed", today).event(ActivityEvent::new(today, "Signed in")).build(t)`.
pub struct ActivityFeed {
    key: String,
    today: i64,
    events: Vec<ActivityEvent>,
}

impl ActivityFeed {
    /// The feed keyed `key`, on the day numbered `today`.
    pub fn new(key: impl Into<String>, today: i64) -> Self {
        Self { key: key.into(), today, events: Vec::new() }
    }

    pub fn event(mut self, event: ActivityEvent) -> Self {
        self.events.push(event);
        self
    }

    pub fn events(mut self, events: impl IntoIterator<Item = ActivityEvent>) -> Self {
        self.events.extend(events);
        self
    }

    pub fn build(self, t: Theme) -> El {
        // Day by day: the BTreeMap orders the days, the Vec keeps each day's own order.
        let mut days = BTreeMap::<i64, Vec<(usize, ActivityEvent)>>::new();
        for (i, event) in self.events.into_iter().enumerate() {
            days.entry(event.day).or_default().push((i, event));
        }
        let mut feed = col().key(self.key.clone()).role("group").label(orcflow_i18n::t!("data.activity")).w_full();
        for (n, (day, events)) in days.into_iter().rev().enumerate() {
            let label = relative_day(day, self.today).text();
            let mut list = col().key(format!("{}-list-{day}", self.key)).role("list").label(label.clone()).w_full();
            for (i, event) in events {
                list = list.child(event_row(t, &self.key, i, event));
            }
            let heading = GroupHeading::new(format!("{}-heading-{day}", self.key), label).first(n == 0).build(t);
            feed = feed.child(col().key(format!("{}-day-{day}", self.key)).w_full().child(heading).child(list));
        }
        feed
    }
}

/// A style's line height: its own, or the 1.25 × size the text falls back on.
fn line_height(s: TextStyle) -> f32 {
    if s.line_height > 0.0 { s.line_height } else { s.size * 1.25 }
}

fn event_row(t: Theme, key: &str, i: usize, event: ActivityEvent) -> El {
    let part = |name: &str| format!("{key}-{name}-{i}");
    let title_line = line_height(t.font(TextRole::Row));
    let mut head = row()
        .w_full()
        .gap(TITLE_GAP)
        .items_start()
        .child(t.typeset(TextRole::Row, event.title.clone()).key(part("title")).grow(1.0).min_w(0.0).wrap().a11y_hidden());
    if let Some(time) = &event.time {
        let meta = t.tabular(t.font(TextRole::Meta));
        head = head.child(
            t.typeset(TextRole::Meta, time.clone())
                .key(part("time"))
                .font(meta)
                .color(t.faint())
                .pt((title_line - line_height(meta)) / 2.0)
                .a11y_hidden(),
        );
    }
    let mut body = col().grow(1.0).min_w(0.0).gap(META_GAP).child(head);
    if let Some(meta) = &event.meta {
        body = body.child(t.typeset(TextRole::Description, meta.clone()).key(part("meta")).wrap().a11y_hidden());
    }
    let mut line =
        row().key(part("event")).role("listitem").label(event.title.clone()).w_full().min_h(t.metrics().item_h).py(ROW_PY).gap(ICON_GAP).center_y();
    if let Some(description) = event.description() {
        line = line.description(description);
    }
    if let Some(icon) = event.icon {
        let mut tile = IconTile::new(icon).size(TILE_SM);
        if let Some(tone) = event.tone {
            tile = tile.tone(tone);
        }
        line = line.child(tile.build(t).key(part("icon")));
    }
    line.child(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info, mount};
    use crate::icons;

    /// 2026-12-06, a Sunday.
    const TODAY: i64 = 20_793;

    fn feed(t: Theme<'static>) -> El {
        // Out of order on purpose: the feed sorts the days and keeps each day's own order.
        ActivityFeed::new("f", TODAY)
            .event(ActivityEvent::new(TODAY - 2, "Updated the plan").time("11:00"))
            .event(ActivityEvent::new(TODAY, "Exported the report").meta("report.pdf").time("09:41").icon(&icons::FILE_DOCUMENT))
            .event(ActivityEvent::new(TODAY - 9, "Created the project").time("08:00").icon(&icons::FOLDER).tone(Tone::Success))
            .event(ActivityEvent::new(TODAY, "Signed in").meta("From Lisbon, the second line of a long note that wraps").time("08:15"))
            .event(ActivityEvent::new(TODAY - 1, "Invited a teammate").time("18:02"))
            .build(t)
            .w(360.0)
    }

    fn none(t: Theme<'static>) -> El {
        ActivityFeed::new("f", TODAY).build(t)
    }

    fn y(rt: &rune::Runtime<crate::elements::testing::Mounted>, key: &str) -> f32 {
        info(rt, key).rect[1]
    }

    #[test]
    fn data_activity_feed_groups_by_day_newest_first_under_relative_day_headings() {
        let rt = mount(both()[0], feed);
        let days = [TODAY, TODAY - 1, TODAY - 2, TODAY - 9];
        let names: Vec<_> = days
            .iter()
            .map(|d| {
                let node = a11y(&rt, &format!("f-heading-{d}")).unwrap_or_default();
                assert_eq!((node["role"].as_str(), node["level"].as_u64()), (Some("heading"), Some(3)), "{node}");
                node["name"].as_str().unwrap_or_default().to_owned()
            })
            .collect();
        assert_eq!(names, ["Today", "Yesterday", "Friday", "Nov 27"]);
        assert!(days.windows(2).all(|w| y(&rt, &format!("f-day-{}", w[0])) < y(&rt, &format!("f-day-{}", w[1]))), "newest day on top");
        assert_eq!(rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("f-day-"))).count(), 4, "one group per day");
    }

    #[test]
    fn data_activity_feed_events_keep_their_own_order_within_a_day() {
        let rt = mount(both()[0], feed);
        // Input 1 ("Exported") was given before input 3 ("Signed in"), both today.
        assert!(y(&rt, "f-event-1") < y(&rt, "f-event-3"));
        let (heading, a, b) = (info(&rt, &format!("f-heading-{TODAY}")), info(&rt, "f-event-1"), info(&rt, "f-event-3"));
        assert!(heading.rect[1] + heading.rect[3] <= a.rect[1] && a.rect[1] + a.rect[3] <= b.rect[1], "heading, then its rows in order");
        let yesterday = info(&rt, &format!("f-heading-{}", TODAY - 1));
        assert!(b.rect[1] + b.rect[3] <= yesterday.rect[1], "the next group follows the last row");
    }

    #[test]
    fn data_activity_feed_names_the_whole_each_day_and_each_row_once() {
        let rt = mount(both()[0], feed);
        let all = a11y(&rt, "f").unwrap_or_default();
        assert_eq!((all["role"].as_str(), all["name"].as_str()), (Some("group"), Some("Activity")), "{all}");
        let list = a11y(&rt, &format!("f-list-{}", TODAY - 1)).unwrap_or_default();
        assert_eq!((list["role"].as_str(), list["name"].as_str()), (Some("list"), Some("Yesterday")), "{list}");
        let row = a11y(&rt, "f-event-1").unwrap_or_default();
        assert_eq!((row["role"].as_str(), row["name"].as_str()), (Some("list-item"), Some("Exported the report")), "{row}");
        assert_eq!(row["description"], "report.pdf, 09:41", "{row}");
        assert_eq!(a11y(&rt, "f-event-0").unwrap_or_default()["description"], "11:00", "no meta, only the time");
        for hidden in ["icon-1", "title-1", "meta-1", "time-1"] {
            assert!(a11y(&rt, &format!("f-{hidden}")).is_none(), "{hidden} is out of the tree");
        }
    }

    #[test]
    fn data_activity_feed_a_row_is_an_optional_icon_tile_title_meta_and_a_trailing_time() {
        for t in both() {
            let rt = mount(t, feed);
            let (row, icon, title, meta, time) =
                (info(&rt, "f-event-1"), info(&rt, "f-icon-1"), info(&rt, "f-title-1"), info(&rt, "f-meta-1"), info(&rt, "f-time-1"));
            assert_eq!((icon.rect[2], icon.rect[3], icon.fill), (TILE_SM, TILE_SM, t.k.c.layer_02), "a neutral small tile");
            assert!(icon.rect[0] + icon.rect[2] <= title.rect[0], "the tile leads");
            assert_eq!((meta.rect[0], meta.text_color), (title.rect[0], Some(t.muted())));
            assert!(meta.rect[1] >= title.rect[1] + title.rect[3], "the meta is under the title");
            assert_eq!(time.rect[0] + time.rect[2], row.rect[0] + row.rect[2], "the time trails");
            assert_eq!((title.text_color, time.text_color), (Some(t.text()), Some(t.faint())));
            assert!(row.rect[3] >= t.metrics().item_h);
            assert_eq!(info(&rt, "f-icon-2").fill, t.tone(Tone::Success).bg, "a toned tile");
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("f-icon-0")), "no icon, no tile");
            assert_eq!(info(&rt, "f-title-0").rect[0], info(&rt, "f-event-0").rect[0], "without a tile the title starts at the edge");
        }
    }

    #[test]
    fn data_activity_feed_no_events_is_an_empty_named_group() {
        let rt = mount(both()[0], none);
        assert_eq!(info(&rt, "f").role, "group");
        assert!(rt.elements().iter().all(|e| !e.key.as_deref().is_some_and(|k| k.starts_with("f-"))));
    }
}
