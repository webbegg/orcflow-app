//! Command palette: the dialog the shell opens with ⌘K, drawn in place (no scrim; nothing is
//! modal here) at rest, searching and with nothing found.

use rune::{Cx, El, TextEdit};
use sleipnir_shell::App;
use sleipnir_ui::foundations::Theme;
use sleipnir_ui::overlay::palette::{CommandPalette, PaletteItem, PaletteRow, search_input};
use sleipnir_ui::palette::Pal;

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// The window a specimen's card is laid out for: 480 wide, up to 324 tall.
const WINDOW: [f32; 2] = [512.0, 420.0];

/// What the field asks, empty.
const PLACEHOLDER: &str = "Search";

/// One sample row: its id, its group and header, then what it draws.
type Sample = (&'static str, &'static str, &'static str, PaletteRow);

/// The commands a palette at rest lists: what was run lately, then the app's. Few, so the
/// page's three cards fit one window.
fn commands() -> Vec<Sample> {
    let caps = |keys: &[&str]| keys.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>();
    vec![
        ("sidebar.toggle", "recent", "Recent", PaletteRow::new("Toggle sidebar").caps(caps(&["⌘", "B"]))),
        ("zoom.in", "app", "App", PaletteRow::new("Zoom in").caps(caps(&["⌘", "+"]))),
        ("zoom.out", "app", "App", PaletteRow::new("Zoom out").caps(caps(&["⌘", "-"]))),
    ]
}

/// What "tog" finds: a command with its letters in the accent, and a setting, with where it is.
fn found() -> Vec<Sample> {
    let caps = |keys: &[&str]| keys.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>();
    vec![
        ("sidebar.toggle", "app", "App", PaletteRow::new("Toggle sidebar").marks(vec![(0, 3)]).caps(caps(&["⌘", "B"]))),
        ("setting:tray", "settings", "Settings", PaletteRow::new("Toggle tray icon").marks(vec![(0, 3)]).place("General")),
    ]
}

/// The palette's card for `query`, lit on its first row, in place.
fn card(t: Theme, key: &str, query: &str, samples: Vec<Sample>) -> El {
    let edit = TextEdit::new(query);
    let items: Vec<PaletteItem> = samples.iter().map(|(id, group, header, _)| PaletteItem::new(*id, *group, *header)).collect();
    let lit = items.first().map(|i| i.id.clone());
    let rows: Vec<PaletteRow> = samples.into_iter().map(|(.., row)| row).collect();
    CommandPalette::<App>::new(key)
        .input(search_input(t, &edit, PLACEHOLDER))
        .rows(items, move |_: &App, i| rows[i].clone())
        .lit(lit)
        .window(WINDOW)
        .card(t)
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let cards = specimens(
        "palette-rows",
        vec![
            specimen(t, "palette-rest", "At rest", vec![card(t, "palette-rest-card", "", commands())]),
            specimen(t, "palette-found", "Searching", vec![card(t, "palette-found-card", "tog", found())]),
            specimen(t, "palette-none", "No results", vec![card(t, "palette-none-card", "zzz", Vec::new())]),
        ],
    );
    page(t, "command-palette", "Command palette", "Every command, a search away.", vec![section(t, "palette-section", "CommandPalette", cards)])
}
