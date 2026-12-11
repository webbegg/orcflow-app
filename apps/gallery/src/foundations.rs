//! The foundations pages: colours, typography, spacing and radius, elevation, motion.

use rune::{Color, Cx, El, col, el, row, text};
use sleipnir_shell::App;
use sleipnir_ui::foundations::motion::TOKENS;
use sleipnir_ui::foundations::radius::{CAPSULE_CHIP_INSET, CAPSULE_ROW_INSET, inner};
use sleipnir_ui::foundations::{Density, Elevation, RADIUS, SPACE, TextRole, Theme, Tone};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section, tiles};

const SWATCH_W: f32 = 96.0;
const SWATCH_H: f32 = 48.0;
/// The name column of the typography and motion tables.
const NAME_W: f32 = 112.0;
/// A tone tag's height.
const TAG_H: f32 = 20.0;

fn swatch(t: Theme, name: &str, c: Color) -> El {
    col()
        .key(format!("swatch-{name}"))
        .w(SWATCH_W)
        .gap(SPACE.xs)
        .child(el().key("chip").w(SWATCH_W).h(SWATCH_H).radius(RADIUS.md).fill(c).border(t.hair, t.border()))
        .child(t.typeset(TextRole::Meta, name).key("name"))
}

fn tone_tag(t: Theme, tone: Tone) -> El {
    let ink = t.tone(tone);
    row()
        .key(format!("tone-{}", tone.name().to_lowercase()))
        .h(TAG_H)
        .px(SPACE.sm)
        .center_y()
        .radius(RADIUS.xs)
        .fill(ink.bg)
        .border(t.hair, ink.border)
        .child(text(tone.name()).font(t.font(TextRole::Group)).color(ink.fg))
}

pub fn colors(_: &App, p: &Pal, cx: &mut Cx<App>, _: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let c = &t.k.c;
    let surfaces = [("bg_deep", c.bg_deep), ("bg_base", c.bg_base), ("layer_01", c.layer_01), ("layer_02", c.layer_02), ("layer_03", c.layer_03)];
    let inks = [("text", t.text()), ("muted", t.muted()), ("faint", t.faint()), ("accent", t.accent())];
    let borders = [("border_strong", c.border_strong), ("border", t.border()), ("border_muted", t.border_muted())];
    let swatches = |set: &[(&str, Color)]| -> Vec<El> { set.iter().map(|&(n, c)| swatch(t, n, c)).collect() };
    page(
        t,
        "colors",
        "Colours",
        "The theme's roles. Views name a role, never a colour: a chosen theme repaints them all.",
        vec![
            section(t, "surfaces", "Surfaces", tiles("surface-tiles", swatches(&surfaces))),
            section(t, "inks", "Text", tiles("ink-tiles", swatches(&inks))),
            section(t, "borders", "Borders", tiles("border-tiles", swatches(&borders))),
            section(t, "tones", "Tones", tiles("tone-tiles", Tone::ALL.iter().map(|&x| tone_tag(t, x)).collect())),
        ],
    )
}

fn sample(role: TextRole) -> &'static str {
    match role {
        TextRole::Headline => "Weekly planning",
        TextRole::Display => "1,284 runs",
        TextRole::Clock => "12:04:59",
        TextRole::Code => "cargo run -p sleipnir-gallery",
        TextRole::Group => "YESTERDAY",
        _ => "The quick brown fox jumps over the lazy dog",
    }
}

pub fn typography(_: &App, p: &Pal, cx: &mut Cx<App>, _: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let rows = TextRole::ALL.iter().map(|&role| {
        let f = t.font(role);
        row()
            .key(format!("type-{}", role.name().to_lowercase()))
            .w_full()
            .gap(SPACE.lg)
            .center_y()
            .min_h(t.metrics().control_h)
            .child(t.typeset(TextRole::Meta, role.name()).key("name").w(NAME_W))
            .child(t.typeset(role, sample(role)).key("sample").grow(1.0))
            .child(t.typeset(TextRole::Meta, format!("{}/{}/{}", f.size, f.weight, f.line_px())).key("spec").font(t.tabular(t.font(TextRole::Meta))))
    });
    page(
        t,
        "type",
        "Typography",
        "Six sizes, named by role. Hierarchy steps size or colour; numbers that change in place are tabular.",
        vec![section(t, "roles", "Roles", col().key("role-rows").w_full().gap(SPACE.xs).children(rows))],
    )
}

fn labelled(t: Theme, key: String, label: String, shape: El) -> El {
    col().key(key).items_center().gap(SPACE.xs).child(shape).child(t.typeset(TextRole::Meta, label).key("name"))
}

/// A capsule with a shape `inset` in from its edge, rounded concentrically.
fn nested(t: Theme, inset: f32) -> El {
    let r = inner(RADIUS.capsule, inset);
    let shape = el().key("inner").grow(1.0).h_full().radius(r).fill(t.k.c.layer_03);
    let capsule =
        row().key("capsule").w(160.0).h(48.0).padding(inset).radius(RADIUS.capsule).fill(t.k.c.layer_01).border(t.hair, t.border()).child(shape);
    labelled(t, format!("nested-{inset}"), format!("{} − {inset} = {r}", RADIUS.capsule), capsule)
}

fn density_row(t: Theme, d: Density, name: &str) -> El {
    let h = d.metrics().row_h;
    row()
        .key(format!("density-{}", name.to_lowercase()))
        .w(320.0)
        .h(h)
        .px(t.metrics().row_px)
        .center_y()
        .radius(RADIUS.lg)
        .border(t.hair, t.border())
        .child(t.typeset(TextRole::Row, name).grow(1.0))
        .child(t.typeset(TextRole::Meta, format!("{h} pt")).font(t.tabular(t.font(TextRole::Meta))))
}

pub fn space(_: &App, p: &Pal, cx: &mut Cx<App>, _: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let steps = SPACE.steps().map(|s| labelled(t, format!("step-{s}"), format!("{s}"), el().key("bar").w(s).h(s).fill(t.accent())));
    let radii =
        [("xs", RADIUS.xs), ("sm", RADIUS.sm), ("md", RADIUS.md), ("lg", RADIUS.lg), ("xl", RADIUS.xl), ("capsule", RADIUS.capsule)].map(|(n, r)| {
            let shape = el().key("shape").w(64.0).h(48.0).radius(r).fill(t.k.c.layer_02).border(t.hair, t.border());
            labelled(t, format!("radius-{n}"), format!("{n} {r}"), shape)
        });
    page(
        t,
        "space",
        "Spacing & radius",
        "A 4 pt scale; rows stand at one of two densities; a shape inside a rounded one rounds by what is left.",
        vec![
            section(t, "steps", "Spacing", row().key("step-tiles").gap(SPACE.lg).items_end().children(steps)),
            section(
                t,
                "density",
                "Density",
                col().key("density-rows").gap(SPACE.sm).child(density_row(t, Density::Compact, "Compact")).child(density_row(
                    t,
                    Density::Comfortable,
                    "Comfortable",
                )),
            ),
            section(t, "radii", "Radius", tiles("radius-tiles", radii.into())),
            section(t, "concentric", "Concentric", tiles("nested-tiles", vec![nested(t, CAPSULE_CHIP_INSET), nested(t, CAPSULE_ROW_INSET)])),
        ],
    )
}

pub fn elevation(_: &App, p: &Pal, cx: &mut Cx<App>, _: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let cards = Elevation::ALL.map(|level| {
        let card =
            row().key(format!("card-{}", level.name().to_lowercase())).w(144.0).h(96.0).px(SPACE.lg).radius(RADIUS.lg).fill(t.k.c.bg_base).center_y();
        t.elevate(card.child(t.typeset(TextRole::Strong, level.name())), level)
    });
    let stage = row().key("stage").w_full().padding(SPACE.xl).gap(SPACE.xl).flex_wrap().radius(RADIUS.lg).fill(t.k.c.bg_deep).children(cards);
    page(
        t,
        "elevation",
        "Elevation",
        "Flat rows and cards, a raised content panel, floating menus and toasts, dialogs over a scrim.",
        vec![section(t, "levels", "Levels", stage)],
    )
}

pub fn motion(_: &App, p: &Pal, cx: &mut Cx<App>, _: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let rows = TOKENS.iter().map(|&(name, what, secs)| {
        row()
            .key(format!("motion-{}", name.to_lowercase()))
            .w_full()
            .gap(SPACE.lg)
            .center_y()
            .min_h(t.metrics().control_h)
            .child(t.typeset(TextRole::Code, name).key("name").w(NAME_W + SPACE.xxxl))
            .child(t.typeset(TextRole::Row, what).key("what").grow(1.0))
            .child(t.typeset(TextRole::Clock, format!("{secs:.2} s")).key("secs"))
    });
    page(
        t,
        "motion",
        "Motion",
        "Motion named by what moves. Nothing bounces, and Reduce Motion shortens every move.",
        vec![section(t, "tokens", "Tokens", col().key("motion-rows").w_full().gap(SPACE.xs).children(rows))],
    )
}
