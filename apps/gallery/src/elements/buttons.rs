//! Buttons & links: the kit's buttons in every variant, groups and split buttons, links,
//! disclosure arrows and labelled dividers.
//!
//! Kept to one window's height: each section's pieces share rows where they fit, so every
//! section shows in the page's golden.

use rune::{Cx, El, Tx, row};
use sleipnir_shell::App;
use sleipnir_ui::elements::button_group::{ButtonGroup, GroupItem};
use sleipnir_ui::elements::disclosure::{DisclosureArrow, DisclosureLink};
use sleipnir_ui::elements::divider::LabeledDivider;
use sleipnir_ui::elements::link::Link;
use sleipnir_ui::elements::split_button::SplitButton;
use sleipnir_ui::elements::{Button, ButtonVariant, IconButton, IconButtonVariant};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;

use super::{specimen, specimens};
use crate::page::{page, section};

/// A press that does nothing: the gallery shows looks, not behaviour.
fn nop(_: &mut App, _: &mut Tx) {}

/// The width of a labelled divider, so two share a row and each reads as a rule in a column.
const DIVIDER_W: f32 = 240.0;

fn kit_buttons(t: Theme) -> El {
    let variants = [
        ("Neutral", ButtonVariant::Neutral),
        ("Danger", ButtonVariant::Danger),
        ("Warning", ButtonVariant::Warning),
        ("Outline", ButtonVariant::Outline),
        ("Contrast", ButtonVariant::Contrast),
        ("Submit", ButtonVariant::Submit),
        ("Ghost", ButtonVariant::Ghost),
        ("Muted", ButtonVariant::GhostMuted),
        ("Faint", ButtonVariant::GhostFaint),
        ("Loading", ButtonVariant::Loading),
    ];
    let icon_variants = [
        ("Neutral", IconButtonVariant::Neutral),
        ("Contrast", IconButtonVariant::Contrast),
        ("Submit", IconButtonVariant::Submit),
        ("Ghost", IconButtonVariant::Ghost),
        ("Muted", IconButtonVariant::GhostMuted),
    ];
    specimens(
        "button-rows",
        vec![
            specimen(
                t,
                "buttons-variants",
                "Variants",
                variants
                    .into_iter()
                    .map(|(n, v)| Button::new(n).variant(v).on_press(nop).build(t.k).key(format!("button-{}", n.to_lowercase())))
                    .collect(),
            ),
            specimen(
                t,
                "icon-buttons",
                "IconButton",
                icon_variants
                    .into_iter()
                    .map(|(n, v)| {
                        IconButton::new(&icons::PLUS)
                            .variant(v)
                            .label(format!("Add ({n})"))
                            .on_press(nop)
                            .build(t.k)
                            .key(format!("icon-button-{}", n.to_lowercase()))
                    })
                    .collect(),
            ),
            specimen(
                t,
                "buttons-disabled",
                "Disabled",
                vec![
                    Button::new("Save").icon(&icons::CHECK).disabled(true).build(t.k).key("button-disabled"),
                    Button::new("Delete").variant(ButtonVariant::Danger).disabled(true).build(t.k).key("button-disabled-danger"),
                    IconButton::new(&icons::TRASH).label("Delete (disabled)").disabled(true).build(t.k).key("icon-button-disabled"),
                ],
            ),
        ],
    )
}

fn button_groups(t: Theme) -> El {
    specimens(
        "group-rows",
        vec![
            specimen(
                t,
                "groups-text",
                "Toggles",
                vec![
                    ButtonGroup::new("Text style")
                        .item(GroupItem::new("Bold").on_press(nop))
                        .item(GroupItem::new("Italic").selected(true).on_press(nop))
                        .item(GroupItem::new("Underline").on_press(nop))
                        .build(t)
                        .key("group-text"),
                    ButtonGroup::new("Order")
                        .item(GroupItem::new("Back").on_press(nop))
                        .item(GroupItem::new("Forward").disabled(true))
                        .build(t)
                        .key("group-disabled"),
                ],
            ),
            specimen(
                t,
                "groups-icons",
                "Icons",
                vec![
                    ButtonGroup::new("Page")
                        .item(GroupItem::new("Previous").icon(&icons::CHEVRON_LEFT).icon_only().on_press(nop))
                        .item(GroupItem::new("Next").icon(&icons::CHEVRON_RIGHT).icon_only().on_press(nop))
                        .build(t)
                        .key("group-pager"),
                    ButtonGroup::new("View")
                        .item(GroupItem::new("List").icon(&icons::BULLET_LIST).selected(true).on_press(nop))
                        .item(GroupItem::new("Split").icon(&icons::SPLIT).on_press(nop))
                        .item(GroupItem::new("Unified").icon(&icons::UNIFIED).on_press(nop))
                        .build(t)
                        .key("group-view"),
                ],
            ),
        ],
    )
}

fn split_buttons(t: Theme) -> El {
    specimens(
        "split-rows",
        vec![specimen(
            t,
            "splits-states",
            "Closed, open",
            vec![
                SplitButton::new("Open", "More ways to open").icon(&icons::FOLDER).on_press(nop).on_menu(nop).build(t).key("split-closed"),
                SplitButton::new("Open", "More ways to open")
                    .icon(&icons::FOLDER)
                    .expanded(true)
                    .on_press(nop)
                    .on_menu(nop)
                    .build(t)
                    .key("split-open"),
                SplitButton::new("Publish", "More ways to publish").disabled(true).build(t).key("split-disabled"),
            ],
        )],
    )
}

fn links(t: Theme) -> El {
    let sentence = row()
        .key("link-sentence")
        .gap(SPACE.xs)
        .center_y()
        .child(t.typeset(TextRole::Row, "Read the").key("before"))
        .child(Link::new("documentation").href("https://example.com/docs").build(t).key("link-inline"))
        .child(t.typeset(TextRole::Row, "to learn more.").key("after"));
    specimens(
        "link-rows",
        vec![
            specimen(
                t,
                "links-accent",
                "Accent",
                vec![Link::new("Documentation").href("https://example.com/docs").build(t).key("link-accent"), sentence],
            ),
            specimen(
                t,
                "links-muted",
                "Muted",
                vec![
                    Link::new("Privacy").href("https://example.com/privacy").muted().text(TextRole::Meta).build(t).key("link-privacy"),
                    Link::new("Terms").href("https://example.com/terms").muted().text(TextRole::Meta).build(t).key("link-terms"),
                ],
            ),
            specimen(
                t,
                "links-external",
                "External, action",
                vec![
                    Link::new("Release notes").href("https://example.com/notes").external().build(t).key("link-external"),
                    Link::new("Status").href("https://example.com/status").muted().external().build(t).key("link-external-muted"),
                    Link::new("Undo").on_press(nop).build(t).key("link-action"),
                ],
            ),
        ],
    )
}

fn disclosure(t: Theme) -> El {
    let arrow = |key: &str, label: &str, open: bool| {
        row()
            .key(key.to_owned())
            .gap(SPACE.xs)
            .center_y()
            .child(DisclosureArrow::new(open).build(t).key("arrow"))
            .child(t.typeset(TextRole::Row, label.to_owned()).key("label"))
    };
    specimens(
        "disclosure-rows",
        vec![specimen(
            t,
            "disclosure-all",
            "Arrow, link",
            vec![
                arrow("arrow-closed", "Closed", false),
                arrow("arrow-open", "Open", true),
                DisclosureLink::new("Advanced").on_toggle(nop).build(t).key("disclosure-closed"),
                DisclosureLink::new("Advanced").open(true).on_toggle(nop).build(t).key("disclosure-open"),
            ],
        )],
    )
}

fn dividers(t: Theme) -> El {
    let sized = |e: El, key: &str| row().key(key.to_owned()).w(DIVIDER_W).child(e);
    specimens(
        "divider-rows",
        vec![specimen(
            t,
            "dividers-labelled",
            "Centred, leading",
            vec![
                sized(LabeledDivider::new("or").build(t).key("divider-centred"), "divider-centred-row"),
                sized(LabeledDivider::new("Yesterday").leading().build(t).key("divider-leading"), "divider-leading-row"),
            ],
        )],
    )
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(
        t,
        "buttons",
        "Buttons & links",
        "The kit's buttons in every variant, groups and split buttons, links, disclosure arrows and labelled dividers.",
        vec![
            section(t, "buttons", "Button (kit)", kit_buttons(t)),
            section(t, "groups", "ButtonGroup", button_groups(t)),
            section(t, "splits", "SplitButton", split_buttons(t)),
            section(t, "links", "Link", links(t)),
            section(t, "disclosure", "Disclosure", disclosure(t)),
            section(t, "dividers", "LabeledDivider", dividers(t)),
        ],
    )
}
