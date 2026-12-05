//! Lists & details.
//!
//! MasterDetail shows in a fixed frame, once with rows (a search field over a short list with
//! one row selected, and a detail) and once with no rows (the empty slot in the list's place);
//! FoldCard shows open and folded. Handlers do nothing: the specimens show how a piece looks,
//! and the toggling is pinned by the library's tests. Kept to one window's height, so every
//! section shows in the page's golden.

use orcflow_shell::App;
use orcflow_ui::elements::{IconButton, IconButtonVariant};
use orcflow_ui::feedback::EmptyState;
use orcflow_ui::focus::FocusExt;
use orcflow_ui::forms::search::SearchField;
use orcflow_ui::foundations::{Density, RADIUS, SPACE, TextRole, Theme, motion};
use orcflow_ui::icons;
use orcflow_ui::layout::fold_card::FoldCard;
use orcflow_ui::layout::master_detail::MasterDetail;
use orcflow_ui::palette::Pal;
use rune::{Color, Cx, El, TextEdit, Tx, col, el, row};

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// A MasterDetail frame, and the list column in it: the frame is a window's panel in miniature.
const FRAME_W: f32 = 304.0;
const FRAME_H: f32 = 216.0;
const LIST_W: f32 = 136.0;
/// A FoldCard's width: a frame's.
const CARD_W: f32 = FRAME_W;
/// The labs the list shows, and the one selected.
const LABS: [&str; 4] = ["Voice notes", "Screenshots", "Recordings", "Clips"];
const SELECTED: usize = 1;
/// The rows of the open card: what it holds.
const CAPTURES: [(&str, &str); 3] = [("Standup", "4:12"), ("Design review", "31:08"), ("Demo", "2:45")];

/// A press the gallery ignores.
fn nop(_: &mut App, _: &mut Tx) {}

/// A toggle the gallery ignores.
fn nop_toggle(_: &mut App, _: bool, _: &mut Tx) {}

/// A mock window: the surface a list and its detail fill edge to edge.
fn frame(t: Theme, key: &str, content: El) -> El {
    el().key(key.to_owned())
        .w(FRAME_W)
        .h(FRAME_H)
        .radius(RADIUS.lg)
        .fill(t.k.c.bg_base)
        .border(t.hair, t.border_muted())
        .clip_rounded(RADIUS.lg)
        .child(content)
}

fn search(t: Theme) -> El {
    SearchField::new(&TextEdit::new("")).placeholder("Search").label("Search labs").width(None).on_clear(nop).build(t).key("details-search-field")
}

/// One row of the list: a name on a rounded fill, lit while selected.
fn lab(t: Theme, i: usize, name: &str) -> El {
    let c = &t.k.c;
    let on = i == SELECTED;
    row()
        .key(format!("lab-{i}"))
        .role("button")
        .label(name.to_owned())
        .focusable(true)
        .focus_selected(on)
        .focus_inset(t.p)
        .w_full()
        .h(t.metrics().row_h)
        .px(SPACE.sm)
        .center_y()
        .radius(RADIUS.md)
        .fill(if on { t.p.row_active } else { Color::TRANSPARENT })
        .hover(c.hover)
        .hover_motion(motion::INSTANT, motion::INSTANT)
        .on_press_tx(nop)
        .child(t.typeset(TextRole::Row, name).truncate().a11y_hidden())
}

/// The detail of the selected lab, or the line asking for a selection.
fn detail(t: Theme, key: &str, title: &str, line: &str) -> El {
    col()
        .key(key.to_owned())
        .w_full()
        .padding(SPACE.lg)
        .gap(SPACE.xs)
        .child(t.typeset(TextRole::Title, title).key(format!("{key}-title")))
        .child(t.typeset(TextRole::Description, line).key(format!("{key}-line")).wrap())
}

fn master_detail(t: Theme) -> El {
    // Compact rows, as a list people scan.
    let list = t.density(Density::Compact);
    let md = MasterDetail::new("details-master")
        .list_width(LIST_W)
        .search(search(t))
        .rows(LABS.iter().enumerate().map(|(i, name)| lab(list, i, name)))
        .detail(detail(t, "details-detail", LABS[SELECTED], "Everything captured in this lab."))
        .detail_label("Lab")
        .build::<App>(t);
    frame(t, "details-frame", md)
}

fn master_detail_empty(t: Theme) -> El {
    let md = MasterDetail::new("details-bare")
        .list_width(LIST_W)
        .search(search(t))
        .rows([])
        .empty(EmptyState::new("details-empty", &icons::FOLDER, "No labs").hint("Add one to see it here.").build(t))
        .detail(detail(t, "details-bare-detail", "Select a lab", "Its captures show here."))
        .detail_label("Lab")
        .build::<App>(t);
    frame(t, "details-bare-frame", md)
}

/// One row of a card: a name and, at the end, a muted value.
fn capture(t: Theme, key: &str, name: &str, length: &str) -> El {
    row()
        .key(key.to_owned())
        .w_full()
        .h(t.metrics().row_h)
        .px(t.metrics().row_px)
        .center_y()
        .child(t.typeset(TextRole::Row, name).grow(1.0).truncate())
        .child(t.typeset(TextRole::Clock, length))
}

fn captures(t: Theme, key: &str, open: bool) -> El {
    FoldCard::new(key, "Captures")
        .open(open)
        .count(CAPTURES.len())
        .accessory(
            IconButton::new(&icons::PLUS)
                .variant(IconButtonVariant::Ghost)
                .label("Add capture")
                .build(t.k)
                .key(format!("{key}-add"))
                .on_press_tx(nop),
        )
        .rows(CAPTURES.iter().enumerate().map(|(i, (name, length))| capture(t, &format!("{key}-row{i}"), name, length)))
        .on_toggle(nop_toggle)
        .build(t)
        .w(CARD_W)
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let master = specimens("master-rows", vec![specimen(t, "master-both", "Rows · No rows", vec![master_detail(t), master_detail_empty(t)])]);
    let folds = specimens(
        "fold-rows",
        // Both cards hang from the same top edge: the folded one is the open one's header.
        vec![specimen(
            t,
            "fold-both",
            "Open · Folded",
            vec![row().key("fold-pair").gap(SPACE.md).items_start().child(captures(t, "fold-open", true)).child(captures(t, "fold-shut", false))],
        )],
    );
    page(
        t,
        "details",
        "Lists & details",
        "A list beside the detail of what it selects, and cards whose rows fold away.",
        vec![section(t, "master-section", "MasterDetail", master), section(t, "fold-section", "FoldCard", folds)],
    )
}
