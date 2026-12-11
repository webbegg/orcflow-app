//! Search & keys.
//!
//! SearchPopover shows open, as an app sees it with a query typed: a field with its results
//! hanging under it, one lit, and once with nothing found (the empty line). The popovers go onto
//! the page's overlay layer anchored by key, so each field sits in a fixed frame that leaves
//! them room (as the menus page does). KeySequenceHint draws its card with one key held and
//! three that can go on (one still followed by more, so "…"), and with two held. Handlers do
//! nothing and none is given to the popovers (no press target over the page): the specimens show
//! how a piece looks, and the keys, the pick and the dismissal are pinned by the library's
//! tests. Kept to one window's height, so every section shows in the page's golden.

use rune::{Cx, El, TextEdit, el};
use sleipnir_shell::App;
use sleipnir_ui::foundations::{RADIUS, SPACE, Theme};
use sleipnir_ui::icons;
use sleipnir_ui::navigation::key_hint::KeySequenceHint;
use sleipnir_ui::navigation::search_popover::{SearchPopover, SearchResult};
use sleipnir_ui::palette::Pal;

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// A frame holding a field, and the room its results open into.
const FRAME_W: f32 = 320.0;
const FRAME_H: f32 = 200.0;
/// The field fills the frame inside its padding, and the results are as wide as the field.
const FIELD_W: f32 = FRAME_W - 2.0 * SPACE.md;

/// The query of the open search, and the ranked results it finds.
const QUERY: &str = "theme";
const LIT: usize = 1;
const HITS: [(&str, &str, &str); 4] = [
    ("theme", "Theme", "Settings, Appearance"),
    ("variant", "Theme variant", "Settings, Appearance"),
    ("import", "Import a theme…", "Plugins"),
    ("choose", "Choose theme", "Command"),
];

/// A mock window's panel holding `field` at its top.
fn frame(t: Theme, key: &str, field: El) -> El {
    el().key(key.to_owned())
        .w(FRAME_W)
        .h(FRAME_H)
        .padding(SPACE.md)
        .radius(RADIUS.lg)
        .fill(t.k.c.bg_base)
        .border(t.hair, t.border_muted())
        .clip_rounded(RADIUS.lg)
        .child(field)
}

/// A search over `query`, its field in a frame and its results on `layer`.
fn search(t: Theme, key: &str, query: &str, results: Vec<SearchResult>, layer: &mut Vec<El>) -> El {
    let field = SearchPopover::new(key, format!("{key}-field"), &TextEdit::new(query))
        .placeholder("Find a setting")
        .results(results)
        .highlight(LIT)
        .width(FIELD_W)
        .build(t, layer);
    frame(t, &format!("{key}-frame"), field)
}

fn ranked() -> Vec<SearchResult> {
    let glyphs = [&icons::CUBE, &icons::EDIT, &icons::FOLDER, &icons::BULLET_LIST];
    HITS.iter().zip(glyphs).map(|(&(id, title, detail), glyph)| SearchResult::new(id, title).icon(glyph).detail(detail)).collect()
}

fn caps(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|k| (*k).to_owned()).collect()
}

fn one_held(t: Theme) -> El {
    KeySequenceHint::new("hint-one")
        .held([caps(&["Ctrl", "K"])])
        .next([
            (caps(&["Ctrl", "S"]), Some("Open keyboard shortcuts".to_owned())),
            (caps(&["T"]), Some("Choose theme".to_owned())),
            (caps(&["M"]), None),
        ])
        .build(t)
        .unwrap_or_else(el)
}

fn two_held(t: Theme) -> El {
    KeySequenceHint::new("hint-two")
        .held([caps(&["Ctrl", "K"]), caps(&["M"])])
        .next([(caps(&["L"]), Some("Set language".to_owned())), (caps(&["Z"]), Some("Toggle zen mode".to_owned()))])
        .build(t)
        .unwrap_or_else(el)
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let searches = specimens(
        "search-rows",
        vec![specimen(
            t,
            "search-popovers",
            "Results, none",
            vec![search(t, "find-hits", QUERY, ranked(), layer), search(t, "find-none", "zzz", Vec::new(), layer)],
        )],
    );
    let hints = specimens("hint-rows", vec![specimen(t, "hint-cards", "One key, two keys", vec![one_held(t), two_held(t)])]);
    page(
        t,
        "search-keys",
        "Search & keys",
        "A search that jumps to what it finds, and the keys of a shortcut pressed in turn.",
        vec![section(t, "search-section", "SearchPopover", searches), section(t, "hint-section", "KeySequenceHint", hints)],
    )
}
