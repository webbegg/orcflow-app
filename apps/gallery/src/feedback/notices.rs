//! Alerts & empty states.
//!
//! Alerts in each tone, banners, callouts, and what a page shows when it has nothing.

use rune::{Cx, El, Tx, col, row};
use sleipnir_shell::App;
use sleipnir_ui::feedback::alert::{Alert, Banner, Callout};
use sleipnir_ui::feedback::empty::{EmptyState, UnavailableReason, UnavailableState};
use sleipnir_ui::foundations::{RADIUS, SPACE, Theme, Tone};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// A press the gallery ignores: the specimens show how a notice looks, not what it does.
fn nop(_: &mut App, _: &mut Tx) {}

/// The width of a panel of notices, and the size of a page-sized frame.
const PANEL_W: f32 = 480.0;
const FRAME_W: f32 = 360.0;
const FRAME_H: f32 = 240.0;

/// What each tone's alert says: a title and a detail.
fn copy(tone: Tone) -> (&'static str, &'static str) {
    match tone {
        Tone::Neutral => ("Saved to your library", "Everything in this folder is kept in sync."),
        Tone::Accent => ("New: annotations", "Draw on a capture before you share it."),
        Tone::Success => ("Backup finished", "Your 1,204 captures are safe."),
        Tone::Warning => ("Storage is almost full", "Free up space to keep capturing."),
        Tone::Danger => ("Couldn't sync", "Check your connection, then try again."),
        Tone::Info => ("Captures are private", "Only people you share a link with can see them."),
    }
}

fn stack(key: &str, items: Vec<El>) -> El {
    col().key(key.to_owned()).w(PANEL_W).gap(SPACE.sm).children(items)
}

fn alerts(t: Theme) -> El {
    let mut items: Vec<El> = Tone::ALL
        .into_iter()
        .map(|tone| {
            let (title, detail) = copy(tone);
            Alert::new(format!("alert-{}", tone.name().to_lowercase()), title).tone(tone).detail(detail).build(t)
        })
        .collect();
    items.push(
        Alert::new("alert-controls", "Couldn't upload 3 captures")
            .tone(Tone::Danger)
            .detail("The server said no. Retry now, or dismiss this and try later.")
            .on_action("Retry", nop)
            .on_dismiss(nop)
            .build(t),
    );
    items.push(Alert::new("alert-title-only", "Copied to the clipboard").tone(Tone::Success).build(t));
    stack("alerts-stack", items)
}

fn banners(t: Theme) -> El {
    stack(
        "banners-stack",
        vec![
            Banner::new("banner-info", "Version 2.4 adds annotations.").tone(Tone::Info).on_action("What's new", nop).build(t),
            Banner::new("banner-warning", "You're offline. Captures will upload when you're back.").tone(Tone::Warning).on_dismiss(nop).build(t),
        ],
    )
}

fn callouts(t: Theme) -> El {
    stack(
        "callouts-stack",
        vec![
            Callout::new("callout-note", "Captures are named by the time you took them, and kept in the folder you chose.").build(t),
            Callout::new("callout-warning", "Deleting a folder removes its captures from every device.")
                .title("Careful")
                .tone(Tone::Warning)
                .build(t),
        ],
    )
}

/// `body` in a page-sized frame, as the pane it would fill.
fn frame(t: Theme, key: &str, body: El) -> El {
    col().key(key.to_owned()).w(FRAME_W).h(FRAME_H).radius(RADIUS.lg).border(t.hair, t.border_muted()).child(body)
}

fn empties(t: Theme) -> El {
    row()
        .key("empties-row")
        .w_full()
        .flex_wrap()
        .gap(SPACE.lg)
        .child(frame(t, "empty-bare-frame", EmptyState::new("empty-bare", &icons::FOLDER, "No captures yet").build(t)))
        .child(frame(
            t,
            "empty-full-frame",
            EmptyState::new("empty-full", &icons::FOLDER, "No captures yet")
                .hint("Take one with the shortcut, or drop an image here.")
                .on_action("Take a capture", nop)
                .build(t),
        ))
}

fn unavailable(t: Theme) -> El {
    row()
        .key("unavailable-row")
        .w_full()
        .flex_wrap()
        .gap(SPACE.lg)
        .child(frame(
            t,
            "unavailable-failed-frame",
            UnavailableState::new("unavailable-failed", UnavailableReason::Failed, "Can't reach the server")
                .detail("Check that it is running and that you're online, then try again.")
                .on_action("Retry", nop)
                .on_secondary("Close tab", nop)
                .build(t),
        ))
        .child(frame(
            t,
            "unavailable-locked-frame",
            UnavailableState::new("unavailable-locked", UnavailableReason::Locked, "You're signed out")
                .detail("Sign in again to see this server's sessions.")
                .on_action("Sign in", nop)
                .build(t),
        ))
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "notices",
        "Alerts & empty states",
        "Notices in a tone, and what a page shows when it has nothing.",
        vec![
            section(t, "notices-alerts", "Alert", alerts(t)),
            section(t, "notices-banners", "Banner", banners(t)),
            section(t, "notices-callouts", "Callout", callouts(t)),
            section(t, "notices-empty", "EmptyState", empties(t)),
            section(t, "notices-unavailable", "UnavailableState", unavailable(t)),
        ],
    )
}
