//! Settings rows: a label above a card of rows, each a title on the left and its control on the
//! right; plain, described, icon, tagged, nested, toggles and managed rows.

use rune::{Cx, El, Tx, col};
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant, Link, Tag};
use sleipnir_ui::forms::section::FormSection;
use sleipnir_ui::forms::setting_row::{ManagedRow, SettingRow, ToggleRow};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme, Tone};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// A press the gallery ignores: the specimens show how a row looks, not what it does.
fn nop(_: &mut App, _: &mut Tx) {}

/// A toggle the gallery ignores.
fn nop_toggle(_: &mut App, _: bool, _: &mut Tx) {}

/// A settings panel's width, and a narrow one that makes the controls wrap.
const PANEL_W: f32 = 480.0;
const NARROW_W: f32 = 220.0;

fn choose(t: Theme, key: &str, label: &str) -> El {
    Button::new(label).variant(ButtonVariant::Neutral).on_press(nop).build(t.k).key(key.to_owned())
}

/// `sections` stacked in a panel `w` wide.
fn panel(key: &str, w: f32, sections: Vec<El>) -> El {
    col().key(key.to_owned()).w(w).gap(SPACE.xl).children(sections)
}

fn basics(t: Theme) -> El {
    panel(
        "basics-panel",
        PANEL_W,
        vec![
            FormSection::new("Basics")
                .row(SettingRow::new("Language").control(choose(t, "language-control", "English")).build(t).key("row-plain"))
                .row(
                    SettingRow::new("Screenshots folder")
                        .description("Where captures are saved after you take them.")
                        .control(choose(t, "folder-control", "Choose…"))
                        .build(t)
                        .key("row-described"),
                )
                .row(
                    SettingRow::new("Upload")
                        .description("The last upload failed.")
                        .description_ink(t.tone(Tone::Danger).fg)
                        .control(choose(t, "retry-control", "Retry"))
                        .build(t)
                        .key("row-ink"),
                )
                .build(t)
                .key("section-basics"),
        ],
    )
}

fn icons_and_tags(t: Theme) -> El {
    panel(
        "icons-panel",
        PANEL_W,
        vec![
            FormSection::new("Capture")
                .row(
                    SettingRow::new("Save to")
                        .icon(&icons::FOLDER)
                        .description("A folder on this Mac.")
                        .control(choose(t, "save-control", "Choose…"))
                        .build(t)
                        .key("row-icon"),
                )
                .row(SettingRow::new("Format").icon(&icons::CUBE).control(choose(t, "format-control", "PNG")).build(t).key("row-icon-plain"))
                .row(
                    SettingRow::new("Annotations")
                        .icon(&icons::EDIT)
                        .tag(Tag::new("Beta").tone(Tone::Accent))
                        .control(choose(t, "annotations-control", "Set up"))
                        .build(t)
                        .key("row-tagged"),
                )
                .row(
                    SettingRow::new("Default colour")
                        .nested()
                        .description("Starts under the title of the row above.")
                        .control(choose(t, "colour-control", "Red"))
                        .build(t)
                        .key("row-nested"),
                )
                .build(t)
                .key("section-icons"),
        ],
    )
}

fn toggles(t: Theme) -> El {
    panel(
        "toggles-panel",
        PANEL_W,
        vec![
            FormSection::new("Startup")
                .row(ToggleRow::new("Launch at login", true).on_toggle(nop_toggle).build(t).key("row-toggle-on"))
                .row(
                    ToggleRow::new("Show in the menu bar", false)
                        .description("Keeps the app one click away.")
                        .on_toggle(nop_toggle)
                        .build(t)
                        .key("row-toggle-off"),
                )
                .row(ToggleRow::new("Play sounds", true).icon(&icons::BULLET_LIST).on_toggle(nop_toggle).build(t).key("row-toggle-icon"))
                .row(
                    ToggleRow::new("Sound on error", false)
                        .nested()
                        .description("Under the row above.")
                        .on_toggle(nop_toggle)
                        .build(t)
                        .key("row-toggle-nested"),
                )
                .build(t)
                .key("section-toggles"),
        ],
    )
}

fn managed(t: Theme) -> El {
    panel(
        "managed-panel",
        PANEL_W,
        vec![
            FormSection::new("Policy")
                .row(ManagedRow::new("Check for updates", "Managed by your organisation.").build(t).key("row-managed"))
                .row(ManagedRow::new("Share diagnostics", "Managed by your organisation.").icon(&icons::LOCK).build(t).key("row-managed-icon"))
                .build(t)
                .key("section-managed"),
        ],
    )
}

fn accessory(t: Theme) -> El {
    panel(
        "accessory-panel",
        PANEL_W,
        vec![
            FormSection::new("Shortcuts")
                .accessory(Link::new("Advanced").text(TextRole::Label).on_press(nop).build(t))
                .row(SettingRow::new("Capture area").control(choose(t, "area-control", "⌘⇧4")).build(t).key("row-area"))
                .row(SettingRow::new("Capture window").control(choose(t, "window-control", "⌘⇧5")).build(t).key("row-window"))
                .build(t)
                .key("section-accessory"),
        ],
    )
}

fn narrow(t: Theme) -> El {
    panel(
        "narrow-panel",
        NARROW_W,
        vec![
            FormSection::new("Narrow")
                .row(SettingRow::new("Screenshots folder").control(choose(t, "narrow-control", "Choose a folder…")).build(t).key("row-narrow"))
                .row(ToggleRow::new("Launch at login", true).on_toggle(nop_toggle).build(t).key("row-narrow-toggle"))
                .build(t)
                .key("section-narrow"),
        ],
    )
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "settings",
        "Settings rows",
        "A label above a card of rows: a title on the left, its control on the right.",
        vec![
            section(t, "settings-basics", "Plain and described", basics(t)),
            section(t, "settings-icons", "Icon, tag and nested", icons_and_tags(t)),
            section(t, "settings-toggles", "Toggles: the whole row presses", toggles(t)),
            section(t, "settings-managed", "Managed", managed(t)),
            section(t, "settings-accessory", "Accessory on the label line", accessory(t)),
            section(t, "settings-narrow", "Narrow: the control wraps below", narrow(t)),
        ],
    )
}
