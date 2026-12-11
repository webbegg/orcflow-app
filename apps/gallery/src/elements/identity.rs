//! Avatars & chips: faces and stacks of them, icon tiles, and filter chips.

use rune::{Cx, El, Tx, row};
use sleipnir_shell::App;
use sleipnir_ui::elements::avatar::{Avatar, AvatarGroup, AvatarSize};
use sleipnir_ui::elements::chip::Chip;
use sleipnir_ui::elements::icon_tile::{IconTile, TILE_LG, TILE_MD, TILE_SM};
use sleipnir_ui::foundations::{SPACE, Theme, Tone};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;

use super::{specimen, specimens};
use crate::page::{page, section};

/// Names for the faces in the stacks.
const PEOPLE: [&str; 7] = ["Ada Lovelace", "Grace Hopper", "Linus Torvalds", "Margaret Hamilton", "Alan Turing", "Edsger Dijkstra", "Barbara Liskov"];

/// A press the gallery ignores: the specimens show how a chip looks, not what it does.
fn nop(_: &mut App, _: &mut Tx) {}

/// A bar of chips, `SPACE.sm` apart so each one's focus ring has room.
fn bar(key: &str, chips: Vec<El>) -> El {
    row().key(key.to_owned()).gap(SPACE.sm).center_y().children(chips)
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let sizes = AvatarSize::ALL;
    let slug = |s: AvatarSize| format!("{}", s.px());
    let avatars = specimens(
        "avatar-rows",
        vec![
            specimen(
                t,
                "avatars-sizes",
                "Sizes",
                sizes.map(|s| Avatar::new("Ada Lovelace").size(s).build(t).key(format!("avatar-{}", slug(s)))).into(),
            ),
            specimen(
                t,
                "avatars-tints",
                "Tint from the name",
                ["Grace Hopper", "Linus Torvalds", "Margaret Hamilton", "Alan Turing", "Edsger Dijkstra", "Barbara Liskov", "Ken Thompson"]
                    .into_iter()
                    .map(|n| Avatar::new(n).size(AvatarSize::Lg).build(t).key(format!("tint-{}", n.to_lowercase().replace(' ', "-"))))
                    .collect(),
            ),
            specimen(
                t,
                "avatars-icon",
                "Icon",
                sizes.map(|s| Avatar::new("Project").size(s).icon(&icons::FOLDER).build(t).key(format!("icon-{}", slug(s)))).into(),
            ),
            specimen(
                t,
                "avatars-square",
                "Square",
                sizes.map(|s| Avatar::new("Sleipnir").size(s).square().build(t).key(format!("square-{}", slug(s)))).into(),
            ),
        ],
    );
    let group = |n: usize, size: AvatarSize| AvatarGroup::new(PEOPLE.into_iter().take(n).map(Avatar::new).collect()).size(size).build(t);
    let groups = specimens(
        "group-rows",
        vec![
            specimen(t, "groups-three", "3 faces", vec![group(3, AvatarSize::Md).key("group-3"), group(3, AvatarSize::Lg).key("group-3-lg")]),
            specimen(t, "groups-seven", "7 faces, +3", vec![group(7, AvatarSize::Md).key("group-7"), group(7, AvatarSize::Lg).key("group-7-lg")]),
        ],
    );
    let tiles = specimens(
        "tile-rows",
        vec![
            specimen(
                t,
                "tiles-sizes",
                "Sizes",
                [("sm", TILE_SM), ("md", TILE_MD), ("lg", TILE_LG)]
                    .map(|(n, s)| IconTile::new(&icons::CUBE).size(s).build(t).key(format!("tile-{n}")))
                    .into(),
            ),
            specimen(
                t,
                "tiles-tones",
                "Tones",
                Tone::ALL.iter().map(|&x| IconTile::new(&icons::CUBE).tone(x).build(t).key(format!("tile-{}", x.name().to_lowercase()))).collect(),
            ),
        ],
    );
    let filter = [("All", 24, true), ("Stable", 18, false), ("Beta", 5, false), ("Experimental", 1, false)];
    let features = [("Voice", true), ("Search", false), ("Sync", true)];
    let tokens = ["rust", "rune", "gpu"];
    let chips = specimens(
        "chip-rows",
        vec![
            specimen(
                t,
                "chips-filter",
                "Filter bar",
                vec![bar(
                    "filter-bar",
                    filter
                        .map(|(n, count, on)| {
                            Chip::new(n).count(count).selected(on).on_press(nop).build(t).key(format!("filter-{}", n.to_lowercase()))
                        })
                        .into(),
                )],
            ),
            specimen(
                t,
                "chips-multi",
                "Multi-select",
                vec![bar(
                    "multi-bar",
                    features
                        .map(|(n, on)| Chip::new(n).multi().selected(on).on_press(nop).build(t).key(format!("multi-{}", n.to_lowercase())))
                        .into(),
                )],
            ),
            specimen(
                t,
                "chips-removable",
                "Removable",
                vec![bar("token-bar", tokens.map(|n| Chip::new(n).on_remove(nop).build(t).key(format!("token-{n}"))).into())],
            ),
        ],
    );
    page(
        t,
        "identity",
        "Avatars & chips",
        "Avatars and stacks of them, icon tiles, and filter chips.",
        vec![
            section(t, "avatar", "Avatar", avatars),
            section(t, "avatar-group", "AvatarGroup", groups),
            section(t, "icon-tile", "IconTile", tiles),
            section(t, "chip", "Chip", chips),
        ],
    )
}
