//! Progress & loading: spinners, progress bars, meters, and room held for what is loading.

use rune::{Cx, El, Tx};
use sleipnir_shell::App;
use sleipnir_ui::feedback::loading::{ShimmerText, Skeleton};
use sleipnir_ui::feedback::meter::{CountdownRing, LevelMeter, RingMeter, RingSize};
use sleipnir_ui::feedback::progress::ProgressLine;
use sleipnir_ui::feedback::{Loader, Progress, ProgressCircle, Spinner};
use sleipnir_ui::foundations::{Theme, Tone};
use sleipnir_ui::palette::Pal;

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// How wide a bar specimen is.
const BAR_W: f32 = 320.0;
/// How wide the skeleton rows are.
const ROWS_W: f32 = 360.0;
/// The skeleton's rows.
const SKELETON_ROWS: usize = 4;
/// A block skeleton's size: an avatar, and a line of text.
const AVATAR: f32 = 40.0;
const LINE: (f32, f32) = (160.0, 12.0);

/// A press the gallery ignores: the specimens show how a piece looks, not what it does.
fn nop(_: &mut App, _: &mut Tx) {}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let spinners = specimens(
        "spinner-rows",
        vec![
            specimen(
                t,
                "spinners-radar",
                "Spinner",
                vec![Spinner::new().build(t.k).key("spinner"), Spinner::new().size(24.0).color(t.accent()).build(t.k).key("spinner-large")],
            ),
            specimen(
                t,
                "spinners-loader",
                "Loader",
                vec![Loader::new().build(t.k).key("loader"), Loader::new().size(24.0).build(t.k).key("loader-large")],
            ),
        ],
    );
    let kit = specimens(
        "kit-progress-rows",
        vec![
            specimen(
                t,
                "kit-bars",
                "Progress (kit)",
                vec![
                    Progress::new(Some(0.42)).label("Upload").show_value().build(t.k).w(BAR_W).key("kit-bar"),
                    Progress::new(None).label("Preparing").build(t.k).w(BAR_W).key("kit-bar-indeterminate"),
                ],
            ),
            specimen(
                t,
                "kit-circles",
                "ProgressCircle",
                vec![
                    ProgressCircle::new(0.0).label("Not started").build(t.k).key("kit-circle-0"),
                    ProgressCircle::new(0.42).label("Upload").size(24.0).build(t.k).key("kit-circle-42"),
                    ProgressCircle::new(1.0).label("Done").size(32.0).build(t.k).key("kit-circle-100"),
                ],
            ),
        ],
    );
    let line = |line: ProgressLine| line.build(t).w(BAR_W);
    let lines = specimens(
        "line-rows",
        vec![
            specimen(t, "line-zero", "At 0", vec![line(ProgressLine::new("line-zero-bar", Some(0.0)).stage("Starting").label("Download"))]),
            specimen(t, "line-some", "At 42%", vec![line(ProgressLine::new("line-some-bar", Some(0.42)).stage("Downloading").label("Download"))]),
            specimen(t, "line-done", "At 100%", vec![line(ProgressLine::new("line-done-bar", Some(1.0)).stage("Done").label("Download"))]),
            specimen(
                t,
                "line-unknown",
                "Indeterminate",
                vec![line(ProgressLine::new("line-unknown-bar", None).stage("Preparing").label("Preparing"))],
            ),
            specimen(
                t,
                "line-cancel",
                "With cancel",
                vec![line(
                    ProgressLine::new("line-cancel-bar", Some(0.42))
                        .stage("Downloading")
                        .label("Download")
                        .cancel_label("Cancel download")
                        .on_cancel(nop),
                )],
            ),
        ],
    );
    let rings = specimen(
        t,
        "meters-ring",
        "RingMeter",
        vec![
            RingMeter::new("ring-0", 0.0).label("Disk used, empty").build(t),
            RingMeter::new("ring-42", 0.42).label("Disk used").build(t),
            RingMeter::new("ring-100", 1.0).tone(Tone::Danger).label("Disk used, full").build(t),
            RingMeter::new("ring-small", 0.7).size(RingSize::Small).label("Battery").tone(Tone::Success).build(t),
            RingMeter::new("ring-large", 0.42).size(RingSize::Large).label("Storage").build(t),
        ],
    );
    let levels = specimen(
        t,
        "meters-level",
        "LevelMeter",
        vec![
            LevelMeter::new("level-idle", 0.0).label("Microphone level, idle").build(t),
            LevelMeter::new("level-low", 0.3).label("Microphone level, low").build(t),
            LevelMeter::new("level-high", 0.9).label("Microphone level, high").build(t),
        ],
    );
    let countdowns = specimen(
        t,
        "meters-countdown",
        "CountdownRing",
        vec![
            CountdownRing::new("count-full", 1.0).label("Dismiss, closes in 5 seconds").on_press(nop).build(t),
            CountdownRing::new("count-most", 0.6).label("Dismiss, closes in 3 seconds").on_press(nop).build(t),
            CountdownRing::new("count-little", 0.2).label("Dismiss, closes in 1 second").on_press(nop).build(t),
        ],
    );
    let meters = specimens("meter-rows", vec![rings, levels, countdowns]);
    let loading = specimens(
        "loading-rows",
        vec![
            specimen(t, "loading-rows-skeleton", "Skeleton rows", vec![Skeleton::rows("skeleton-rows", SKELETON_ROWS).build(t).w(ROWS_W)]),
            specimen(
                t,
                "loading-blocks",
                "Skeleton block",
                vec![
                    Skeleton::block("skeleton-avatar", AVATAR, AVATAR).label("Loading avatar").build(t),
                    Skeleton::block("skeleton-line", LINE.0, LINE.1).label("Loading name").build(t),
                ],
            ),
            specimen(t, "loading-shimmer", "ShimmerText", vec![ShimmerText::new("shimmer-text", "Working…").build(t)]),
        ],
    );
    page(
        t,
        "progress",
        "Progress & loading",
        "How far along, room held for what is loading, and values at a glance.",
        vec![
            section(t, "spinners", "Spinners", spinners),
            section(t, "progress-bars", "Progress", specimens("progress-groups", vec![kit, lines])),
            section(t, "meters", "Meters", meters),
            section(t, "loading", "Loading", loading),
        ],
    )
}
