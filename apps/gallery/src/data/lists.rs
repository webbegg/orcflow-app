//! Lists.
//!
//! SourceList shows rows under day headings (`relative_day` from a fixed today, so the page
//! never reads a clock) with one selected, beside ListRow in each of its looks; ListItem shows
//! in a source list of its own (resting, selected, and in a state with a note), beside a list
//! that selects several under its SelectionBar. Handlers do nothing: the specimens show how a piece
//! looks, and its presses, arrows, type-ahead and hover swap are pinned by the library's tests
//! (a hovered item can't be forced here). Kept to about one window's height, so every section
//! shows in the page's golden.

use rune::{Cx, El, Tx, col};
use sleipnir_shell::App;
use sleipnir_ui::data::list_item::ListItem;
use sleipnir_ui::data::list_row::ListRow;
use sleipnir_ui::data::selection_bar::SelectionBar;
use sleipnir_ui::data::source_list::SourceList;
use sleipnir_ui::data::{GroupHeading, relative_day};
use sleipnir_ui::elements::{Button, ButtonVariant, ControlSize, Tag};
use sleipnir_ui::foundations::{RADIUS, SPACE, Theme, Tone};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section, tiles};

/// A mock panel's width: a list column's.
const FRAME_W: f32 = 340.0;
/// Today, as a day number (days since 1970-01-01): Sunday 2026-12-06.
const TODAY: i64 = 20_793;
/// The row each list shows selected.
const SELECTED: &str = "lists-standup";

/// A press the gallery ignores.
fn nop(_: &mut App, _: &mut Tx) {}

/// A mock panel: the surface a list sits on, its rows inset as in a list column.
fn frame(t: Theme, key: &str, content: El) -> El {
    col().key(key.to_owned()).w(FRAME_W).padding(SPACE.sm).radius(RADIUS.lg).fill(t.k.c.bg_base).border(t.hair, t.border_muted()).child(content)
}

/// One row of the day-grouped list.
fn note(key: &str, title: &str, meta: &str, time: &str) -> ListRow {
    ListRow::new(key, title).meta(meta).trailing_text(time).selected(key == SELECTED).on_select(nop)
}

/// Rows under day headings: today, yesterday, and a weekday.
fn by_day(t: Theme) -> El {
    let days = [
        (TODAY, vec![note(SELECTED, "Standup notes", "12 words · Mail", "9:41"), note("lists-plan", "Release plan", "Docs", "8:05")]),
        (TODAY - 1, vec![note("lists-review", "Design review", "Figma", "17:30")]),
        (TODAY - 2, vec![note("lists-reading", "Reading list", "Personal", "11:02")]),
    ];
    let mut list = SourceList::new("lists-by-day").label("Notes");
    for (i, (day, rows)) in days.into_iter().enumerate() {
        list = list.entry(GroupHeading::new(format!("lists-day-{i}"), relative_day(day, TODAY).text()).first(i == 0)).entries(rows);
    }
    frame(t, "lists-by-day-frame", list.build(t))
}

/// ListRow in each of its looks: bare, with meta, a trailing text, selected, a trailing element.
fn looks(t: Theme) -> El {
    let list = SourceList::new("lists-looks").label("Looks").entries([
        ListRow::new("lists-bare", "Just a title").on_select(nop),
        ListRow::new("lists-meta", "With a meta line").meta("Under the title").on_select(nop),
        ListRow::new("lists-trail", "With a trailing text").meta("Over at the end").trailing_text("12:30").on_select(nop),
        ListRow::new("lists-chosen", "Selected").meta("Takes the layer fill").selected(true).on_select(nop),
        ListRow::new("lists-status", "With a status")
            .meta("Any element at the end")
            .trailing(Tag::new("Draft").tone(Tone::Warning).build(t))
            .on_select(nop),
    ]);
    frame(t, "lists-looks-frame", list.build(t))
}

/// ListItem in a source list: resting, selected with an icon, and a state with its note.
fn items(t: Theme) -> El {
    let c = t.tone(Tone::Danger);
    let list = SourceList::new("lists-items").label("Takes").entries([
        ListItem::new("lists-take-1", "Standup").meta("Recording").time("9:41").on_select(nop),
        ListItem::new("lists-take-2", "Design review").meta("31 minutes · Done").time("Yesterday").icon(&icons::FOLDER).selected(true).on_select(nop),
        ListItem::new("lists-take-3", "Voice memo")
            .meta("Failed")
            .meta_ink(c.fg)
            .note("The microphone was unplugged")
            .time("Fri")
            .icon(&icons::EDIT)
            .on_select(nop),
    ]);
    frame(t, "lists-items-frame", list.build(t))
}

/// A toolbar button for the bar's actions.
fn action(t: Theme, key: &str, label: &str, variant: ButtonVariant) -> El {
    Button::new(label).variant(variant).control_size(ControlSize::Small).on_press(nop).build(t.k).key(key.to_owned())
}

/// A list that selects several: a check column, and the bar over it.
fn picked(t: Theme) -> El {
    let rows = col().key("lists-picked").gap(SPACE.xxs).children([
        ListRow::new("lists-pick-1", "Standup notes").meta("12 words").checked(true).on_select(nop).build(t),
        ListRow::new("lists-pick-2", "Release plan").meta("Docs").checked(false).on_select(nop).build(t),
        ListRow::new("lists-pick-3", "Design review").meta("Figma").checked(true).on_select(nop).build(t),
    ]);
    let bar = SelectionBar::new("lists-bar", 2)
        .action(action(t, "lists-copy", "Copy", ButtonVariant::Neutral))
        .action(action(t, "lists-delete", "Delete", ButtonVariant::Danger))
        .on_clear(nop)
        .build(t);
    frame(t, "lists-picked-frame", col().gap(SPACE.sm).child(bar).child(rows))
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "lists",
        "Lists",
        "Rows under their day headings, a source list whose selection is the focus, rows whose actions show on hover, and the bar over a selection.",
        vec![
            section(t, "lists-source-section", "SourceList and ListRow", tiles("lists-source-tiles", vec![by_day(t), looks(t)])),
            section(t, "lists-item-section", "ListItem and SelectionBar", tiles("lists-item-tiles", vec![items(t), picked(t)])),
        ],
    )
}
