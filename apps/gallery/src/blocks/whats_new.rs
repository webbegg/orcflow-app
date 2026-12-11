//! What's new & states: a `WhatsNew` feed over a fixed day, and the three `StatePage`s side
//! by side in bordered boxes. Handlers do nothing; the blocks' behaviour is pinned by their own
//! tests.

use rune::{Cx, El, Tx, col};
use sleipnir_blocks::feed::state_page::StatePage;
use sleipnir_blocks::feed::whats_new::{Entry, WhatsNew};
use sleipnir_shell::App;
use sleipnir_ui::foundations::{RADIUS, Theme};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section, tiles};

/// The day the feed is read on: days since 1970-01-01 (Friday, 4 Oct 2024).
const TODAY: i64 = 20_000;
/// A state page's box.
/// Three side by side, and the gaps between, fit the page's text column.
const BOX_W: f32 = 248.0;
/// Tall enough for the empty page's badge, words and button above its foot room.
const BOX_H: f32 = 208.0;

fn feed(t: Theme) -> El {
    // A weekday this week, and one from the year before.
    WhatsNew::new("whats-new-feed")
        .today(TODAY)
        .entry(
            Entry::new("sounds", TODAY, "Sounds")
                .icon(&icons::WAVEFORM)
                .detail("Preview the tones the app plays when it finishes.")
                .action("Open", |_: &mut App, _: &mut Tx| {}),
        )
        .entry(
            Entry::new("shortcuts", TODAY - 1, "Shortcuts you can record")
                .icon(&icons::KEYBOARD)
                .detail("Pick any key combination for a command, and see it in the palette.")
                .action("Open", |_: &mut App, _: &mut Tx| {}),
        )
        .entry(
            Entry::new("sidebar", TODAY - 3, "A sidebar that folds")
                .icon(&icons::SIDEBAR)
                .detail("Group views under headings and collapse the ones you skip."),
        )
        .entry(
            Entry::new("launch", TODAY - 400, "Hello")
                .icon(&icons::FOLDER)
                .detail("The first release: windows, settings and a plugin host.")
                .action("Open", |_: &mut App, _: &mut Tx| {}),
        )
        .build(t)
}

fn framed(t: Theme, key: &str, state: StatePage) -> El {
    col().key(key.to_owned()).w(BOX_W).h(BOX_H).radius(RADIUS.lg).border(t.hair, t.border_muted()).clip_rounded(RADIUS.lg).child(state.build(t))
}

fn states(t: Theme) -> El {
    tiles(
        "whats-new-states",
        vec![
            framed(
                t,
                "state-empty-box",
                StatePage::empty("state-empty", "No screenshots")
                    .hint("Pictures you take land here.")
                    .icon(&icons::FILE_DOCUMENT)
                    .action("Take one", |_: &mut App, _: &mut Tx| {}),
            ),
            framed(t, "state-unavailable-box", StatePage::unavailable("state-unavailable", "Signed out").hint("Sign in to see your files.")),
            framed(
                t,
                "state-failed-box",
                StatePage::failed("state-failed", "Can't load the feed").hint("Check your connection.").on_retry(|_: &mut App, _: &mut Tx| {}),
            ),
        ],
    )
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "whats-new",
        "What's new & states",
        "A feed of dated changes grouped by day, and the pages that say a place is empty, unavailable or failed.",
        vec![
            section(t, "whats-new-feed-section", "What's new", feed(t)),
            section(t, "whats-new-states-section", "Empty, unavailable and failed", states(t)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEF;
    use sleipnir_shell::testing::{runtime_for, shown};
    use sleipnir_shell::views;

    #[test]
    fn gallery_whats_new_page_shows_the_feed_and_the_three_states_within_one_window() {
        let mut rt = runtime_for(App::new(&DEF), true);
        rt.update(|s, _| views::open(s, "whats-new"));
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        for key in [
            "whats-new-feed",
            "whats-new-feed-entry-sounds",
            "whats-new-feed-entry-launch",
            "state-empty",
            "state-unavailable",
            "state-failed",
            "state-failed-action",
        ] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        let top = |key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect[1]);
        assert_eq!(top("state-empty-box"), top("state-failed-box"), "the three boxes sit in one row");
        let window = DEF.window().size().1;
        let bottom =
            rt.elements().into_iter().find(|e| e.key.as_deref() == Some("state-failed-box")).map(|e| e.rect[1] + e.rect[3]).unwrap_or(f32::MAX);
        assert!(bottom <= window, "the states end at {bottom} in a window {window} tall");
    }
}
