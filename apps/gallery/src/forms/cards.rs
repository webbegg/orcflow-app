//! Cards & drops: choices as cards, renaming in place, and where files are dropped.

use rune::{Cx, El, Tx, col, el, row};
use sleipnir_shell::App;
use sleipnir_ui::forms::choice_card::{ChoiceCard, ChoiceCards};
use sleipnir_ui::forms::dropzone::Dropzone;
use sleipnir_ui::forms::inline_rename::{InlineRename, RenameState};
use sleipnir_ui::foundations::{RADIUS, SPACE, Theme};
use sleipnir_ui::palette::Pal;

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// A press the gallery ignores: the specimens show how a control looks, not what it does.
fn nop(_: &mut App, _: &mut Tx) {}

/// The title the rename specimens show, and how wide their box is.
const TITLE: &str = "Quarterly plan";
const RENAME_W: f32 = 240.0;
/// The width of a dropzone specimen.
const ZONE_W: f32 = 360.0;

// The sketches' measurements: a window of tabs or of a sidebar, drawn in a 96 × 56 picture.
const TAB_H: f32 = 8.0;
const TAB_W: f32 = 22.0;
const SIDE_W: f32 = 28.0;
const BAR_H: f32 = 3.0;
const SKETCH_GAP: f32 = SPACE.xs;
const SKETCH_PAD: f32 = SPACE.xs + SPACE.xxs;

/// A mini window whose navigation runs across the top: `layer_01` window, `layer_02` tab bar,
/// the first tab brightest.
fn tabs(t: Theme) -> El {
    let c = &t.k.c;
    let tab = |on: bool| el().w(TAB_W).h(TAB_H).radius(RADIUS.xs).fill(if on { c.layer_04 } else { c.layer_03 });
    let bar = row().key("tabs").w_full().gap(SKETCH_GAP).padding(SKETCH_PAD).fill(c.layer_02).child(tab(true)).child(tab(false)).child(tab(false));
    let line = |w: f32| el().h(BAR_H).w_frac(w).radius(RADIUS.xs).fill(c.layer_04);
    let body = col().w_full().grow(1.0).padding(SKETCH_PAD).gap(SKETCH_GAP).child(line(0.8)).child(line(0.55));
    col()
        .w_full()
        .h_full()
        .fill(c.layer_01)
        .corners([RADIUS.md, RADIUS.md, 0.0, 0.0])
        .clip_corners([RADIUS.md, RADIUS.md, 0.0, 0.0])
        .child(bar)
        .child(body)
}

/// A mini window whose navigation runs down the side.
fn sidebar(t: Theme) -> El {
    let c = &t.k.c;
    let item = |on: bool| el().w_full().h(BAR_H * 2.0).radius(RADIUS.xs).fill(if on { c.layer_04 } else { c.layer_03 });
    let side = col()
        .key("side")
        .w(SIDE_W)
        .h_full()
        .padding(SKETCH_PAD)
        .gap(SKETCH_GAP)
        .fill(c.layer_02)
        .child(item(true))
        .child(item(false))
        .child(item(false));
    let line = |w: f32| el().h(BAR_H).w_frac(w).radius(RADIUS.xs).fill(c.layer_04);
    let body = col().grow(1.0).h_full().padding(SKETCH_PAD).gap(SKETCH_GAP).child(line(0.8)).child(line(0.55));
    row()
        .w_full()
        .h_full()
        .fill(c.layer_01)
        .corners([RADIUS.md, RADIUS.md, 0.0, 0.0])
        .clip_corners([RADIUS.md, RADIUS.md, 0.0, 0.0])
        .child(side)
        .child(body)
}

/// A list of rows, grouped under headings.
fn list(t: Theme) -> El {
    let c = &t.k.c;
    let heading = || el().w(TAB_W).h(BAR_H).radius(RADIUS.xs).fill(c.text_faint).opacity(0.5);
    let line = |w: f32| el().h(BAR_H).w_frac(w).radius(RADIUS.xs).fill(c.layer_04);
    let body = col()
        .w_full()
        .h_full()
        .padding(SKETCH_PAD)
        .gap(SKETCH_GAP)
        .child(heading())
        .child(line(0.9))
        .child(line(0.7))
        .child(heading())
        .child(line(0.8));
    el().w_full().h_full().fill(c.layer_01).corners([RADIUS.md, RADIUS.md, 0.0, 0.0]).clip_corners([RADIUS.md, RADIUS.md, 0.0, 0.0]).child(body)
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);

    let cards = |group: &str, chosen: usize| -> El {
        let card = |i: usize, key: &str, title: &str, picture: El| {
            ChoiceCard::new(title).picture(picture).chosen(i == chosen).on_press(nop).build(t).key(key.to_owned())
        };
        ChoiceCards::new(group)
            .card(card(0, &format!("{group}-tabs"), "Tabs", tabs(t)))
            .card(card(1, &format!("{group}-sidebar"), "Sidebar", sidebar(t)))
            .card(card(2, &format!("{group}-list"), "List", list(t)))
            .build(t)
    };
    let described = ChoiceCards::new("Density")
        .card(ChoiceCard::new("Compact").description("More on screen").picture(list(t)).on_press(nop).build(t).key("density-compact"))
        .card(
            ChoiceCard::new("Comfortable")
                .description("Room to breathe")
                .picture(sidebar(t))
                .chosen(true)
                .on_press(nop)
                .build(t)
                .key("density-comfortable"),
        )
        .build(t);
    let choice = section(
        t,
        "cards-choice",
        "Choice cards",
        specimens(
            "cards-rows",
            vec![
                specimen(t, "cards-one", "One chosen", vec![cards("Layout", 0).key("layout")]),
                specimen(t, "cards-other", "Another chosen", vec![cards("Navigation", 1).key("navigation")]),
                specimen(t, "cards-described", "With a description", vec![described.key("density")]),
            ],
        ),
    );

    let at_rest = RenameState::new();
    let mut editing = RenameState::new();
    editing.start(TITLE);
    // The specimen does not take focus from the page, so its caret holds still for the snapshot.
    editing.edit_mut().focused = false;
    let rename = section(
        t,
        "cards-rename",
        "Rename in place",
        specimens(
            "rename-rows",
            vec![
                specimen(t, "rename-rest", "At rest", vec![InlineRename::new("rename-rest-title", &at_rest, TITLE).width(RENAME_W).build(t)]),
                specimen(t, "rename-editing", "Editing", vec![InlineRename::new("rename-editing-title", &editing, TITLE).width(RENAME_W).build(t)]),
            ],
        ),
    );

    let zone =
        |key: &str, active: bool| Dropzone::new().hint("PNG, JPG or PDF, up to 10 MB").active(active).on_pick(nop).build(t).key(key.to_owned());
    let drops = section(
        t,
        "cards-drops",
        "Dropzone",
        specimens(
            "drop-rows",
            vec![
                specimen(t, "drop-rest", "At rest", vec![col().w(ZONE_W).child(zone("dropzone-rest", false))]),
                specimen(t, "drop-active", "A file over it", vec![col().w(ZONE_W).child(zone("dropzone-active", true))]),
            ],
        ),
    );

    page(t, "cards", "Cards & drops", "Choices as cards, renaming in place, and where files are dropped.", vec![choice, rename, drops])
}
