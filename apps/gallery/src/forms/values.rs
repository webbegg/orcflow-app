//! Search & values.

use rune::{Cx, El, TextEdit, Tx};
use sleipnir_shell::App;
use sleipnir_ui::forms::SegmentedControl;
use sleipnir_ui::forms::search::{FilterField, SearchField};
use sleipnir_ui::forms::segmented::ReservedSegmented;
use sleipnir_ui::forms::value::{QuietSelect, ValueButton};
use sleipnir_ui::foundations::Theme;
use sleipnir_ui::palette::Pal;

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// The widest label of the second tab: its count at its widest, as wide as any digit can be.
const TURNED_ON_WIDEST: &str = "Turned on · 999";
/// The sort orders the quiet select offers.
const SORTS: [&str; 3] = ["Name", "Last used", "Size"];
/// The width of the filter specimens, the width of a sidebar.
const FILTER_W: f32 = 240.0;
/// The width of the wide search specimen.
const WIDE_W: f32 = 360.0;

/// A press the gallery ignores: the specimens show how a control looks, not what it does.
fn nop(_: &mut App, _: &mut Tx) {}

/// A pick the gallery ignores.
fn nop_pick(_: &mut App, _: usize, _: &mut Tx) {}

/// A field's text, as the page holds it for the specimen.
fn edit(text: &str, focused: bool) -> TextEdit {
    let mut e = TextEdit::new(text);
    e.focused = focused;
    e
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let search = specimens(
        "search-rows",
        vec![
            specimen(
                t,
                "search-empty",
                "Empty",
                vec![SearchField::new(&edit("", false)).placeholder("Search 12 labs").on_clear(nop).build(t).key("search-empty-field")],
            ),
            specimen(
                t,
                "search-filled",
                "With text",
                vec![SearchField::new(&edit("voice", true)).placeholder("Search 12 labs").on_clear(nop).build(t).key("search-filled-field")],
            ),
            specimen(
                t,
                "search-wide",
                "Wide",
                vec![
                    SearchField::new(&edit("", false))
                        .placeholder("Search the docs")
                        .width(Some(WIDE_W))
                        .on_clear(nop)
                        .build(t)
                        .key("search-wide-field"),
                ],
            ),
        ],
    );
    let filter = specimens(
        "filter-rows",
        vec![
            specimen(
                t,
                "filter-rest",
                "At rest",
                vec![
                    FilterField::new(&edit("", false)).placeholder("Filter sessions").width(FILTER_W).on_clear(nop).build(t).key("filter-rest-field"),
                ],
            ),
            specimen(
                t,
                "filter-focused",
                "Focused",
                vec![
                    FilterField::new(&edit("", true)).placeholder("Filter sessions").width(FILTER_W).on_clear(nop).build(t).key("filter-focus-field"),
                ],
            ),
            specimen(
                t,
                "filter-filled",
                "With text",
                vec![
                    FilterField::new(&edit("api", true))
                        .placeholder("Filter sessions")
                        .width(FILTER_W)
                        .on_clear(nop)
                        .build(t)
                        .key("filter-filled-field"),
                ],
            ),
        ],
    );
    let quiet = QuietSelect::new("gallery-sort", "Sort by", &SORTS).selected(Some(1)).on_toggle(nop).on_close(nop).on_pick(nop_pick).build(t, layer);
    let unset =
        QuietSelect::new("gallery-order", "Order", &["Ascending", "Descending"]).on_toggle(nop).on_close(nop).on_pick(nop_pick).build(t, layer);
    let quiet = specimens(
        "quiet-rows",
        vec![
            specimen(t, "quiet-chosen", "Chosen", vec![quiet.key("quiet-chosen-select")]),
            specimen(t, "quiet-unset", "Nothing chosen", vec![unset.key("quiet-unset-select")]),
        ],
    );
    let values = specimens(
        "value-rows",
        vec![
            specimen(t, "value-text", "Opens a sheet", vec![ValueButton::new("Language", "English").on_press(nop).build(t).key("value-language")]),
            specimen(
                t,
                "value-long",
                "Long value",
                vec![ValueButton::new("Folder", "Projects / Sleipnir / Gallery").on_press(nop).build(t).key("value-folder")],
            ),
        ],
    );
    let counts = [3, 128].map(|n| format!("Turned on · {n}"));
    let reserved = |n: usize, key: &str| {
        ReservedSegmented::new(&["Discover", counts[n].as_str()], Some(1))
            .reserve(&["Discover", TURNED_ON_WIDEST])
            .label("Labs")
            .on_pick(nop_pick)
            .build(t)
            .key(key.to_owned())
    };
    let bare = |n: usize, key: &str| SegmentedControl::new(&["Discover", counts[n].as_str()], Some(1)).fit().build(t.k).key(key.to_owned());
    let segmented = specimens(
        "segmented-rows",
        vec![
            specimen(t, "segmented-few", "3 on, reserved", vec![reserved(0, "reserved-few")]),
            specimen(t, "segmented-many", "128 on, reserved", vec![reserved(1, "reserved-many")]),
            specimen(t, "segmented-bare-few", "3 on, kit's fit", vec![bare(0, "bare-few")]),
            specimen(t, "segmented-bare-many", "128 on, kit's fit", vec![bare(1, "bare-many")]),
        ],
    );
    page(
        t,
        "values",
        "Search & values",
        "Search and filter fields, quiet selects and values that open a sheet.",
        vec![
            section(t, "search", "SearchField", search),
            section(t, "filter", "FilterField", filter),
            section(t, "quiet-select", "QuietSelect", quiet),
            section(t, "value-button", "ValueButton", values),
            section(t, "reserved-segmented", "ReservedSegmented", segmented),
        ],
    )
}
