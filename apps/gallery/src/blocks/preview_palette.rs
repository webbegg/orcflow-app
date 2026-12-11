//! Preview palette.
//!
//! A [`PreviewPalette`] of six clipboard-like rows, live: whether it is open and which row is lit
//! are in a kernel slot ([`PREVIEW_PALETTE`]) the [`PreviewPaletteDemo`] feature registers. The
//! page has an Open palette button; while the slot says it is open the palette floats over the
//! window. Up and Down move the light, Enter pastes (which closes it), Escape or a press outside
//! closes, a press on a row lights it, and Copy and Open say what they did on the page. The
//! `preview-palette-open` scene opens it with a row past the first lit.
//!
//! The rows are text, a colour, a link and an image (a token-coloured block: the gallery reads
//! no files and no clock, so their ages are words). Keys: the page `preview-palette`, its button
//! `palette-open`, the line saying what was last done `palette-last`; the palette is `clips` (see
//! [`PreviewPalette`]), its preview `clip-preview` holding `clip-text`, `clip-swatch`, `clip-link`
//! or `clip-image`.

use rune::{Color, Cx, El, Tx, col, el};
use sleipnir_blocks::palette::{PreviewPalette, PreviewRow};
use sleipnir_kernel::{Feature, KernelBuilder, Slot};
use sleipnir_shell::App;
use sleipnir_ui::elements::icon_tile::{IconTile, TILE_LG};
use sleipnir_ui::elements::{Button, ButtonVariant, Link};
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;
use sleipnir_ui::widgets::dialog_window;

use crate::page::{page, section};

/// The palette's key.
const CLIPS: &str = "clips";
/// An image's height in the preview, and a swatch's.
const PICTURE_H: f32 = 160.0;
const SWATCH_H: f32 = 96.0;

/// What a clip is, and so what its preview draws.
enum Body {
    Text(&'static str),
    /// A colour: its name, and the token that paints it.
    Colour(&'static str, fn(&Pal) -> Color),
    Link(&'static str),
    /// An image: a token-coloured block, and its thumbnail's colour.
    Image(fn(&Pal) -> Color),
}

/// One thing the clipboard held.
struct Clip {
    id: &'static str,
    kind: &'static str,
    age: &'static str,
    title: &'static str,
    body: Body,
}

const CLIPS_HELD: [Clip; 6] = [
    Clip {
        id: "notes",
        kind: "Text",
        age: "2m",
        title: "Meeting notes\nShip the palette block, then review the settings page.",
        body: Body::Text("Meeting notes\nShip the palette block, then review the settings page."),
    },
    Clip { id: "accent", kind: "Colour", age: "14m", title: "Accent colour", body: Body::Colour("Accent", |p| p.accent) },
    Clip { id: "docs", kind: "Link", age: "1h", title: "https://example.com/docs/palette", body: Body::Link("https://example.com/docs/palette") },
    Clip { id: "shot", kind: "Image", age: "3h", title: "Screenshot of the dashboard", body: Body::Image(|p| p.info) },
    Clip {
        id: "snippet",
        kind: "Text",
        age: "5h",
        title: "let t = Theme::of(p, cx);",
        body: Body::Text("let t = Theme::of(p, cx);\nPreviewPalette::new(\"clips\", \"Clipboard\")"),
    },
    Clip { id: "lunch", kind: "Text", age: "Yesterday", title: "Lunch on Thursday?", body: Body::Text("Lunch on Thursday?") },
];

/// The page's state: whether the palette is open, the row lit (the first when none), and what
/// was last done.
#[derive(Default)]
pub struct PreviewPaletteState {
    open: bool,
    lit: Option<String>,
    last: Option<String>,
}

pub static PREVIEW_PALETTE: Slot<PreviewPaletteState> = Slot::new();

/// The page's feature: its state's slot.
pub struct PreviewPaletteDemo;

impl Feature<App> for PreviewPaletteDemo {
    fn id(&self) -> &'static str {
        "gallery.preview-palette"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&PREVIEW_PALETTE);
    }
}

fn clip(id: &str) -> Option<&'static Clip> {
    CLIPS_HELD.iter().find(|c| c.id == id)
}

/// Opens the palette with the third row lit (the scene does).
pub fn open_palette(s: &mut App) {
    let st = s.kernel.slots.get_mut(&PREVIEW_PALETTE);
    st.open = true;
    st.lit = Some("docs".to_owned());
}

fn open_fresh(s: &mut App) {
    let st = s.kernel.slots.get_mut(&PREVIEW_PALETTE);
    st.open = true;
    st.lit = None;
}

fn close(s: &mut App) {
    s.kernel.slots.get_mut(&PREVIEW_PALETTE).open = false;
}

/// An action ran on the row `id`: say so, and close when it is Paste.
fn done(s: &mut App, id: &str, verb: &str, then_close: bool) {
    let st = s.kernel.slots.get_mut(&PREVIEW_PALETTE);
    if let Some(c) = clip(id) {
        st.last = Some(format!("{verb} \"{}\"", c.title.lines().next().unwrap_or(c.title)));
    }
    st.open &= !then_close;
}

/// The row's thumbnail where it has one: an image's block.
fn row_of(p: &Pal, c: &Clip) -> PreviewRow {
    let row = PreviewRow::new(c.id, c.title).kind(c.kind).age(c.age);
    match &c.body {
        Body::Text(_) => row.icon(&icons::OUTLINE_TEXT),
        Body::Colour(_, paint) => row.thumbnail(el().key("clip-chip").w_full().h_full().fill(paint(p))),
        Body::Link(_) => row.icon(&icons::ARROW_UP_RIGHT),
        Body::Image(paint) => row.thumbnail(el().w_full().h_full().fill(paint(p))),
    }
}

/// What the preview shows of the lit row.
fn preview(t: Theme, c: &Clip) -> El {
    let body = match &c.body {
        Body::Text(s) => t.typeset(TextRole::Body, *s).key("clip-text").wrap().w_full(),
        Body::Colour(name, paint) => col()
            .w_full()
            .gap(SPACE.sm)
            .child(el().key("clip-swatch").w_full().h(SWATCH_H).radius(RADIUS.md).fill(paint(t.p)).border(t.hair, t.border_muted()))
            .child(t.typeset(TextRole::Description, *name).key("clip-colour-name")),
        Body::Link(url) => t.typeset(TextRole::Body, *url).key("clip-link").color(t.accent()).wrap().w_full(),
        Body::Image(paint) => el()
            .key("clip-image")
            .w_full()
            .h(PICTURE_H)
            .radius(RADIUS.md)
            .fill(paint(t.p))
            .center()
            .child(IconTile::new(&icons::SIDEBAR).size(TILE_LG).build(t)),
    };
    col().key("clip-preview").w_full().child(body)
}

/// The palette over the clips, lit at `lit`.
fn palette(t: Theme, p: &Pal, lit: Option<&str>, window: [f32; 2]) -> PreviewPalette {
    let at = lit.and_then(clip).unwrap_or(&CLIPS_HELD[0]);
    PreviewPalette::new(CLIPS, "Clipboard")
        .rows(CLIPS_HELD.iter().map(|c| row_of(p, c)))
        .highlighted(lit)
        .preview(preview(t, at))
        .action("Paste", |s: &mut App, id: &str, _: &mut Tx| done(s, id, "Pasted", true))
        .action("Copy", |s: &mut App, id: &str, _: &mut Tx| done(s, id, "Copied", false))
        .action("Open", |s: &mut App, id: &str, _: &mut Tx| done(s, id, "Opened", false))
        .trailing(
            Link::new("Show all history")
                .muted()
                .on_press(|s: &mut App, _: &mut Tx| s.kernel.slots.get_mut(&PREVIEW_PALETTE).last = Some("Showed all history".to_owned()))
                .build(t),
        )
        .on_highlight(|s: &mut App, id: &str, _: &mut Tx| s.kernel.slots.get_mut(&PREVIEW_PALETTE).lit = Some(id.to_owned()))
        .on_close(|s: &mut App, _: &mut Tx| close(s))
        .window(window)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let st = s.kernel.slots.get(&PREVIEW_PALETTE);
    if st.open {
        palette(t, p, st.lit.as_deref(), dialog_window(cx, s.zoom())).build(t, layer);
    }
    let last = st.last.clone().unwrap_or_else(|| "Nothing picked yet.".to_owned());
    let body = col()
        .w_full()
        .gap(SPACE.md)
        .items_start()
        .child(
            t.typeset(
                TextRole::Body,
                "Six clips sit in the rail: text, a colour, a link and an image. Up and Down move the light, Enter pastes, Escape closes.",
            )
            .wrap()
            .w_full(),
        )
        .child(
            Button::new("Open palette")
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut App, _: &mut Tx| open_fresh(s))
                .build(t.k)
                .key("palette-open"),
        )
        .child(t.typeset(TextRole::Description, last).key("palette-last"));
    page(
        t,
        "preview-palette",
        "Preview palette",
        "A picker whose rows sit beside a preview of the highlighted one.",
        vec![section(t, "palette-section", "The palette floats over the window while it is open", body)],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEF;
    use rune::{Key, Mods, Runtime};
    use sleipnir_shell::testing::{click, press, runtime_for, scene_runtime, shown};
    use sleipnir_shell::views;

    /// Enough frames for the palette to grow in, or to leave.
    const SETTLE: usize = 60;

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(1.0 / 60.0);
        }
    }

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&DEF), true);
        rt.update(|s, _| views::open(s, "preview-palette"));
        settle(&mut rt);
        rt
    }

    fn open(rt: &mut Runtime<App>) {
        click(rt, "palette-open");
        settle(rt);
    }

    fn state(rt: &Runtime<App>) -> &PreviewPaletteState {
        rt.state.kernel.slots.get(&PREVIEW_PALETTE)
    }

    fn lit(rt: &Runtime<App>) -> Vec<String> {
        let rows = CLIPS_HELD.iter().map(|c| c.id);
        rows.filter(|id| rt.elements().iter().any(|e| e.key.as_deref() == Some(&format!("{CLIPS}-row-{id}")) && e.item_selected))
            .map(str::to_owned)
            .collect()
    }

    fn key(rt: &mut Runtime<App>, k: Key) {
        press(rt, k, Mods::default());
        settle(rt);
    }

    fn text_of(rt: &Runtime<App>, key: &str) -> Option<String> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.text)
    }

    #[test]
    fn gallery_preview_palette_page_has_the_button_and_no_palette_until_it_is_pressed() {
        let rt = opened();
        assert!(shown(&rt, "palette-open") && shown(&rt, "palette-last"));
        assert!(!shown(&rt, CLIPS) && !state(&rt).open);
        assert_eq!(text_of(&rt, "palette-last").as_deref(), Some("Nothing picked yet."));
    }

    #[test]
    fn gallery_preview_palette_the_button_opens_it_with_the_first_row_lit() {
        let mut rt = opened();
        open(&mut rt);
        assert!(shown(&rt, CLIPS) && state(&rt).open);
        for id in CLIPS_HELD.iter().map(|c| c.id) {
            assert!(shown(&rt, &format!("{CLIPS}-row-{id}")), "{id}");
        }
        assert_eq!(lit(&rt), ["notes"]);
        assert!(shown(&rt, "clip-text"), "the first row is text");
    }

    #[test]
    fn gallery_preview_palette_the_arrows_move_the_light_and_the_preview_follows() {
        let mut rt = opened();
        open(&mut rt);
        for (k, want, preview) in [
            (Key::Down, "accent", "clip-swatch"),
            (Key::Down, "docs", "clip-link"),
            (Key::Down, "shot", "clip-image"),
            (Key::Up, "docs", "clip-link"),
        ] {
            key(&mut rt, k);
            assert_eq!(lit(&rt), [want]);
            assert!(shown(&rt, preview), "{want} previews as {preview}");
        }
        for _ in 0..8 {
            key(&mut rt, Key::Down);
        }
        assert_eq!(lit(&rt), ["lunch"], "the last row holds");
    }

    #[test]
    fn gallery_preview_palette_enter_pastes_the_lit_row_and_closes() {
        let mut rt = opened();
        open(&mut rt);
        key(&mut rt, Key::Down);
        key(&mut rt, Key::Enter);
        assert!(!state(&rt).open && !shown(&rt, CLIPS), "paste closes it");
        assert_eq!(text_of(&rt, "palette-last").as_deref(), Some("Pasted \"Accent colour\""));
    }

    #[test]
    fn gallery_preview_palette_copy_and_open_say_so_and_leave_it_open() {
        let mut rt = opened();
        open(&mut rt);
        click(&mut rt, &format!("{CLIPS}-action-1"));
        assert!(state(&rt).open);
        assert_eq!(state(&rt).last.as_deref(), Some("Copied \"Meeting notes\""));
        click(&mut rt, &format!("{CLIPS}-action-2"));
        assert_eq!(state(&rt).last.as_deref(), Some("Opened \"Meeting notes\""));
        click(&mut rt, &format!("{CLIPS}-trailing"));
        assert!(state(&rt).open);
    }

    #[test]
    fn gallery_preview_palette_escape_and_a_press_outside_close_it() {
        let mut rt = opened();
        open(&mut rt);
        key(&mut rt, Key::Escape);
        assert!(!state(&rt).open && !shown(&rt, CLIPS));
        open(&mut rt);
        rt.pointer_down(2.0, 2.0);
        rt.pointer_up(2.0, 2.0);
        settle(&mut rt);
        assert!(!state(&rt).open && !shown(&rt, CLIPS));
    }

    #[test]
    fn gallery_preview_palette_a_press_on_a_row_lights_it_and_the_keys_carry_on_from_there() {
        let mut rt = opened();
        open(&mut rt);
        click(&mut rt, &format!("{CLIPS}-row-docs"));
        settle(&mut rt);
        assert_eq!(lit(&rt), ["docs"]);
        key(&mut rt, Key::Down);
        assert_eq!(lit(&rt), ["shot"]);
    }

    #[test]
    fn gallery_preview_palette_scene_opens_it_with_a_row_past_the_first_lit() {
        for dark in [true, false] {
            let rt = scene_runtime(&DEF, Some("preview-palette-open"), dark);
            assert!(shown(&rt, CLIPS) && state(&rt).open);
            assert_eq!(lit(&rt), ["docs"], "the third row");
            assert!(shown(&rt, "clip-link"));
        }
    }

    #[test]
    fn gallery_preview_palette_scene_without_opening_draws_the_page_alone() {
        let rt = scene_runtime(&DEF, Some("preview-palette"), true);
        assert!(!shown(&rt, CLIPS) && shown(&rt, "palette-open"));
    }
}
