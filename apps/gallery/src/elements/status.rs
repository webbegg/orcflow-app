//! Tags and status: tags in every tone, status pills, status dots, and the kit's badges.

use rune::{Cx, El, row};
use sleipnir_shell::App;
use sleipnir_ui::elements::{Badge, BadgeVariant, StatusDot, StatusPill, Tag};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme, Tone};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;

use super::{specimen, specimens};
use crate::page::{page, section};

/// A dot beside the word that says what it means.
fn dot_row(t: Theme, key: &str, dot: StatusDot, label: &str) -> El {
    row().key(key.to_owned()).gap(SPACE.sm).center_y().child(dot.build(t)).child(t.typeset(TextRole::Row, label).key("label"))
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let tones = |f: &dyn Fn(Tone) -> El| -> Vec<El> { Tone::ALL.iter().map(|&x| f(x)).collect() };
    let tags = specimens(
        "tag-rows",
        vec![
            specimen(t, "tags-tones", "Tones", tones(&|x| Tag::new(x.name()).tone(x).build(t).key(format!("tag-{}", x.name().to_lowercase())))),
            specimen(
                t,
                "tags-icons",
                "With an icon",
                vec![
                    Tag::new("Verified").tone(Tone::Success).icon(&icons::CHECK_SMALL).build(t).key("tag-verified"),
                    Tag::new("Locked").icon(&icons::LOCK).build(t).key("tag-locked"),
                    Tag::new("Expired").tone(Tone::Danger).icon(&icons::WARNING).build(t).key("tag-expired"),
                ],
            ),
        ],
    );
    let pills = specimens(
        "pill-rows",
        vec![
            specimen(
                t,
                "pills-states",
                "States",
                vec![
                    StatusPill::new("Connected").tone(Tone::Success).build(t).key("pill-connected"),
                    StatusPill::new("Syncing").tone(Tone::Info).build(t).key("pill-syncing"),
                    StatusPill::new("Waiting").tone(Tone::Warning).build(t).key("pill-waiting"),
                    StatusPill::new("Offline").build(t).key("pill-offline"),
                ],
            ),
            specimen(t, "pills-live", "Live", vec![StatusPill::new("Recording").tone(Tone::Danger).live(true).build(t).key("pill-recording")]),
        ],
    );
    let dots = specimens(
        "dot-rows",
        vec![
            specimen(t, "dots-tones", "Tones", tones(&|x| dot_row(t, &format!("dot-{}", x.name().to_lowercase()), StatusDot::new(x), x.name()))),
            specimen(
                t,
                "dots-states",
                "Live and off",
                vec![
                    dot_row(t, "dot-live", StatusDot::new(Tone::Danger).pulsing(true), "Listening"),
                    dot_row(t, "dot-off", StatusDot::new(Tone::Neutral).hollow(true), "Disabled"),
                ],
            ),
        ],
    );
    let badges = specimens(
        "badge-rows",
        vec![specimen(
            t,
            "badges-variants",
            "Variants",
            [("Neutral", BadgeVariant::Neutral), ("Accent", BadgeVariant::Accent), ("Subtle", BadgeVariant::Subtle)]
                .into_iter()
                .map(|(n, v)| Badge::new(n).variant(v).build(t.k).key(format!("badge-{}", n.to_lowercase())))
                .collect(),
        )],
    );
    page(
        t,
        "status",
        "Tags & status",
        "A tag names a kind; a pill reports a state that holds now; a dot sits beside the word that says it.",
        vec![
            section(t, "tags", "Tag", tags),
            section(t, "pills", "StatusPill", pills),
            section(t, "dots", "StatusDot", dots),
            section(t, "badges", "Badge (kit)", badges),
        ],
    )
}
