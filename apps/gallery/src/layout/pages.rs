//! Pages & sections.

use rune::{Cx, El, Tx, col, row};
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant, Link};
use sleipnir_ui::foundations::{Elevation, RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::layout::page::{PageHeader, Section, is_narrow};
use sleipnir_ui::layout::scroll_area::ScrollArea;
use sleipnir_ui::palette::Pal;
use sleipnir_ui::scroller::Bar;

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// A press the gallery ignores: the specimens show how a piece looks, not what it does.
fn nop(_: &mut App, _: &mut Tx) {}

/// The width of a header specimen in its wide and in its narrow form.
const HEADER_W: f32 = 520.0;
const HEADER_NARROW_W: f32 = 300.0;
/// The width of a section specimen.
const SECTION_W: f32 = 320.0;
/// A scroll specimen's box, and its rows.
const SCROLL_W: f32 = 200.0;
const ROW_H: f32 = 32.0;
/// Rows that show in the box: the last one cut, so the bottom has something to fade.
const SHOWN_ROWS: f32 = 4.5;
const SCROLL_H: f32 = ROW_H * SHOWN_ROWS;
const ROWS: usize = 8;

/// A trail of links, `Library / Captures`.
fn crumbs(t: Theme) -> El {
    let link = |label: &str, key: &str| Link::new(label).on_press(nop).text(TextRole::Meta).muted().build(t).key(key);
    row()
        .gap(SPACE.xs)
        .center_y()
        .child(link("Library", "pages-crumb-library"))
        .child(t.typeset(TextRole::Meta, "/").a11y_hidden())
        .child(link("Captures", "pages-crumb-captures"))
}

/// The header specimen: crumbs, a lead, and two actions, told it is `w` wide.
fn header(t: Theme, key: &str, w: f32) -> El {
    let actions = row()
        .gap(SPACE.sm)
        .center_y()
        .child(Button::new("Filter").variant(ButtonVariant::Neutral).build(t.k).key(format!("{key}-filter")))
        .child(Button::new("New").variant(ButtonVariant::Submit).build(t.k).key(format!("{key}-new")));
    let header = PageHeader::new(key, "Captures")
        .lead("Everything you have recorded, newest first.")
        .crumbs(crumbs(t).key(format!("{key}-trail")))
        .actions(actions)
        .narrow(is_narrow(w))
        .build(t);
    col().w(w).child(header)
}

/// Rows of a scroll specimen, in a box on the base fill.
fn rows(t: Theme) -> El {
    col().children((0..ROWS).map(|i| {
        row().key(format!("pages-row{i}")).w_full().h(ROW_H).px(SPACE.md).center_y().child(t.typeset(TextRole::Row, format!("Capture {}", i + 1)))
    }))
}

fn viewport(t: Theme) -> El {
    t.elevate(col().w(SCROLL_W).h(SCROLL_H).radius(RADIUS.lg).fill(t.k.c.bg_base), Elevation::Raised)
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let headers = specimens(
        "header-rows",
        vec![
            specimen(t, "header-wide", "Actions beside", vec![header(t, "pages-wide", HEADER_W)]),
            specimen(t, "header-narrow", "Narrow: under", vec![header(t, "pages-narrow", HEADER_NARROW_W)]),
        ],
    );
    let sections = specimens(
        "section-rows",
        vec![specimen(
            t,
            "section-plain",
            "Label and accessory",
            vec![
                col().w(SECTION_W).child(
                    Section::new("pages-section", "Capture")
                        .accessory(Link::new("Advanced").on_press(nop).text(TextRole::Label).build(t).key("pages-section-more"))
                        .child(t.typeset(TextRole::Body, "The body sits a label gap under the label.").wrap().w_full())
                        .build(t),
                ),
            ],
        )],
    );
    let scrolls = specimens(
        "scroll-rows",
        vec![specimen(
            t,
            "scroll-fades",
            "Faded and plain",
            vec![
                ScrollArea::new("pages-faded", rows(t)).fade(false, true).bar(Bar::ScrollView).build::<App>(t, viewport(t)),
                ScrollArea::new("pages-plain", rows(t)).fade(false, false).bar(Bar::ScrollView).build::<App>(t, viewport(t)),
            ],
        )],
    );
    page(
        t,
        "pages",
        "Pages & sections",
        "A page on the text rail: its header, sections under labels, and a scroll that fades at its edges.",
        vec![
            section(t, "header-section", "PageHeader", headers),
            section(t, "section-section", "Section", sections),
            section(t, "scroll-section", "ScrollArea", scrolls),
        ],
    )
}
