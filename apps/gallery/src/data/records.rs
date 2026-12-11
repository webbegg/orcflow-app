//! Records.
//!
//! DescriptionList shows a record's facts wide (a key column, every value at one x) and narrow
//! (each value under its key; the page says when). StatTiles and StatStrip show the same six
//! numbers three to a row and in one divided row. Timeline draws events on a rail with a tone
//! dot each, and ActivityFeed groups events by day under their headings, over a fixed `today`
//! so the headings (Today, Yesterday, a date) read the same on every run. Nothing here
//! presses: the pieces only draw what they are given.

use rune::{Cx, El, col, row};
use sleipnir_shell::App;
use sleipnir_ui::data::activity_feed::{ActivityEvent, ActivityFeed};
use sleipnir_ui::data::description_list::DescriptionList;
use sleipnir_ui::data::stat_strip::StatStrip;
use sleipnir_ui::data::stat_tiles::{Stat, StatTiles};
use sleipnir_ui::data::timeline::{Timeline, TimelineEvent};
use sleipnir_ui::elements::StatusPill;
use sleipnir_ui::foundations::{SPACE, Theme, Tone};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// The day the feed counts from: 2026-12-06, days since 1970-01-01.
const TODAY: i64 = 20_793;
/// The two columns of specimens: the wide pieces (facts, stats) and the narrow ones.
const WIDE_COLUMN_W: f32 = 480.0;
const NARROW_COLUMN_W: f32 = 260.0;
/// The narrow facts: a phone's width, so each value drops under its key.
const NARROW_FACTS_W: f32 = 220.0;
const FEED_W: f32 = 420.0;

fn facts(t: Theme, key: &str, narrow: bool, width: f32) -> El {
    DescriptionList::new(key)
        .row("Created", "Nov 29, 2026")
        .row("Location", "Documents / Reports / Quarterly")
        .row_el("Status", StatusPill::new("Ready").tone(Tone::Success).build(t))
        .narrow(narrow)
        .build(t)
        .w(width)
}

/// Sections stacked a section's room apart.
fn column(t: Theme, key: &str, width: f32, sections: Vec<El>) -> El {
    col().key(key.to_owned()).w(width).gap(t.metrics().section_gap).children(sections)
}

fn numbers() -> Vec<Stat> {
    vec![
        Stat::new("Dictations", "1,284"),
        Stat::new("Words", "48,902").delta("+12% this week").tone(Tone::Success),
        Stat::new("Time saved", "3h 20m"),
        Stat::new("Words per minute", "142"),
        Stat::new("Daily streak", "12"),
        Stat::new("Busiest hour", "10 AM"),
    ]
}

fn events(t: Theme) -> El {
    Timeline::new("timeline")
        .event(TimelineEvent::new("Deployed to production").time("2m ago").tone(Tone::Success))
        .event(TimelineEvent::new("Build failed").time("1h ago").detail("Two tests failed on main").tone(Tone::Danger))
        .event(TimelineEvent::new("Review requested").time("Yesterday").tone(Tone::Accent))
        .event(TimelineEvent::new("Branch created").time("Nov 29"))
        .build(t)
}

fn feed(t: Theme) -> El {
    ActivityFeed::new("feed", TODAY)
        .event(ActivityEvent::new(TODAY, "Exported the report").meta("report.pdf").time("09:41").icon(&icons::FILE_DOCUMENT))
        .event(ActivityEvent::new(TODAY, "Signed in").meta("From Lisbon").time("08:15").icon(&icons::LOCK))
        .event(ActivityEvent::new(TODAY - 1, "Build failed").meta("main, two tests").time("18:02").icon(&icons::WARNING).tone(Tone::Danger))
        .event(ActivityEvent::new(TODAY - 9, "Created the project").time("08:00").icon(&icons::FOLDER).tone(Tone::Success))
        .build(t)
        .w(FEED_W)
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let wide = column(
        t,
        "wide-column",
        WIDE_COLUMN_W,
        vec![
            section(t, "facts-section", "Description list", facts(t, "facts-wide", false, WIDE_COLUMN_W)),
            section(t, "tiles-section", "Stat tiles", StatTiles::new("stat-tiles").stats(numbers()).build(t)),
            section(t, "strip-section", "Stat strip", StatStrip::new("stat-strip").stats(numbers().into_iter().take(4)).build(t)),
        ],
    );
    let narrow = column(
        t,
        "narrow-column",
        NARROW_COLUMN_W,
        vec![
            section(t, "facts-narrow-section", "Narrow", facts(t, "facts-narrow", true, NARROW_FACTS_W)),
            section(t, "timeline-section", "Timeline", events(t)),
        ],
    );
    page(
        t,
        "records",
        "Records",
        "A record's facts, its stats as tiles and in a strip, and what happened, on a timeline and day by day.",
        vec![row().key("columns").gap(SPACE.xxl).items_start().child(wide).child(narrow), section(t, "feed-section", "Activity feed", feed(t))],
    )
}
