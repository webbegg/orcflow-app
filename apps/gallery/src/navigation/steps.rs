//! Steps & pages.
//!
//! Stepper shows a four-step flow at its start, middle and end, in a line and stacked;
//! Pagination shows a few pages, and many at the start, in the middle and at the end (where the
//! middle folds into "…"). Handlers do nothing: the specimens show how a piece looks, and the
//! pressing is pinned by the library's tests. Kept to one window's height, so every section
//! shows in the page's golden.

use rune::{Cx, El, Tx, row};
use sleipnir_shell::App;
use sleipnir_ui::foundations::{SPACE, Theme};
use sleipnir_ui::navigation::pagination::Pagination;
use sleipnir_ui::navigation::stepper::{Orientation, Stepper};
use sleipnir_ui::palette::Pal;

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// The flow the steppers walk.
const FLOW: [&str; 4] = ["Account", "Plan", "Team", "Launch"];
/// A horizontal stepper's width: room for its labels and a connector between each.
const STEPPER_W: f32 = 520.0;
/// The pages of a long list, and of a short one.
const MANY: usize = 24;
const FEW: usize = 5;

/// A step press the gallery ignores.
fn nop(_: &mut App, _: usize, _: &mut Tx) {}

/// A page press the gallery ignores.
fn nop_page(_: &mut App, _: usize, _: &mut Tx) {}

fn stepper(t: Theme, key: &str, current: usize, orientation: Orientation) -> El {
    Stepper::new(key).steps(FLOW).current(current).orientation(orientation).on_step(nop).build(t)
}

fn pagination(t: Theme, key: &str, pages: usize, current: usize) -> El {
    Pagination::new(key, pages, current).on_page(nop_page).build(t)
}

fn steppers(t: Theme) -> El {
    // The end is every step done: a `current` past the last.
    let ends = [("Start", 0), ("Middle", 2), ("End", FLOW.len())];
    let mut rows: Vec<El> = ends
        .iter()
        .map(|(label, current)| {
            let key = format!("stepper-{}", label.to_lowercase());
            specimen(t, &format!("{key}-row"), label, vec![stepper(t, &key, *current, Orientation::Horizontal).w(STEPPER_W)])
        })
        .collect();
    let stacked =
        ends.iter().map(|(label, current)| stepper(t, &format!("stepper-{}-stacked", label.to_lowercase()), *current, Orientation::Vertical));
    rows.push(specimen(t, "stepper-stacked-row", "Stacked", vec![row().key("stepper-stacked").gap(SPACE.xxl).items_start().children(stacked)]));
    specimens("stepper-rows", rows)
}

fn paginations(t: Theme) -> El {
    specimens(
        "pagination-rows",
        vec![
            specimen(t, "pagination-few-row", "Few pages", vec![pagination(t, "pagination-few", FEW, 3)]),
            specimen(t, "pagination-start-row", "Many · start", vec![pagination(t, "pagination-start", MANY, 1)]),
            specimen(t, "pagination-middle-row", "Many · middle", vec![pagination(t, "pagination-middle", MANY, MANY / 2)]),
            specimen(t, "pagination-end-row", "Many · end", vec![pagination(t, "pagination-end", MANY, MANY)]),
        ],
    )
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "steps",
        "Steps & pages",
        "Steps through a flow, and pages through a long list.",
        vec![section(t, "stepper-section", "Stepper", steppers(t)), section(t, "pagination-section", "Pagination", paginations(t))],
    )
}
