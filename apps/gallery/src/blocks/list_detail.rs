//! List & detail.
//!
//! A live [`ListDetailPage`] in a fixed [`PREVIEW_W`] × [`PREVIEW_H`] box: eight notes over four
//! days around a fixed [`TODAY`] (no clock), grouped under Today, Yesterday, a weekday and a
//! date. Pressing a row (or the arrows) selects it and the detail follows; typing in the search
//! field narrows the list by title or meta, and a query that matches nothing says so. The state
//! (the search field's `TextEdit` and the selected id) is in a kernel slot ([`LIST_DETAIL`]) the
//! [`ListDetail`] feature registers. Keys: the box `list-detail-preview`, the page `notes`
//! (its parts `notes-field`, `notes-item-<id>`, `notes-heading-<day>`, `notes-detail`), the
//! detail `note` with its header `note-head` and facts `note-facts`.

use rune::{Cx, El, TextEdit, Tx, col};
use sleipnir_blocks::list_detail::{Detail, DetailHeader, Item, ListDetailPage};
use sleipnir_kernel::{Feature, KernelBuilder, Slot};
use sleipnir_shell::App;
use sleipnir_ui::data::description_list::DescriptionList;
use sleipnir_ui::data::group_heading::relative_day;
use sleipnir_ui::feedback::EmptyState;
use sleipnir_ui::foundations::{RADIUS, TextRole, Theme};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// The preview's size.
const PREVIEW_W: f32 = 720.0;
const PREVIEW_H: f32 = 460.0;

/// The day the list is read on: days since 1970-01-01 (Friday, 4 Oct 2024).
const TODAY: i64 = 20_000;

/// A note: its id, how many days before [`TODAY`], title, meta, time, optional note line, the
/// paragraph of its detail, and its length.
struct Note {
    id: &'static str,
    ago: i64,
    title: &'static str,
    meta: &'static str,
    time: &'static str,
    note: Option<&'static str>,
    body: &'static str,
    length: &'static str,
}

/// The notes, as an app might hold them: not in order of day.
const NOTES: [Note; 8] = [
    Note {
        id: "design",
        ago: 1,
        title: "Design critique",
        meta: "Studio",
        time: "16:30",
        note: Some("Moved to Friday"),
        body: "Walked through the new sidebar with the whole team. Spacing and the group headings worked; the selected row needs a stronger fill in the dark theme.",
        length: "48 min",
    },
    Note {
        id: "standup",
        ago: 0,
        title: "Standup notes",
        meta: "Team sync",
        time: "9:41",
        note: None,
        body: "Everyone is unblocked. The plugin host work lands this week, and the settings search ships behind a flag until the ranking is reviewed.",
        length: "12 min",
    },
    Note {
        id: "launch",
        ago: 400,
        title: "Launch plan",
        meta: "Archive",
        time: "10:00",
        note: None,
        body: "The first public build: windows, settings and a plugin host. Everything here shipped; the list of what was cut is kept in the archive.",
        length: "1 h 5 min",
    },
    Note {
        id: "budget",
        ago: 0,
        title: "Budget review",
        meta: "Finance",
        time: "8:15",
        note: None,
        body: "Spend is on plan for the quarter. Hosting is the only line above estimate, and it levels off once the preview builds are cached.",
        length: "25 min",
    },
    Note {
        id: "retro",
        ago: 3,
        title: "Sprint retro",
        meta: "Team sync",
        time: "11:00",
        note: None,
        body: "Kept: short demos, written decisions. Dropped: the second weekly sync. Tried next: a quiet hour each morning with notifications off.",
        length: "35 min",
    },
    Note {
        id: "onboarding",
        ago: 1,
        title: "Onboarding ideas",
        meta: "Product",
        time: "10:20",
        note: Some("Needs a second pass"),
        body: "Three steps at most: welcome, the permissions it asks for, and where the app lives. Everything else can wait until it is needed.",
        length: "18 min",
    },
    Note {
        id: "interview",
        ago: 3,
        title: "Interview debrief",
        meta: "Hiring",
        time: "15:05",
        note: None,
        body: "Strong on systems and on communication. Follow up on the question about how they would stage a risky migration.",
        length: "20 min",
    },
    Note {
        id: "keynote",
        ago: 0,
        title: "Keynote rehearsal",
        meta: "Events",
        time: "14:00",
        note: None,
        body: "Timing is 4 minutes over. Cut the second demo, keep the story about the first build, and end on the roadmap slide.",
        length: "40 min",
    },
];

/// The page's state: the search field's text and the selected note's id.
pub struct ListDetailState {
    pub query: TextEdit,
    pub selected: Option<String>,
}

impl Default for ListDetailState {
    fn default() -> Self {
        Self { query: TextEdit::new(""), selected: Some("standup".to_owned()) }
    }
}

pub static LIST_DETAIL: Slot<ListDetailState> = Slot::new();

/// The page's feature: its state's slot.
pub struct ListDetail;

impl Feature<App> for ListDetail {
    fn id(&self) -> &'static str {
        "gallery.list-detail"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&LIST_DETAIL);
    }
}

fn state(s: &mut App) -> &mut ListDetailState {
    s.kernel.slots.get_mut(&LIST_DETAIL)
}

/// The detail of `note`: its header, a paragraph and its facts.
fn detail(t: Theme, note: &Note) -> El {
    let day = TODAY - note.ago;
    let when = relative_day(day, TODAY).text();
    let header = DetailHeader::new("note-head", note.title)
        .meta(format!("{when} · {}", note.time))
        .action(&icons::COPY, "Copy", |_: &mut App, _: &mut Tx| {})
        .action(&icons::TRASH, "Delete", |_: &mut App, _: &mut Tx| {});
    let body = t.typeset(TextRole::Body, note.body).key("note-body").color(t.text()).wrap();
    let facts = DescriptionList::new("note-facts").row("Kind", note.meta).row("Length", note.length).row("Recorded", when);
    Detail::new("note", header).body(body).facts(facts).build::<App>(t)
}

fn list_page(t: Theme, st: &ListDetailState) -> El {
    let items = NOTES.iter().map(|n| {
        let item = Item::new(n.id, TODAY - n.ago, n.title).meta(n.meta).time(n.time);
        match n.note {
            Some(line) => item.note(line),
            None => item,
        }
    });
    let mut page = ListDetailPage::new("notes", &st.query)
        .today(TODAY)
        .label("Notes")
        .items(items)
        .selected(st.selected.as_deref())
        .on_edit(|s: &mut App| &mut state(s).query)
        .on_clear(|s: &mut App, _: &mut Tx| state(s).query = TextEdit::new(""))
        .on_select(|s: &mut App, id: &str, _: &mut Tx| state(s).selected = Some(id.to_owned()))
        .empty(EmptyState::new("notes-none", &icons::FILE_DOCUMENT, "No notes yet").hint("Record one and it lands here.").build(t));
    if let Some(note) = st.selected.as_deref().and_then(|id| NOTES.iter().find(|n| n.id == id)) {
        page = page.detail(detail(t, note));
    }
    page.build::<App>(t)
}

/// The page in a fixed box.
fn preview(t: Theme, st: &ListDetailState) -> El {
    col()
        .key("list-detail-preview")
        .w(PREVIEW_W)
        .h(PREVIEW_H)
        .radius(RADIUS.lg)
        .clip_rounded(RADIUS.lg)
        .border(t.hair, t.border_muted())
        .child(list_page(t, st))
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let st = s.kernel.slots.get(&LIST_DETAIL);
    page(
        t,
        "list-detail",
        "List & detail",
        "A list grouped by day, searchable, beside the detail of what it selects.",
        vec![section(t, "section-list-detail", "Press a row to select it; search narrows the list by title or meta", preview(t, st))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEF;
    use rune::{ElementInfo, Key, Mods, Runtime};
    use sleipnir_shell::testing::{click, press, runtime_for, shown, type_text};
    use sleipnir_shell::views;

    /// Enough frames for the page's rows to lay out.
    const SETTLE: usize = 6;

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(1.0 / 60.0);
        }
    }

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&DEF), true);
        rt.update(|s, _| views::open(s, "list-detail"));
        settle(&mut rt);
        rt
    }

    fn query(rt: &mut Runtime<App>, text: &str) {
        let text = text.to_owned();
        rt.update(move |s, _| state(s).query = TextEdit::new(text));
        settle(rt);
    }

    fn el(rt: &Runtime<App>, key: &str) -> Option<ElementInfo> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting)
    }

    fn selected(rt: &Runtime<App>) -> Option<String> {
        rt.state.kernel.slots.get(&LIST_DETAIL).selected.clone()
    }

    #[test]
    fn gallery_list_detail_groups_the_notes_under_four_day_headings_in_a_framed_box() {
        let rt = opened();
        for key in ["list-detail-preview", "notes", "notes-field", "notes-detail", "note-head", "note-body", "note-facts"] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        for n in &NOTES {
            assert!(shown(&rt, &format!("notes-item-{}", n.id)), "{} listed", n.id);
        }
        let mut days: Vec<_> = NOTES.iter().map(|n| TODAY - n.ago).collect();
        days.sort_unstable();
        days.dedup();
        assert_eq!(days.len(), 4, "four days");
        let ys: Vec<f32> = days.iter().rev().map(|d| el(&rt, &format!("notes-heading-{d}")).map_or(f32::NAN, |e| e.rect[1])).collect();
        assert!(ys.windows(2).all(|w| w[0] < w[1]), "newest day first: {ys:?}");
    }

    #[test]
    fn gallery_list_detail_fits_its_box() {
        let rt = opened();
        let b = el(&rt, "list-detail-preview").map(|e| e.rect).unwrap_or_default();
        assert_eq!((b[2], b[3]), (PREVIEW_W, PREVIEW_H));
        let inside = |e: &ElementInfo| e.rect[0] >= b[0] - 0.5 && e.rect[0] + e.rect[2] <= b[0] + b[2] + 0.5;
        for key in ["notes", "notes-list", "notes-detail", "notes-field", "note-head", "note-body", "note-facts"] {
            let e = el(&rt, key);
            assert!(e.as_ref().is_some_and(inside), "{key} {:?} inside the box {b:?}", e.map(|e| e.rect));
        }
        let (head, body, facts) = (el(&rt, "note-head"), el(&rt, "note-body"), el(&rt, "note-facts"));
        let bottom = |e: Option<ElementInfo>| e.map_or(f32::MAX, |e| e.rect[1] + e.rect[3]);
        assert!(bottom(facts) <= b[1] + b[3], "the detail's facts end inside the box");
        assert!(
            bottom(head) <= el(&rt, "note-body").map_or(0.0, |e| e.rect[1]) + 0.5
                && bottom(body) <= el(&rt, "note-facts").map_or(0.0, |e| e.rect[1]) + 0.5,
            "header, body, facts"
        );
        // Eight rows and four headings run past the column: the list scrolls inside it.
        let scroll = el(&rt, "notes-list-scroll").map(|e| e.rect);
        assert!(scroll.is_some_and(|r| r[1] >= b[1] && r[1] + r[3] <= b[1] + b[3]), "the list's scroller {scroll:?} inside the box");
        let first = el(&rt, "notes-item-standup");
        assert!(first.is_some_and(|e| e.rect[1] + e.rect[3] <= b[1] + b[3]), "the first rows are in view");
        let window = DEF.window().size().1;
        assert!(b[1] + b[3] <= window, "the box ends at {} in a window {window} tall", b[1] + b[3]);
    }

    #[test]
    fn gallery_list_detail_pressing_a_row_selects_it_and_the_detail_follows() {
        let mut rt = opened();
        assert_eq!(selected(&rt).as_deref(), Some("standup"));
        click(&mut rt, "notes-item-budget");
        settle(&mut rt);
        assert_eq!(selected(&rt).as_deref(), Some("budget"));
        let title = rt.accessibility_json().to_string();
        assert!(title.contains("Budget review"), "the detail's header names the note");
        assert!(shown(&rt, "note-head-action-0") && shown(&rt, "note-head-action-1"), "its actions are on the header");
    }

    #[test]
    fn gallery_list_detail_arrows_move_the_selection_from_the_selected_row() {
        let mut rt = opened();
        // From the field, the next stop enters the list at the selection (standup).
        click(&mut rt, "notes-field");
        press(&mut rt, Key::Tab, Mods::default());
        press(&mut rt, Key::Down, Mods::default());
        settle(&mut rt);
        assert_eq!(selected(&rt).as_deref(), Some("budget"), "the next row down, in the day's order");
    }

    #[test]
    fn gallery_list_detail_search_narrows_the_list_and_says_when_nothing_matches() {
        let mut rt = opened();
        query(&mut rt, "FINANCE");
        assert!(shown(&rt, "notes-item-budget") && !shown(&rt, "notes-item-standup"), "meta, any case");
        assert!(!shown(&rt, &format!("notes-heading-{}", TODAY - 1)), "a day with no match loses its heading");
        query(&mut rt, "  critique ");
        assert!(shown(&rt, "notes-item-design") && !shown(&rt, "notes-item-budget"), "title, trimmed");
        query(&mut rt, "zzz");
        assert!(shown(&rt, "notes-no-match") && !shown(&rt, "notes-items") && !shown(&rt, "notes-none"), "no match, not the empty state");
        assert!(rt.accessibility_json().to_string().contains("No matches for “zzz”"));
        assert!(shown(&rt, "notes-field"), "the field stays");
        query(&mut rt, "");
        assert!(shown(&rt, "notes-item-standup") && !shown(&rt, "notes-no-match"), "an empty query brings every note back");
    }

    #[test]
    fn gallery_list_detail_typing_in_the_search_field_is_live() {
        let mut rt = opened();
        click(&mut rt, "notes-field");
        type_text(&mut rt, "retro");
        settle(&mut rt);
        assert_eq!(rt.state.kernel.slots.get(&LIST_DETAIL).query.text, "retro");
        assert!(shown(&rt, "notes-item-retro") && !shown(&rt, "notes-item-design"));
    }

    #[test]
    fn gallery_list_detail_nothing_selected_says_so_in_the_detail() {
        let mut rt = opened();
        rt.update(|s, _| state(s).selected = None);
        settle(&mut rt);
        assert!(shown(&rt, "notes-nothing") && !shown(&rt, "note-head"));
        assert!(rt.accessibility_json().to_string().contains("Nothing selected"));
    }
}
