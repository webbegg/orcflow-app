//! Panes & docks.
//!
//! The window's shell in miniature (a sidebar on the ground, then the raised panel with its
//! titlebar, main and side regions and an open dock), two splits, the edge a pane is dragged
//! by, and a dock with its own. Every frame is a fixed size so the page keeps to one window's
//! height; handlers do nothing: the splits' and handles' behaviour is pinned by their unit
//! tests, not by a live demo.

use rune::{Cx, El, col, el, row};
use sleipnir_shell::App;
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::layout::SplitAxis;
use sleipnir_ui::layout::app_shell::AppShell;
use sleipnir_ui::layout::dock::BottomDock;
use sleipnir_ui::layout::resize::{HandleAxis, ResizeHandle, Side};
use sleipnir_ui::layout::split::split_pane;
use sleipnir_ui::palette::Pal;

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// The miniature window: wide as the page's text column, as tall as a shell wants to show.
const SHELL_W: f32 = 660.0;
const SHELL_H: f32 = 200.0;
const SHELL_SIDEBAR_W: f32 = 120.0;
const SHELL_SIDE_W: f32 = 160.0;
const SHELL_BAR_H: f32 = 32.0;
const SHELL_DOCK_H: f32 = 56.0;
/// The smaller frames: two side by side beside a specimen's label.
const FRAME_W: f32 = 320.0;
const FRAME_H: f32 = 130.0;
/// Where the sample column edge sits in its frame, and the sample dock's height.
const EDGE_X: f32 = 110.0;
const SAMPLE_DOCK_H: f32 = 48.0;

/// A fixed-size window `w` by `h` holding `child`, with a hairline round it.
fn frame(t: Theme, key: &str, w: f32, h: f32, child: El) -> El {
    col().key(key.to_owned()).w(w).h(h).radius(RADIUS.lg).border(t.hair, t.border_muted()).clip_rounded(RADIUS.lg).child(child)
}

/// A pane's stand-in: its name, centred.
fn note(t: Theme, key: &str, text: &str) -> El {
    col().key(key.to_owned()).w_full().h_full().center().child(t.typeset(TextRole::Description, text).key(format!("{key}-text")))
}

fn sidebar(t: Theme) -> El {
    col()
        .key("shell-nav")
        .role("navigation")
        .label("Views")
        .w_full()
        .h_full()
        .padding(SPACE.sm)
        .gap(SPACE.xs)
        .child(t.typeset(TextRole::Row, "Library").key("shell-nav-library"))
        .child(t.typeset(TextRole::Row, "Shared").key("shell-nav-shared"))
        .child(t.typeset(TextRole::Row, "Trash").key("shell-nav-trash"))
}

fn titlebar(t: Theme) -> El {
    row().key("shell-bar").w_full().h(SHELL_BAR_H).px(SPACE.md).center_y().child(t.typeset(TextRole::Title, "Library").key("shell-bar-title"))
}

fn shell(t: Theme) -> El {
    let dock = BottomDock::new(
        "shell-dock",
        row()
            .key("shell-dock-body")
            .w_full()
            .h_full()
            .px(SPACE.md)
            .py(SPACE.sm)
            .child(t.typeset(TextRole::Code, "$ capture --list").key("shell-dock-text")),
    )
    .height(SHELL_DOCK_H)
    .label("Terminal")
    .build(t);
    let shell = AppShell::new("shell")
        .sidebar(sidebar(t))
        .sidebar_width(SHELL_SIDEBAR_W)
        .titlebar(titlebar(t))
        .main(note(t, "shell-page", "main"))
        .side(note(t, "shell-inspector", "side"))
        .side_width(SHELL_SIDE_W)
        .side_label("Details")
        .dock(dock)
        .build(t);
    frame(t, "shell-frame", SHELL_W, SHELL_H, shell)
}

fn splits(t: Theme) -> El {
    let split = |key: &str, axis: SplitAxis, ratio: f32| {
        let (a, b) = (note(t, &format!("{key}-a"), "first"), note(t, &format!("{key}-b"), "second"));
        frame(t, &format!("{key}-frame"), FRAME_W, FRAME_H, split_pane(t, axis, ratio, a, b).key(key.to_owned()).build(t.k))
    };
    row().key("splits").gap(SPACE.md).child(split("split-h", SplitAxis::Horizontal, 0.4)).child(split("split-v", SplitAxis::Vertical, 0.5))
}

/// A hairline `at` in from a frame's start, along its length: the edge a handle sits on.
fn rule(t: Theme, key: &str, axis: HandleAxis, at: f32) -> El {
    let rule = el().key(key.to_owned()).fill(t.p.border_muted).a11y_hidden();
    match axis {
        HandleAxis::Column => rule.pin(Some(at - t.hair / 2.0), Some(0.0), None, Some(0.0)).w(t.hair),
        HandleAxis::Row => rule.pin(Some(0.0), Some(at - t.hair / 2.0), Some(0.0), None).h(t.hair),
    }
}

/// A column edge: the handle is the invisible strip over the hairline, the cursor its only hint.
fn column_edge(t: Theme) -> El {
    let panes = row()
        .key("edge-panes")
        .w_full()
        .h_full()
        .child(el().key("edge-side").w(EDGE_X).h_full().child(note(t, "edge-side-note", "sidebar")))
        .child(col().key("edge-main").grow(1.0).h_full().center().child(note(t, "edge-main-note", "8 pt strip, centred")));
    let content = el()
        .key("edge-content")
        .w_full()
        .h_full()
        .child(panes)
        .child(rule(t, "edge-rule", HandleAxis::Column, EDGE_X))
        .child(ResizeHandle::new("edge-handle", EDGE_X).range(SHELL_SIDEBAR_W, SHELL_W).default_width(EDGE_X).width(EDGE_X).build(t));
    frame(t, "edge-frame", FRAME_W, FRAME_H, content)
}

/// A dock, open, with a row handle on its top edge.
fn dock_edge(t: Theme) -> El {
    let dock = BottomDock::new(
        "sample-dock",
        row()
            .key("sample-dock-body")
            .w_full()
            .h_full()
            .px(SPACE.md)
            .py(SPACE.sm)
            .child(t.typeset(TextRole::Code, "$ tail -f capture.log").key("sample-dock-text")),
    )
    .height(SAMPLE_DOCK_H)
    .label("Log")
    .build(t);
    let top = FRAME_H - SAMPLE_DOCK_H - t.hair;
    let content = el()
        .key("dock-content")
        .w_full()
        .h_full()
        .child(
            col()
                .key("dock-stack")
                .w_full()
                .h_full()
                .child(el().key("dock-above").w_full().grow(1.0).min_h(0.0).child(note(t, "dock-main-note", "main")))
                .child(dock),
        )
        .child(
            ResizeHandle::new("dock-handle", top)
                .axis(HandleAxis::Row)
                .side(Side::Leading)
                .range(SAMPLE_DOCK_H, FRAME_H)
                .default_width(SAMPLE_DOCK_H)
                .label("Resize log")
                .width(SAMPLE_DOCK_H)
                .build(t),
        );
    frame(t, "dock-frame", FRAME_W, FRAME_H, content)
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let shell = specimens("shell-specimens", vec![specimen(t, "shell-row", "All slots", vec![shell(t)])]);
    let split = specimens("split-specimens", vec![specimen(t, "split-row", "Both axes", vec![splits(t)])]);
    let edges = specimens(
        "edge-specimens",
        vec![specimen(t, "edge-row", "Column, row", vec![row().key("edges").gap(SPACE.md).child(column_edge(t)).child(dock_edge(t))])],
    );
    page(
        t,
        "panes",
        "Panes & docks",
        "The window's shell, panes split and resized by their edges, and a dock along the bottom.",
        vec![
            section(t, "shell-section", "AppShell", shell),
            section(t, "split-section", "SplitPane", split),
            section(t, "edge-section", "ResizeHandle and BottomDock", edges),
        ],
    )
}
