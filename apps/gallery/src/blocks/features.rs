//! Feature store.
//!
//! A FilterBar over its chips, two FeatureGroups (one open on four cards — a New tag, one on, one
//! held off by the system — and one folded), and the FeatureSetup of a feature that is off in a
//! bordered box. Handlers do nothing: the specimens show how a block looks, and the presses and
//! keys are pinned by the blocks' tests.

use rune::{Cx, El, Tx, col};
use sleipnir_blocks::features::feature_card::FeatureCard;
use sleipnir_blocks::features::feature_group::FeatureGroup;
use sleipnir_blocks::features::feature_setup::FeatureSetup;
use sleipnir_blocks::features::filter_bar::FilterBar;
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::forms::setting_row::{SettingRow, ToggleRow};
use sleipnir_ui::foundations::{RADIUS, Theme, Tone};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// The setup example's box: tall enough for its column (265 pt), the room it keeps clear below,
/// and a margin over its icon.
const SETUP_BOX_H: f32 = 320.0;

/// A choice the gallery ignores.
fn nop_pick(_: &mut App, _: &str, _: &mut Tx) {}

/// A switch the gallery ignores.
fn nop_toggle(_: &mut App, _: bool, _: &mut Tx) {}

/// A fold the gallery ignores.
fn nop_fold(_: &mut App, _: bool, _: &mut Tx) {}

/// A press the gallery ignores.
fn nop(_: &mut App, _: &mut Tx) {}

fn filters(t: Theme) -> El {
    FilterBar::new("store-filter")
        .option("all", "All", 7)
        .option("writing", "Writing", 2)
        .option("meetings", "Meetings", 2)
        .option("developer", "Developer", 3)
        .selected("all")
        .on_select(nop_pick)
        .build(t)
}

/// One row of cards, so the page fits its window: one on and New, a Beta one with a note.
/// (Off and disabled cards are pinned by the block's tests.)
fn writing_cards(t: Theme) -> Vec<El> {
    vec![
        FeatureCard::new("dictation", "Dictation")
            .icon(&icons::WAVEFORM)
            .new_tag(true)
            .description("Speak anywhere and the words are typed for you.")
            .on(true)
            .on_toggle(nop_toggle)
            .build(t),
        FeatureCard::new("cleanup", "Smart cleanup")
            .icon(&icons::OUTLINE_TEXT)
            .tag("Beta", Tone::Info)
            .description("Tidies filler words and punctuation as you write.")
            .note("Text is rewritten on this Mac; nothing is sent anywhere.")
            .on_toggle(nop_toggle)
            .build(t),
    ]
}

fn developer_cards(t: Theme) -> Vec<El> {
    ["Terminal", "Snippets", "Inspector"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| FeatureCard::new(format!("dev-{i}"), name).icon(&icons::CODE).tag("Dev", Tone::Neutral).on_toggle(nop_toggle).build(t))
        .collect()
}

fn groups(t: Theme) -> El {
    col()
        .key("store-groups")
        .w_full()
        .gap(t.metrics().section_gap)
        .child(FeatureGroup::new("writing", "Writing").count(2).open(true).cards(writing_cards(t)).on_toggle(nop_fold).build(t))
        .child(FeatureGroup::new("developer", "Developer").count(3).cards_with(move || developer_cards(t)).on_toggle(nop_fold).build(t))
}

fn setup(t: Theme) -> El {
    let rows = [
        ToggleRow::new("Start when a call starts", true).on_toggle(nop_toggle).build(t).key("setup-row-0"),
        SettingRow::new("Calendar")
            .control(Button::new("Connect").variant(ButtonVariant::Neutral).on_press(nop).build(t.k))
            .build(t)
            .key("setup-row-1"),
    ];
    let mut screen = FeatureSetup::new("meetings", "Transcribe your meetings")
        .icon(&icons::WAVEFORM)
        .lead("Records your mic and call audio on this Mac. No bots join your calls.")
        .on_turn_on(nop);
    for row in rows {
        screen = screen.row(row);
    }
    col().key("setup-box").w_full().h(SETUP_BOX_H).radius(RADIUS.lg).border(t.hair, t.border_muted()).child(screen.build(t))
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "features",
        "Feature store",
        "Features to turn on: a filter bar, cards with their switches in folding groups, and the opt-in screen of one that is off.",
        vec![
            section(t, "filter", "Filter bar", filters(t)),
            section(t, "groups", "Groups and cards", groups(t)),
            section(t, "setup", "Setup", setup(t)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEF;
    use rune::Runtime;
    use sleipnir_shell::testing::{runtime_for, shown};
    use sleipnir_shell::views;

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&DEF), true);
        rt.update(|s, _| views::open(s, "features"));
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        rt
    }

    fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect).unwrap_or_default()
    }

    #[test]
    fn gallery_features_page_shows_the_bar_the_groups_and_the_setup_screen() {
        let rt = opened();
        for key in ["store-filter-all", "store-filter-developer", "writing-header", "dictation", "dictation-new", "meetings", "meetings-turn-on"] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        assert!(shown(&rt, "developer-header") && !shown(&rt, "dev-0"), "the folded group builds no cards");
    }

    #[test]
    fn gallery_features_page_setup_box_holds_the_whole_column() {
        let rt = opened();
        let (frame, button) = (rect(&rt, "setup-box"), rect(&rt, "meetings-turn-on"));
        assert_eq!(frame[3], SETUP_BOX_H);
        assert!(button[1] + button[3] <= frame[1] + frame[3], "the action is inside the box: {button:?} in {frame:?}");
        assert!(rect(&rt, "meetings-tile")[1] >= frame[1]);
    }

    /// The gallery window's height (`sleipnir.json`): the golden draws only what is above it.
    const WINDOW_H: f32 = 760.0;

    #[test]
    fn gallery_features_page_fits_one_window_so_its_golden_shows_every_section() {
        let rt = opened();
        let frame = rect(&rt, "setup-box");
        assert!(frame[1] + frame[3] <= WINDOW_H, "the setup box ends at {} in a window {WINDOW_H} tall", frame[1] + frame[3]);
    }

    #[test]
    fn gallery_features_page_lays_the_open_group_in_two_columns() {
        let rt = opened();
        let (a, b) = (rect(&rt, "dictation"), rect(&rt, "cleanup"));
        assert_eq!(a[1], b[1], "two cards a row: {a:?} {b:?}");
        assert!(b[0] > a[0] + a[2] && a[2] == b[2], "side by side, equal: {a:?} {b:?}");
    }
}
