//! Images.
//!
//! An [`ImageGallery`] of seven pictures in mixed shapes, laid out in rows that keep each one's
//! aspect, and the [`Lightbox`] a press opens on one of them: ← → step through the gallery,
//! the zoom bar and ⌘ + ⌘ − zoom, Escape (zoomed in, the first one fits) and Close dismiss.
//!
//! The pictures are made in code, so the page needs no image files: each is a small gradient
//! with a shape on it, every colour taken from the palette's tokens and every pixel a function
//! of its place, so they are the same on every run. They are drawn once per theme and kept.
//!
//! The page's state lives in a kernel slot ([`MEDIA`]) its [`Media`] feature registers: which
//! picture the lightbox shows (`viewing`) and the [`ImageZoom`] the kit's preview zooms with.
//! The feature also schedules [`poll`], which steps the zoom's glides each tick.

use std::cell::RefCell;

use rune::{Color, Cx, El, Pixels, SurfaceFit, Tx, col, el};
use sleipnir_kernel::{Feature, KernelBuilder, Slot};
use sleipnir_shell::App;
use sleipnir_shell::tick::stage;
use sleipnir_ui::content::image_gallery::{ImageGallery, picture_id};
use sleipnir_ui::content::lightbox::{ImageZoom, Lightbox};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};
use sleipnir_ui::palette::Pal;
use sleipnir_ui::widgets::dialog_window;

use crate::page::{page, section};

/// The gallery's width, and the height its rows aim for.
const GALLERY_W: f32 = 560.0;
const ROW_H: f32 = 120.0;
/// The key the gallery and the lightbox are built under.
const GALLERY: &str = "media-gallery";
const LIGHTBOX: &str = "media-lightbox";

/// How tall each picture's pixels are: its width follows its aspect.
const ART_H: u32 = 384;
/// How many points a picture's pixel stands for in the lightbox: its natural size, which it is
/// fitted down from and zoomed back up to.
const ART_SCALE: f32 = 2.0;
/// How much of the way from the gradient to the shape's ink a shape's body is painted, and how
/// many pixels its edge is softened over.
const SHAPE_WEIGHT: f32 = 0.85;
const EDGE: f32 = 1.5;
/// A gradient's slant: how much of the way across it follows the width, and the height.
const SLANT: [f32; 2] = [0.35, 0.65];

/// What a picture's shape is.
#[derive(Clone, Copy)]
enum Shape {
    /// A disc over the upper third: a sun.
    Disc,
    /// Diagonal bands.
    Bands,
    /// Rings round the middle.
    Rings,
    /// A tall block rising from the foot.
    Pillar,
    /// A wave across the lower half.
    Wave,
}

/// One picture: its name, shape (width over height) and the colours it takes from the palette:
/// the gradient's two ends and the shape's ink.
struct Art {
    id: &'static str,
    alt: &'static str,
    aspect: f32,
    shape: Shape,
    colours: fn(&Pal) -> [Color; 3],
}

const ARTS: [Art; 7] = [
    Art { id: "dawn", alt: "Dawn over a ridge", aspect: 1.5, shape: Shape::Disc, colours: |p| [p.warning, p.accent, p.bg_base] },
    Art { id: "tower", alt: "A tall tower", aspect: 0.6, shape: Shape::Pillar, colours: |p| [p.info, p.layer3, p.bg_base] },
    Art { id: "panorama", alt: "A wide panorama", aspect: 2.4, shape: Shape::Wave, colours: |p| [p.success, p.info, p.bg_base] },
    Art { id: "square", alt: "Rings in a square", aspect: 1.0, shape: Shape::Rings, colours: |p| [p.accent, p.danger, p.bg_base] },
    Art { id: "stripes", alt: "Diagonal stripes", aspect: 1.78, shape: Shape::Bands, colours: |p| [p.danger, p.warning, p.bg_base] },
    Art { id: "portrait", alt: "A portrait frame", aspect: 0.75, shape: Shape::Disc, colours: |p| [p.layer2, p.success, p.text] },
    Art { id: "frame", alt: "A classic frame", aspect: 1.33, shape: Shape::Rings, colours: |p| [p.info, p.accent, p.bg_deep] },
];

/// What the pictures were drawn for: a theme's dark or light, which theme, and which build of it.
type DrawnFor = (bool, usize, u64);

/// The page's state.
#[derive(Default)]
pub struct MediaState {
    /// The picture the lightbox shows, while it is open.
    pub viewing: Option<usize>,
    /// The lightbox's zoom and pan.
    pub zoom: ImageZoom,
    /// The pictures, drawn for one palette and kept until the theme changes.
    art: RefCell<Option<(DrawnFor, Vec<Pixels>)>>,
}

pub static MEDIA: Slot<MediaState> = Slot::new();

/// The page's feature: its state's slot, and the system that steps the zoom's glides.
pub struct Media;

impl Feature<App> for Media {
    fn id(&self) -> &'static str {
        "gallery.media"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&MEDIA);
        b.schedule(stage::REACT, "media-zoom", poll);
    }
}

/// Steps the zoom's glide to the frame clock while one runs (a double-click, a zoom button).
fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    if !s.kernel.slots.untracked(&MEDIA).zoom.gliding() {
        return false;
    }
    s.kernel.slots.get_mut(&MEDIA).zoom.poll(now, tx)
}

fn state(s: &App) -> &MediaState {
    s.kernel.slots.get(&MEDIA)
}

fn state_mut(s: &mut App) -> &mut MediaState {
    s.kernel.slots.get_mut(&MEDIA)
}

/// Opens the lightbox on picture `i`, fitted.
fn open(s: &mut App, i: usize) {
    let st = state_mut(s);
    st.zoom.reset();
    st.viewing = Some(i.min(ARTS.len() - 1));
}

/// Opens the lightbox on the first image (the `lightbox` scene).
pub fn open_lightbox(s: &mut App) {
    open(s, 0);
}

/// A linear-light channel as the byte an sRGB image holds.
fn srgb8(linear: f32) -> u8 {
    const LINEAR_KNEE: f32 = 0.003_130_8;
    const LINEAR_SLOPE: f32 = 12.92;
    const GAMMA_SCALE: f32 = 1.055;
    const GAMMA_OFFSET: f32 = 0.055;
    const GAMMA: f32 = 2.4;
    let c = linear.clamp(0.0, 1.0);
    let encoded = if c <= LINEAR_KNEE { c * LINEAR_SLOPE } else { GAMMA_SCALE * c.powf(1.0 / GAMMA) - GAMMA_OFFSET };
    (encoded * f32::from(u8::MAX)).round() as u8
}

/// 0 to 1 across `edge` either side of `at`: a shape's soft boundary.
fn soft(d: f32, edge: f32) -> f32 {
    (0.5 - d / edge).clamp(0.0, 1.0)
}

/// How much of a stripe of half-width `half` covers `at` along a line, the stripes `period`
/// apart (all in pixels).
fn stripe(at: f32, period: f32, half: f32) -> f32 {
    soft(((at / period).fract() - 0.5).abs() * period - half, EDGE)
}

/// How much of the shape covers `(u, v)` (0 to 1 across, from the top-left), in a picture
/// `w` by `h` pixels. Everything is measured in pixels of the picture's height, so a shape is
/// as sharp on a wide picture as on a tall one.
fn coverage(shape: Shape, u: f32, v: f32, w: f32, h: f32) -> f32 {
    let (x, y) = (u * w, v * h);
    match shape {
        Shape::Disc => soft((x - 0.5 * w).hypot(y - 0.36 * h) - 0.2 * h, EDGE),
        Shape::Bands => stripe(x + y, 0.2 * h, 0.05 * h),
        Shape::Rings => stripe((x - 0.5 * w).hypot(y - 0.5 * h), 0.12 * h, 0.03 * h),
        Shape::Pillar => soft(((x - 0.5 * w).abs() - 0.16 * w).max(0.22 * h - y), EDGE),
        Shape::Wave => soft((0.62 + 0.12 * (x / (0.45 * h)).sin()) * h - y, EDGE),
    }
}

/// The picture drawn for `p`: a gradient between its two colours with its shape over it.
fn paint(art: &Art, p: &Pal) -> Pixels {
    let [from, to, ink] = (art.colours)(p);
    let (w, h) = ((ART_H as f32 * art.aspect).round().max(1.0) as u32, ART_H);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / (w - 1).max(1) as f32, y as f32 / (h - 1).max(1) as f32);
            let base = from.mix(to, u * SLANT[0] + v * SLANT[1]);
            let c = base.mix(ink, coverage(art.shape, u, v, w as f32, h as f32) * SHAPE_WEIGHT);
            rgba.extend([srgb8(c.r), srgb8(c.g), srgb8(c.b), u8::MAX]);
        }
    }
    Pixels::from_rgba(w, h, rgba)
}

impl MediaState {
    /// The pictures for `p`, drawn the first time and again when the theme changes.
    fn pictures(&self, p: &Pal) -> Vec<Pixels> {
        let drawn_for = (p.dark, p.theme, p.generation);
        let mut cache = self.art.borrow_mut();
        if cache.as_ref().is_none_or(|(at, _)| *at != drawn_for) {
            *cache = Some((drawn_for, ARTS.iter().map(|a| paint(a, p)).collect()));
        }
        cache.as_ref().map(|(_, pictures)| pictures.clone()).unwrap_or_default()
    }
}

/// The element that draws a picture, filling the tile or the lightbox it is put in.
fn drawn(pixels: &Pixels) -> El {
    el().pixels_fit(pixels, SurfaceFit::Fill)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let st = state(s);
    let pictures = st.pictures(p);
    let mut gallery = ImageGallery::new(GALLERY).width(GALLERY_W).row_height(ROW_H).name("Sample images");
    for (art, pixels) in ARTS.iter().zip(&pictures) {
        gallery = gallery.image(art.id, art.aspect, drawn(pixels)).alt(art.alt);
    }
    let gallery = gallery.lightbox(st.viewing).on_open(|s: &mut App, i| open(s, i)).build(t);
    let hint = t.typeset(TextRole::Description, "Press a picture to open it. ← and → step, Escape closes, ⌘ + and ⌘ − zoom.").key("media-hint");
    let body = col().key("media-body").gap(SPACE.md).child(gallery).child(hint);

    if let Some(i) = st.viewing.filter(|&i| i < ARTS.len()) {
        let (art, pixels) = (&ARTS[i], &pictures[i]);
        let natural = pixels.size();
        Lightbox::new(LIGHTBOX, [natural.0 as f32 * ART_SCALE, natural.1 as f32 * ART_SCALE], drawn(pixels).key(format!("{LIGHTBOX}-image")))
            .alt(art.alt)
            .flies_from(picture_id(GALLERY, art.id))
            .at(i, ARTS.len())
            .window(dialog_window(cx, s.zoom()))
            .reduced_motion(cx.is_reduced_motion())
            .zoom(|s: &mut App| &mut state_mut(s).zoom)
            .on_step(|s: &mut App, i| state_mut(s).viewing = Some(i))
            .on_close(|s: &mut App, _: &mut Tx| {
                let st = state_mut(s);
                st.viewing = None;
                st.zoom.reset();
            })
            .build(t, &st.zoom, layer);
    }
    page(
        t,
        "media",
        "Images",
        "Images in rows that keep their shapes, and a lightbox that zooms and steps through them.",
        vec![section(t, "section-gallery", "Gallery", body)],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEF;
    use rune::{Key, Mods, Runtime};
    use sleipnir_shell::testing::{click, press, runtime_for, scene_runtime, shown};
    use sleipnir_shell::views;

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&DEF), true);
        rt.update(|s, _| views::open(s, "media"));
        rt.frame(0.0);
        rt
    }

    fn viewing(rt: &Runtime<App>) -> Option<usize> {
        state(&rt.state).viewing
    }

    fn name_of(rt: &Runtime<App>, key: &str) -> Option<String> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).and_then(|e| e.label)
    }

    #[test]
    fn gallery_media_page_shows_the_gallery_and_no_lightbox() {
        let rt = opened();
        for art in &ARTS {
            let key = format!("{GALLERY}-{}", art.id);
            assert!(shown(&rt, &key), "{key} on the page");
            assert_eq!(name_of(&rt, &key).as_deref(), Some(art.alt), "named by its alt text");
        }
        assert!(viewing(&rt).is_none() && !shown(&rt, "image-preview"));
    }

    #[test]
    fn gallery_media_a_thumbnail_press_opens_the_lightbox_on_that_image() {
        let mut rt = opened();
        click(&mut rt, &format!("{GALLERY}-tower"));
        assert_eq!(viewing(&rt), Some(1));
        rt.settle_all();
        assert!(shown(&rt, "image-preview"), "the lightbox is up");
        assert_eq!(name_of(&rt, "image-preview").as_deref(), Some("A tall tower"), "a dialog named by the alt");
        assert!(shown(&rt, &format!("{LIGHTBOX}-image")));
        assert!(sleipnir_shell::testing::has_text(&rt, "2 of 7"));
    }

    #[test]
    fn gallery_media_right_arrow_steps_to_the_next_image_and_escape_closes() {
        let mut rt = opened();
        click(&mut rt, &format!("{GALLERY}-dawn"));
        rt.settle_all();
        press(&mut rt, Key::Right, Mods::default());
        assert_eq!(viewing(&rt), Some(1));
        assert_eq!(name_of(&rt, "image-preview").as_deref(), Some("A tall tower"));
        click(&mut rt, &format!("{LIGHTBOX}-next"));
        assert_eq!(viewing(&rt), Some(2), "the button steps too");
        press(&mut rt, Key::Left, Mods::default());
        assert_eq!(viewing(&rt), Some(1));
        press(&mut rt, Key::Escape, Mods::default());
        assert_eq!(viewing(&rt), None, "Escape closes it");
        rt.settle_all();
        assert!(!shown(&rt, "image-preview"), "and it is gone");
    }

    #[test]
    fn gallery_media_the_zoom_glide_is_polled_and_a_step_returns_to_fit() {
        let mut rt = opened();
        click(&mut rt, &format!("{GALLERY}-square"));
        rt.settle_all();
        click(&mut rt, "image-preview-zoom-in");
        assert!(state(&rt.state).zoom.gliding(), "the zoom button starts a glide");
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
        assert!(!state(&rt.state).zoom.gliding() && state(&rt.state).zoom.zoomed(), "the scheduled poll landed it");
        press(&mut rt, Key::Right, Mods::default());
        assert!(!state(&rt.state).zoom.zoomed(), "the next picture opens fitted");
    }

    #[test]
    fn gallery_media_the_lightbox_scene_ends_open_at_rest() {
        let rt = scene_runtime(&DEF, Some("lightbox"), true);
        assert_eq!(viewing(&rt), Some(0));
        assert!(shown(&rt, "image-preview") && shown(&rt, "media-gallery-dawn"), "open over the page");
        let mut rt = rt;
        rt.set_system_reduced_motion(true);
        let rested = (0..600).any(|_| !rt.frame(1.0 / 60.0) && !rt.has_pending_input() && !rt.live_pending() && rt.wake_deadline().is_none());
        assert!(rested, "it stops asking for frames");
    }

    #[test]
    fn gallery_media_pictures_are_the_themes_and_deterministic() {
        let light = sleipnir_ui::palette::pal(false);
        let dark = sleipnir_ui::palette::pal(true);
        let st = MediaState::default();
        let (a, b) = (st.pictures(light), st.pictures(light));
        assert!(a.iter().zip(&b).all(|(x, y)| x.rgba() == y.rgba()), "the same on every draw");
        let fresh = MediaState::default().pictures(light);
        assert!(a.iter().zip(&fresh).all(|(x, y)| x.rgba() == y.rgba()), "and on every run");
        assert_ne!(a[0].rgba(), st.pictures(dark)[0].rgba(), "drawn again for the other theme");
        for (art, px) in ARTS.iter().zip(&a) {
            let (w, h) = px.size();
            assert_eq!(h, ART_H);
            assert_eq!(w, (ART_H as f32 * art.aspect).round() as u32, "{} keeps its aspect", art.id);
        }
    }
}
