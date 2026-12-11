//! WhatsNew: dated entries grouped by day, newest first (hex's What's new).
//!
//! ```ignore
//! WhatsNew::new("news")
//!     .today(today)
//!     .entry(
//!         Entry::new("sounds", today, "Sounds")
//!             .icon(&icons::WAVEFORM)
//!             .detail("Preview the tones the app plays.")
//!             .action("Open", |s: &mut App, _: &mut Tx| s.open_sounds()),
//!     )
//!     .entry(Entry::new("dark", today - 1, "A darker theme"))
//!     .empty(EmptyState::new("news-none", &icons::INFO, "Nothing new yet").build(t))
//!     .build(t)
//! ```
//!
//! - **Days**: the app passes `today` and each entry's `day`, both days since 1970-01-01 in its
//!   own calendar (see [`relative_day`]); the feed reads no clock. Entries are grouped by day,
//!   the newest day first ([`by_day`]); within a day they keep the order given. Each group has
//!   a [`GroupHeading`] reading [`relative_day`]`(day, today).text()` (Today, Yesterday, a
//!   weekday, a date); the first group sits close under what is above it.
//! - **Entry**: a [`TILE`] icon tile, the title ([`TextRole::Row`]), the detail under it
//!   (muted, wrapping) and, trailing, an optional neutral button. The row is as tall as a
//!   described setting row, at least.
//! - **Empty**: with no entries the feed draws nothing but what [`WhatsNew::empty`] gives.
//! - **Accessibility**: the whole is a `list` named "What's new" (or the caller's
//!   [`label`](WhatsNew::label)); each day is a `group` named by its heading, its entries
//!   `listitem`s named by their title and described by their detail. The icon and the texts
//!   are hidden from the tree; the action is a named button inside its entry.
//!
//! Keyed `<key>`; a day `<key>-day-<n>` (n the day number) with `-heading-<n>`; an entry
//! `<key>-entry-<id>` with `-icon`, `-title`, `-detail` and `-action` after it
//! (`<key>-entry-<id>-action`), so no id the app picks can take a day's or a heading's key. Ids
//! are the app's; an id given twice keeps its first entry. As with every keyed part, an id that
//! ends in a part's name (`a-action` beside `a`) can meet another entry's part: keep ids plain.

use std::collections::BTreeMap;

use rune::{El, Icon, Tx, col, row};
use rune_kit::{Acts, Button, ButtonVariant};
use sleipnir_ui::data::group_heading::{GroupHeading, relative_day};
use sleipnir_ui::elements::icon_tile::IconTile;
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};
use sleipnir_ui::icons;

/// An entry's icon tile side (hex's 36 pt tile).
pub const TILE: f32 = 36.0;
/// The tile to the words beside it.
const TILE_GAP: f32 = SPACE.md;
/// The words to the action, and between the action's row and the next.
const ACTION_GAP: f32 = SPACE.lg;
/// A title to its detail.
const COPY_GAP: f32 = SPACE.xxs;
/// Above and below an entry's content.
const ROW_PY: f32 = SPACE.sm;

/// A labelled press and what it runs.
struct Act {
    label: String,
    acts: Acts,
}

/// One thing that is new, on a day.
pub struct Entry {
    id: String,
    day: i64,
    title: String,
    detail: Option<String>,
    icon: &'static Icon,
    action: Option<Act>,
}

impl Entry {
    /// `Entry::new("sounds", day, "Sounds")`: `id` keys the entry (unique in its feed), `day`
    /// counts days since 1970-01-01.
    pub fn new(id: impl Into<String>, day: i64, title: impl Into<String>) -> Self {
        Self { id: id.into(), day, title: title.into(), detail: None, icon: &icons::INFO, action: None }
    }

    /// The glyph on the tile (default: the info mark).
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = icon;
        self
    }

    /// A muted line under the title, wrapping. The entry's description.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// A button after the words (neutral), named by `label`, running `f` on press.
    pub fn action<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = Acts::new();
        acts.press_tx(f);
        self.action = Some(Act { label: label.into(), acts });
        self
    }
}

/// Groups `items` by day: the newest day first, each day's items in the order given. Pure.
pub fn by_day<T>(items: impl IntoIterator<Item = (i64, T)>) -> Vec<(i64, Vec<T>)> {
    let mut days = BTreeMap::<i64, Vec<T>>::new();
    for (day, item) in items {
        days.entry(day).or_default().push(item);
    }
    days.into_iter().rev().collect()
}

/// `WhatsNew::new("news").today(today).entry(Entry::new("id", day, "Title")).build(t)`.
pub struct WhatsNew {
    key: String,
    today: i64,
    label: Option<String>,
    entries: Vec<Entry>,
    empty: Option<El>,
}

impl WhatsNew {
    /// The feed keyed `key`. Set [`today`](Self::today) before building: it starts at day 0
    /// (1970-01-01).
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), today: 0, label: None, entries: Vec::new(), empty: None }
    }

    /// The day numbered `today` (days since 1970-01-01, in the app's calendar): what the day
    /// groups' headings are relative to.
    pub fn today(mut self, day: i64) -> Self {
        self.today = day;
        self
    }

    /// The list's accessible name (default "What's new").
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The next entry, unless one with its id is already in.
    pub fn entry(mut self, entry: Entry) -> Self {
        if self.entries.iter().all(|e| e.id != entry.id) {
            self.entries.push(entry);
        }
        self
    }

    pub fn entries(self, entries: impl IntoIterator<Item = Entry>) -> Self {
        entries.into_iter().fold(self, Self::entry)
    }

    /// What shows when there are no entries (an `EmptyState`, say). Without it, nothing does.
    pub fn empty(mut self, empty: El) -> Self {
        self.empty = Some(empty);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        if self.entries.is_empty() {
            return col().key(key).w_full().children(self.empty);
        }
        let label = self.label.unwrap_or_else(|| sleipnir_i18n::t!("blocks.feed.whats_new").to_owned());
        let mut feed = col().key(key.clone()).role("list").label(label).w_full();
        let days = by_day(self.entries.into_iter().map(|e| (e.day, e)));
        for (n, (day, entries)) in days.into_iter().enumerate() {
            let heading = relative_day(day, self.today).text();
            let mut group = col().key(format!("{key}-day-{day}")).role("group").label(heading.clone()).w_full();
            group = group.child(GroupHeading::new(format!("{key}-heading-{day}"), heading).first(n == 0).build(t));
            for entry in entries {
                group = group.child(entry_row(t, &key, entry));
            }
            feed = feed.child(group);
        }
        feed
    }
}

fn entry_row(t: Theme, key: &str, entry: Entry) -> El {
    let part = |name: &str| format!("{key}-entry-{}-{name}", entry.id);
    let m = t.metrics();
    let mut copy =
        col().grow(1.0).min_w(0.0).gap(COPY_GAP).child(t.typeset(TextRole::Row, entry.title.clone()).key(part("title")).wrap().a11y_hidden());
    let mut line = row()
        .key(format!("{key}-entry-{}", entry.id))
        .role("listitem")
        .label(entry.title.clone())
        .w_full()
        .min_h(m.row_h_described)
        .px(m.row_px)
        .py(ROW_PY)
        .gap(TILE_GAP)
        .center_y();
    if let Some(detail) = entry.detail {
        line = line.description(detail.clone());
        copy = copy.child(t.typeset(TextRole::Description, detail).key(part("detail")).wrap().a11y_hidden());
    }
    line = line.child(IconTile::new(entry.icon).size(TILE).build(t).key(part("icon"))).child(copy);
    if let Some(act) = entry.action {
        let button = Button::new(act.label).variant(ButtonVariant::Neutral).build(t.k);
        line = line.child(row().ml(ACTION_GAP - TILE_GAP).child(act.acts.apply(button, true).key(part("action"))));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleipnir_ui::elements::testing::{Mounted, a11y, both, click, info, inside, mount};

    /// 2026-12-06, a Sunday.
    const TODAY: i64 = 20_793;
    const LONG: &str = "A longer note about what changed, which runs past the width of the window and so wraps onto a second line.";

    fn feed(t: Theme<'static>) -> El {
        // Out of order on purpose: the feed sorts the days and keeps each day's own order.
        WhatsNew::new("n")
            .today(TODAY)
            .entry(Entry::new("plan", TODAY - 2, "Plans").icon(&icons::APPEARANCE))
            .entry(
                Entry::new("sounds", TODAY, "Sounds")
                    .icon(&icons::CODE)
                    .detail("Preview the tones.")
                    .action("Open", |s: &mut Mounted, _: &mut Tx| s.log.push("open-sounds")),
            )
            .entry(Entry::new("old", TODAY - 400, "Launch").detail(LONG))
            .entry(Entry::new("themes", TODAY, "Themes").action("Try", |s: &mut Mounted, _: &mut Tx| s.log.push("try-themes")))
            .entry(Entry::new("yesterday", TODAY - 1, "Keys"))
            .build(t)
            .w(440.0)
    }

    fn empty_with(t: Theme<'static>) -> El {
        WhatsNew::new("n").today(TODAY).empty(rune::el().key("none").size(20.0, 20.0)).build(t)
    }

    fn empty_without(t: Theme<'static>) -> El {
        WhatsNew::new("n").today(TODAY).build(t)
    }

    fn y(rt: &rune::Runtime<Mounted>, key: &str) -> f32 {
        info(rt, key).rect[1]
    }

    type Days = Vec<(i64, Vec<char>)>;

    #[test]
    fn blocks_whats_new_by_day_is_newest_first_and_stable() {
        let cases: [(&[(i64, char)], Days); 4] = [
            (&[], vec![]),
            (&[(3, 'a')], vec![(3, vec!['a'])]),
            (&[(1, 'a'), (3, 'b'), (2, 'c'), (3, 'd'), (1, 'e')], vec![(3, vec!['b', 'd']), (2, vec!['c']), (1, vec!['a', 'e'])]),
            (&[(-5, 'x'), (0, 'y')], vec![(0, vec!['y']), (-5, vec!['x'])]),
        ];
        for (items, want) in cases {
            assert_eq!(by_day(items.iter().copied()), want, "{items:?}");
        }
    }

    #[test]
    fn blocks_whats_new_groups_by_day_newest_first_under_relative_day_headings() {
        for t in both() {
            let rt = mount(t, feed);
            let days = [TODAY, TODAY - 1, TODAY - 2, TODAY - 400];
            let names: Vec<_> = days
                .iter()
                .map(|d| {
                    let node = a11y(&rt, &format!("n-heading-{d}")).unwrap_or_default();
                    assert_eq!((node["role"].as_str(), node["level"].as_u64()), (Some("heading"), Some(3)), "{node}");
                    node["name"].as_str().unwrap_or_default().to_owned()
                })
                .collect();
            assert_eq!(names, ["Today", "Yesterday", "Friday", "Nov 1, 2025"]);
            assert!(days.windows(2).all(|w| y(&rt, &format!("n-day-{}", w[0])) < y(&rt, &format!("n-day-{}", w[1]))), "newest day on top");
            let groups = rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("n-day-"))).count();
            assert_eq!(groups, 4, "one group per day");
        }
    }

    #[test]
    fn blocks_whats_new_entries_keep_their_order_within_a_day_under_their_heading() {
        let rt = mount(both()[0], feed);
        let (heading, a, b) = (info(&rt, &format!("n-heading-{TODAY}")), info(&rt, "n-entry-sounds"), info(&rt, "n-entry-themes"));
        assert!(heading.rect[1] + heading.rect[3] <= a.rect[1] && a.rect[1] + a.rect[3] <= b.rect[1], "heading, then its rows in order");
        let next = info(&rt, &format!("n-heading-{}", TODAY - 1));
        assert!(b.rect[1] + b.rect[3] <= next.rect[1], "the next group follows the last row");
        assert_eq!(inside(&rt, &format!("n-day-{TODAY}"), "n-entry-themes").key.as_deref(), Some("n-entry-themes"));
    }

    #[test]
    fn blocks_whats_new_a11y_is_a_named_list_of_headed_groups_of_described_items() {
        let rt = mount(both()[0], feed);
        let all = a11y(&rt, "n").unwrap_or_default();
        assert_eq!((all["role"].as_str(), all["name"].as_str()), (Some("list"), Some("What's new")), "{all}");
        let day = a11y(&rt, &format!("n-day-{}", TODAY - 1)).unwrap_or_default();
        assert_eq!((day["role"].as_str(), day["name"].as_str()), (Some("group"), Some("Yesterday")), "{day}");
        let item = a11y(&rt, "n-entry-sounds").unwrap_or_default();
        assert_eq!((item["role"].as_str(), item["name"].as_str()), (Some("list-item"), Some("Sounds")), "{item}");
        assert_eq!(item["description"], "Preview the tones.", "{item}");
        assert!(a11y(&rt, "n-entry-plan").is_some_and(|n| n.get("description").is_none()), "no detail, no description");
        for hidden in ["sounds-icon", "sounds-title", "sounds-detail"] {
            assert!(a11y(&rt, &format!("n-entry-{hidden}")).is_none(), "{hidden} is out of the tree");
        }
    }

    #[test]
    fn blocks_whats_new_any_id_keeps_clear_of_the_day_keys_and_a_repeat_is_dropped() {
        fn view(t: Theme<'static>) -> El {
            WhatsNew::new("n")
                .today(TODAY)
                .entry(Entry::new(format!("day-{TODAY}"), TODAY, "Looks like a day"))
                .entry(Entry::new(format!("heading-{TODAY}"), TODAY, "Looks like a heading"))
                .entry(Entry::new("twice", TODAY, "First"))
                .entry(Entry::new("twice", TODAY - 1, "Second"))
                .build(t)
        }
        let rt = mount(both()[0], view);
        let count = |key: &str| rt.elements().iter().filter(|e| e.key.as_deref() == Some(key)).count();
        for key in [format!("n-day-{TODAY}"), format!("n-heading-{TODAY}"), "n-entry-twice".to_owned()] {
            assert_eq!(count(&key), 1, "{key} once");
        }
        assert_eq!(info(&rt, &format!("n-day-{TODAY}")).role, "group", "the day's group, not an entry");
        assert_eq!(info(&rt, "n-entry-twice").label.as_deref(), Some("First"), "the first entry with an id wins");
        assert_eq!(count(&format!("n-day-{}", TODAY - 1)), 0, "the dropped repeat leaves no day behind");
    }

    #[test]
    fn blocks_whats_new_label_names_the_list() {
        fn view(t: Theme<'static>) -> El {
            WhatsNew::new("n").today(TODAY).label("Release notes").entry(Entry::new("a", TODAY, "A")).build(t)
        }
        let rt = mount(both()[1], view);
        assert_eq!(a11y(&rt, "n").unwrap_or_default()["name"], "Release notes");
    }

    #[test]
    fn blocks_whats_new_an_entry_is_a_tile_words_and_a_trailing_action() {
        for t in both() {
            let rt = mount(t, feed);
            let (row, tile, title, detail, action) = (
                info(&rt, "n-entry-sounds"),
                info(&rt, "n-entry-sounds-icon"),
                info(&rt, "n-entry-sounds-title"),
                info(&rt, "n-entry-sounds-detail"),
                info(&rt, "n-entry-sounds-action"),
            );
            assert_eq!((tile.rect[2], tile.rect[3], tile.fill), (TILE, TILE, t.k.c.layer_02), "a neutral 36 pt tile");
            assert!(tile.rect[0] + tile.rect[2] <= title.rect[0], "the tile leads");
            assert_eq!((detail.rect[0], detail.text_color, title.text_color), (title.rect[0], Some(t.muted()), Some(t.text())));
            assert!(detail.rect[1] >= title.rect[1] + title.rect[3], "the detail is under the title");
            assert!(action.rect[0] >= title.rect[0] + title.rect[2], "the action trails the words");
            assert!(action.rect[0] + action.rect[2] <= row.rect[0] + row.rect[2], "inside the row");
            assert!(row.rect[3] >= t.metrics().row_h_described);
            let tile_mid = tile.rect[1] + tile.rect[3] / 2.0;
            assert!((tile_mid - (row.rect[1] + row.rect[3] / 2.0)).abs() < 0.5, "the tile is centred on a one-line row");
        }
    }

    #[test]
    fn blocks_whats_new_a_long_detail_wraps_and_stays_in_the_row() {
        let rt = mount(both()[0], feed);
        let (row, detail, short) = (info(&rt, "n-entry-old"), info(&rt, "n-entry-old-detail"), info(&rt, "n-entry-sounds-detail"));
        assert!(detail.wrap);
        assert!(detail.rect[3] > short.rect[3] * 1.5, "a long detail takes several lines");
        assert!(detail.rect[0] + detail.rect[2] <= row.rect[0] + row.rect[2], "inside the row");
        assert!(row.rect[3] > info(&rt, "n-entry-sounds").rect[3], "and the row grows with it");
    }

    #[test]
    fn blocks_whats_new_actions_are_named_keyed_and_optional() {
        let mut rt = mount(both()[0], feed);
        let node = a11y(&rt, "n-entry-sounds-action").map(|n| (n["role"].clone(), n["name"].clone()));
        assert_eq!(node, Some(("button".into(), "Open".into())));
        assert!(a11y(&rt, "n-entry-plan-action").is_none() && a11y(&rt, "n-entry-yesterday-action").is_none());
        click(&mut rt, "n-entry-themes-action");
        click(&mut rt, "n-entry-sounds-action");
        assert_eq!(rt.state.log, ["try-themes", "open-sounds"]);
    }

    #[test]
    fn blocks_whats_new_without_entries_draws_nothing_or_the_empty_element() {
        for t in both() {
            let with = mount(t, empty_with);
            assert_eq!(info(&with, "none").rect[2..], [20.0, 20.0]);
            assert!(a11y(&with, "n").is_none_or(|n| n["role"] != "list"), "an empty feed is no list");
            let without = mount(t, empty_without);
            assert_eq!(info(&without, "n").rect[3], 0.0, "nothing drawn");
            assert!(without.elements().iter().all(|e| !e.key.as_deref().is_some_and(|k| k.starts_with("n-"))));
        }
    }
}
