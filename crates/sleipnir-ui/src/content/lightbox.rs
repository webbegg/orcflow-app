//! Lightbox: one image over a scrim, zoomable, stepping through its gallery.
//!
//! rune-kit's [`Preview`] does the zooming (a pinch or Ctrl + wheel, a wheel pan, a drag, a
//! double-click, ⌘ + ⌘ − ⌘ 0, the zoom bar, Escape and a press on the backdrop); the lightbox
//! gives it a scrim, our names and the stepping: previous and next buttons, ← and → keys, and
//! "2 of 5".
//!
//! ```ignore
//! // In the view, while `s.viewing` is `Some(i)`:
//! Lightbox::new("lightbox", natural, image_el)
//!     .alt("Sunrise over a ridge")
//!     .at(i, total)
//!     .window(dialog_window(cx, s.zoom()))
//!     .reduced_motion(cx.is_reduced_motion())
//!     .zoom(|s: &mut App| &mut s.media.zoom)
//!     .on_step(|s: &mut App, i| s.media.viewing = Some(i))
//!     .on_close(|s: &mut App, _| s.media.viewing = None)
//!     .build(t, &s.media.zoom, layer);
//! ```
//!
//! The app owns the [`ImageZoom`] (the zoom and pan, and the glides between them) and, while a
//! glide runs, calls [`ImageZoom::poll`] from a per-tick system: the lightbox only draws it.
//! Whether the lightbox is open (which image) is the app's too: build it only while it is.
//!
//! - **Describe, then bind**: [`Lightbox::new`] takes the image's natural size in pixels and the
//!   element that draws it (the lightbox sizes and places it); `.alt`, `.at`, `.window` and
//!   `.reduced_motion` describe the moment. [`Lightbox::zoom`] takes the lens onto the app's
//!   `ImageZoom` and hands back a [`BoundLightbox`] for the callbacks, which is where the app's
//!   state type enters.
//! - **Stepping**: `.on_step(|s, i| ..)` gets the new index, after the zoom is back at fit (the
//!   next picture opens fitted). ← and → step, and so do the buttons; at either end the key does
//!   nothing and its button is disabled (no wrapping). Under right-to-left text ← goes next.
//!   With one image (or none) there are no buttons and no counter.
//! - **Closing**: Escape (the first one fits a zoomed image back), the close button on the zoom
//!   bar, and a press on the backdrop call `.on_close`. Without it only the app closes it.
//! - **Flying from its thumbnail**: [`Lightbox::flies_from`] takes the flight id of the
//!   thumbnail's picture ([`picture_id`](super::image_gallery::picture_id), with the gallery
//!   built `.lightbox(viewing)`). The image then flies from it on [`FLY`](crate::foundations::motion::FLY)
//!   when the lightbox opens, and back to it when it closes; the scrim fades alongside. With no
//!   id, or when the thumbnail is not on screen (scrolled out of a list, in another view), nothing
//!   is matched and the image grows in from [`DIALOG_FROM`](motion::DIALOG_FROM) as before.
//!   Stepping to another image swaps in place (the image keeps its one key, `<key>-image`, which
//!   the lightbox sets itself, so no flight starts and the thumbnail you left reappears where it
//!   was); closing flies back to the one then shown.
//! - **Reduce motion**: `reduced_motion(true)` makes zoom steps land at once (the kit's own); the
//!   scrim and the image's entrance use motion tokens Rune shortens by itself. Rune matches
//!   nothing under it, so the image does not fly: it appears and leaves in place.
//! - **Accessibility**: the preview is a `dialog` named by the alt text, holding the image (an
//!   `image` with that name), the zoom bar's buttons, the previous and next buttons ("Previous
//!   image", "Next image") and the counter (a `status`, "2 of 5"). Rune's modal traps focus in
//!   it, the page behind is inert, and focus goes back to what opened it when it closes.
//!
//! Keyed `<key>-scrim`, `<key>-image` (the image's), `<key>-previous`, `<key>-next` and
//! `<key>-position`; the preview and its zoom bar keep the kit's keys (`image-preview`,
//! `image-preview-close`, …).

use std::rc::Rc;

use rune::{Drag, El, Key, KeyEvent, SpringPair, Transition, Tx, col, el, row};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Preview};

pub use rune_kit::ImageZoom;

use crate::foundations::{Elevation, RADIUS, SPACE, TextRole, Theme, motion};
use crate::icons;
use crate::motion::flight::Flight;
use crate::overlay::modal::{DEFAULT_WINDOW, EXIT_RATIO};
use crate::overlay::sheet::{SCRIM_IN, SCRIM_OUT};

/// The room between a nav button and the window's edge.
const NAV_INSET: f32 = SPACE.lg;
/// What a nav button, and the counter, sit in: the zoom bar's own capsule.
const CAPSULE_PAD: f32 = SPACE.xxs;
const CAPSULE_RADIUS: f32 = RADIUS.lg;
/// The counter's room round its text, and how far down the top band it sits.
const COUNTER_PX: f32 = SPACE.md;
const COUNTER_PY: f32 = SPACE.xs;
const COUNTER_TOP: f32 = SPACE.md;

type Lens<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut ImageZoom>;

/// `Lightbox::new("lightbox", natural, image).alt("…").at(1, 5).zoom(lens).on_step(..).build(t, &zoom, layer)`.
pub struct Lightbox {
    key: String,
    natural: [f32; 2],
    image: El,
    alt: String,
    index: usize,
    total: usize,
    window: [f32; 2],
    reduced_motion: bool,
    flies_from: Option<String>,
}

impl Lightbox {
    /// A lightbox keyed `key` over an image of `natural` pixels drawn by `image` (the lightbox
    /// sizes and places it, names it by the alt text and keys it `<key>-image`, replacing any key
    /// the caller gave it: see [`flies_from`](Self::flies_from)).
    pub fn new(key: impl Into<String>, natural: [f32; 2], image: El) -> Self {
        Self {
            key: key.into(),
            natural,
            image,
            alt: String::new(),
            index: 0,
            total: 1,
            window: DEFAULT_WINDOW,
            reduced_motion: false,
            flies_from: None,
        }
    }

    /// The image flies from (and back to) the thumbnail picture whose flight id is `id`:
    /// [`picture_id`](super::image_gallery::picture_id) of the gallery and the image shown.
    /// The gallery must be built with [`lightbox`](super::image_gallery::ImageGallery::lightbox),
    /// and its picture may be on screen only while this one is not.
    ///
    /// The image keeps one key, `<key>-image`, for as long as the lightbox is open, stepping
    /// included: the lightbox sets it, so an app cannot vary it. That is what makes stepping swap
    /// in place. The same node then stays mounted while only its flight id changes, so Rune has
    /// nothing to match it with; a key that changed per picture would instead unmount one image and
    /// mount another in the same commit, leaving Rune to pair them with the thumbnails that
    /// change hands in it.
    pub fn flies_from(mut self, id: impl Into<String>) -> Self {
        self.flies_from = Some(id.into());
        self
    }

    /// The image's alt text: it names the dialog and the image.
    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        self.alt = alt.into();
        self
    }

    /// Which image of how many this is (`index` from 0): the counter and the buttons' ends.
    pub fn at(mut self, index: usize, total: usize) -> Self {
        self.total = total.max(1);
        self.index = index.min(self.total - 1);
        self
    }

    /// The window the preview fits the image to, in points (default [`DEFAULT_WINDOW`]); a view
    /// passes `crate::widgets::dialog_window(cx, zoom)`.
    pub fn window(mut self, window: [f32; 2]) -> Self {
        self.window = window;
        self
    }

    /// Under Reduce motion zoom steps land at once: a view passes `cx.is_reduced_motion()`.
    pub fn reduced_motion(mut self, on: bool) -> Self {
        self.reduced_motion = on;
        self
    }

    /// The lens onto the app's [`ImageZoom`]: `|s: &mut App| &mut s.media.zoom`. It is the
    /// app's state type this fixes for the callbacks that follow.
    pub fn zoom<S: 'static>(self, lens: impl for<'a> Fn(&'a mut S) -> &'a mut ImageZoom + 'static) -> BoundLightbox<S> {
        BoundLightbox { lightbox: self, lens: Rc::new(lens), step: None, close: None }
    }
}

/// A [`Lightbox`] with its lens: it takes the callbacks and builds.
pub struct BoundLightbox<S> {
    lightbox: Lightbox,
    lens: Lens<S>,
    step: Option<Rc<dyn Fn(&mut S, usize)>>,
    close: Option<Rc<dyn Fn(&mut S, &mut Tx)>>,
}

/// What a bare arrow `key` steps by: Right goes on and Left back, mirrored under right-to-left
/// text; `None` for any other key.
fn arrow_step(key: &Key, rtl: bool) -> Option<i32> {
    let delta = match key {
        Key::Left => -1,
        Key::Right => 1,
        _ => return None,
    };
    Some(if rtl { -delta } else { delta })
}

/// The previous and next buttons' glyphs, and whether each sits at the right edge: previous
/// points and sits left, next right, mirrored under right-to-left text.
fn nav_sides(rtl: bool) -> [(&'static rune::Icon, bool); 2] {
    if rtl { [(&icons::CHEVRON_RIGHT, true), (&icons::CHEVRON_LEFT, false)] } else { [(&icons::CHEVRON_LEFT, false), (&icons::CHEVRON_RIGHT, true)] }
}

/// Where a step of `delta` from `index` of `total` lands, or `None` at an end.
fn stepped(index: usize, total: usize, delta: i32) -> Option<usize> {
    let to = if delta < 0 { index.checked_sub(1)? } else { index + 1 };
    (to < total).then_some(to)
}

impl<S: 'static> BoundLightbox<S> {
    /// The image to show was stepped to (`i`, from 0), by a button or a key: the zoom is back at
    /// fit already; the app shows image `i`.
    pub fn on_step(mut self, f: impl Fn(&mut S, usize) + 'static) -> Self {
        self.step = Some(Rc::new(f));
        self
    }

    /// Escape, the zoom bar's close and a press on the backdrop ask to close.
    pub fn on_close(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.close = Some(Rc::new(f));
        self
    }

    /// The app's step to `to`, with the zoom reset first.
    fn go(&self) -> impl Fn(&mut S, usize) + 'static {
        let (lens, step) = (self.lens.clone(), self.step.clone());
        move |s: &mut S, to: usize| {
            lens(s).reset();
            if let Some(step) = &step {
                step(s, to);
            }
        }
    }

    /// A previous or next button in the zoom bar's capsule, pinned to a side of the window.
    fn nav(&self, t: Theme, name: &str, glyph: &'static rune::Icon, label: &str, to: Option<usize>, at_end: bool) -> El {
        let button = IconButton::new(glyph)
            .variant(IconButtonVariant::Ghost)
            .control_size(ControlSize::Large)
            .label(label.to_owned())
            .disabled(to.is_none())
            .build(t.k)
            .key(format!("{}-{name}", self.lightbox.key));
        let button = match to {
            Some(to) => {
                let go = self.go();
                button.on_press(move |s: &mut S| go(s, to))
            }
            None => button,
        };
        // A press that lands on the capsule or its disabled button is not the backdrop's: it must not close.
        let capsule = hold::<S>(row().center_y().padding(CAPSULE_PAD).radius(CAPSULE_RADIUS).fill(t.k.c.layer_01).child(button));
        let capsule = t.elevate(capsule, Elevation::Floating);
        let pin = if at_end { [None, Some(0.0), Some(NAV_INSET), Some(0.0)] } else { [Some(NAV_INSET), Some(0.0), None, Some(0.0)] };
        col().pin(pin[0], pin[1], pin[2], pin[3]).justify_center().child(capsule)
    }

    /// The counter, in a capsule at the top of the window.
    fn counter(&self, t: Theme) -> El {
        let lb = &self.lightbox;
        let label = sleipnir_i18n::t!("content.image.position", index = lb.index + 1, total = lb.total);
        // The clock role's digits are tabular, so the counter holds still as it counts.
        let digits = t.typeset(TextRole::Clock, label.clone()).a11y_hidden();
        let pill = row()
            .key(format!("{}-position", lb.key))
            .role("status")
            .label(label)
            .center_y()
            .px(COUNTER_PX)
            .py(COUNTER_PY)
            .radius(CAPSULE_RADIUS)
            .fill(t.k.c.layer_01)
            .child(digits);
        row().pin(Some(0.0), Some(COUNTER_TOP), Some(0.0), None).justify_center().child(t.elevate(hold::<S>(pill), Elevation::Floating))
    }

    /// Mounts the scrim and the preview onto the view's overlay `layer`. `zoom` is the app's.
    pub fn build(self, t: Theme, zoom: &ImageZoom, layer: &mut Vec<El>) {
        let k = &self.lightbox;
        let c = &t.k.c;
        let springs = SpringPair::with_exit_ratio(motion::OVERLAY, EXIT_RATIO);
        let scrim = el()
            .key(format!("{}-scrim", k.key))
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .fill(c.scrim)
            .a11y_hidden()
            .transition(Transition::opacity())
            .transition_motion(SCRIM_IN, SCRIM_OUT);
        let (index, total) = (k.index, k.total);
        let rtl = sleipnir_i18n::direction() == sleipnir_i18n::Direction::Rtl;
        let go = self.go();
        // Keyed by the lightbox, whatever the caller gave it: the image must keep one key across steps.
        let image = el_named(&k.image, &k.alt).key(format!("{}-image", k.key)).transition(Transition::scale(motion::DIALOG_FROM).springs(springs));
        // A flight replaces the scale-in when its thumbnail leaves as this mounts; with no match it stays.
        let image = match &k.flies_from {
            Some(id) => Flight::new(id.clone()).apply(image),
            None => image,
        };
        let lens = self.lens.clone();
        let mut preview = Preview::new(move |s: &mut S| lens(s), k.natural, image)
            .labels(
                rune::labels::label(rune::Label::ZoomOut),
                rune::labels::label(rune::Label::ZoomToFit),
                rune::labels::label(rune::Label::ZoomIn),
                sleipnir_i18n::t!("content.image.close"),
            )
            .controls_transition(Transition::opacity().springs(springs))
            .on_key(move |s: &mut S, ev: &KeyEvent, _: &mut Tx| {
                let m = ev.mods;
                if m.cmd || m.ctrl || m.alt || m.logo {
                    return false;
                }
                let Some(delta) = arrow_step(&ev.key, rtl) else { return false };
                // The lightbox takes every bare arrow, so none moves the page's focus behind it.
                if let Some(to) = stepped(index, total, delta) {
                    go(s, to);
                }
                true
            });
        if let Some(close) = self.close.clone() {
            preview = preview.on_close(move |s: &mut S, tx: &mut Tx| close(s, tx));
        }
        let mut root = preview.build(zoom, t.k, k.window, k.reduced_motion).role("dialog").label(k.alt.clone());
        if total > 1 {
            let [(back, back_end), (on, on_end)] = nav_sides(rtl);
            let previous = self.nav(t, "previous", back, sleipnir_i18n::t!("content.image.previous"), stepped(index, total, -1), back_end);
            let next = self.nav(t, "next", on, sleipnir_i18n::t!("content.image.next"), stepped(index, total, 1), on_end);
            root = root.child(previous).child(next).child(self.counter(t));
        }
        layer.push(scrim);
        layer.push(root);
    }
}

/// `e` takes a press for itself: the preview reads a press anywhere off its image and bar as the
/// backdrop's and closes. (A drag handler, not a press one: that would make `e` a control a
/// reader must name.)
fn hold<S: 'static>(e: El) -> El {
    e.on_drag(|_: &mut S, _: &mut Drag, _: &mut Tx| {})
}

/// The caller's image element as the lightbox shows it: an image named by `alt`.
fn el_named(image: &El, alt: &str) -> El {
    image.clone().role("img").label(alt.to_owned())
}

#[cfg(test)]
mod tests {
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};

    use super::*;
    use crate::content::image_gallery::{ImageGallery, picture_id};
    use crate::elements::testing::{a11y, both, click, info};

    mod flight;

    const WIN: [f32; 2] = [480.0, 360.0];
    const TOTAL: usize = 4;
    const ALTS: [&str; TOTAL] = ["Dawn", "Noon", "Dusk", "Night"];

    /// A test window holding what an app's lightbox does: which image is open, its zoom.
    struct Lb {
        t: Theme<'static>,
        viewing: Option<usize>,
        zoom: ImageZoom,
        reduced: bool,
        log: Vec<String>,
    }

    fn root(s: &Lb, _: &mut Cx<Lb>) -> El {
        let mut layer = Vec::new();
        let page = el().key("opener").size(80.0, 28.0).role("button").label("Open").focusable(true).on_press(|s: &mut Lb| s.viewing = Some(1));
        if let Some(i) = s.viewing {
            Lightbox::new("lb", [800.0, 600.0], el().key("lb-image").fill(s.t.p.accent))
                .alt(ALTS[i])
                .at(i, TOTAL)
                .window(WIN)
                .reduced_motion(s.reduced)
                .zoom(|s: &mut Lb| &mut s.zoom)
                .on_step(|s: &mut Lb, i| {
                    s.log.push(format!("step {i}"));
                    s.viewing = Some(i);
                })
                .on_close(|s: &mut Lb, _: &mut Tx| {
                    s.log.push("close".into());
                    s.viewing = None;
                })
                .build(s.t, &s.zoom, &mut layer);
        }
        el().key("window").w_full().h_full().child(page).children(layer)
    }

    fn mount_at(t: Theme<'static>, viewing: Option<usize>, reduced: bool) -> Runtime<Lb> {
        let state = Lb { t, viewing, zoom: ImageZoom::new(), reduced, log: Vec::new() };
        let mut rt = Runtime::new(state, root, (WIN[0], WIN[1]), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt
    }

    fn open(t: Theme<'static>, at: usize) -> Runtime<Lb> {
        mount_at(t, Some(at), false)
    }

    fn press(rt: &mut Runtime<Lb>, key: Key) {
        rt.key(KeyEvent { key, mods: Mods::default() });
        rt.frame(0.0);
    }

    fn settle(rt: &mut Runtime<Lb>) {
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
    }

    #[test]
    fn content_lightbox_is_a_dialog_named_by_the_alt_over_the_themes_scrim() {
        for t in both() {
            let rt = open(t, 1);
            assert_eq!(info(&rt, "lb-scrim").fill, t.k.c.scrim);
            assert_eq!(info(&rt, "lb-scrim").rect, [0.0, 0.0, WIN[0], WIN[1]]);
            assert!(a11y(&rt, "lb-scrim").is_none(), "the scrim is out of the tree");
            let dialog = a11y(&rt, "image-preview").map(|n| (n["role"].clone(), n["name"].clone()));
            assert_eq!(dialog, Some(("dialog".into(), "Noon".into())));
            let image = a11y(&rt, "lb-image").map(|n| (n["role"].clone(), n["name"].clone()));
            assert_eq!(image, Some(("image".into(), "Noon".into())));
            assert_eq!(info(&rt, "image-preview-close").label.as_deref(), Some("Close"));
        }
    }

    #[test]
    fn content_lightbox_counts_its_place_and_names_its_step_buttons() {
        for t in both() {
            let rt = open(t, 1);
            let pos = info(&rt, "lb-position");
            assert_eq!((pos.role, pos.label.as_deref()), ("status", Some("2 of 4")));
            let (prev, next) = (info(&rt, "lb-previous"), info(&rt, "lb-next"));
            assert_eq!((prev.role, prev.label.as_deref(), prev.focusable), ("button", Some("Previous image"), true));
            assert_eq!((next.role, next.label.as_deref(), next.focusable), ("button", Some("Next image"), true));
            assert!(prev.rect[0] < next.rect[0], "previous at the leading edge");
            assert!(prev.rect[1] > 0.0 && (prev.rect[1] + prev.rect[3] / 2.0 - WIN[1] / 2.0).abs() < 1.0, "centred on the window's height");
        }
    }

    #[test]
    fn content_lightbox_the_buttons_step_and_the_ends_disable_them() {
        let mut rt = open(both()[0], 1);
        click(&mut rt, "lb-next");
        assert_eq!(rt.state.log, ["step 2"]);
        click(&mut rt, "lb-previous");
        click(&mut rt, "lb-previous");
        assert_eq!(rt.state.log, ["step 2", "step 1", "step 0"]);
        assert_eq!(info(&rt, "lb-position").label.as_deref(), Some("1 of 4"));
        assert!(!info(&rt, "lb-previous").focusable, "nothing before the first");
        click(&mut rt, "lb-previous");
        assert_eq!(rt.state.log.len(), 3, "a disabled button steps nowhere, and does not close: {:?}", rt.state.log);
        assert_eq!(rt.state.viewing, Some(0));
        let mut last = open(both()[1], TOTAL - 1);
        assert!(!info(&last, "lb-next").focusable, "nothing after the last");
        click(&mut last, "lb-next");
        assert!(last.state.log.is_empty());
    }

    #[test]
    fn content_lightbox_arrows_and_buttons_mirror_under_right_to_left_text() {
        assert_eq!((arrow_step(&Key::Right, false), arrow_step(&Key::Left, false)), (Some(1), Some(-1)), "left to right: Right goes on");
        assert_eq!((arrow_step(&Key::Right, true), arrow_step(&Key::Left, true)), (Some(-1), Some(1)), "right to left: Left goes on");
        assert_eq!(arrow_step(&Key::Up, false), None, "only Left and Right step");
        let [ltr_previous, ltr_next] = nav_sides(false);
        assert!(std::ptr::eq(ltr_previous.0, &icons::CHEVRON_LEFT) && !ltr_previous.1, "previous at the left, pointing left");
        assert!(std::ptr::eq(ltr_next.0, &icons::CHEVRON_RIGHT) && ltr_next.1, "next at the right, pointing right");
        let [rtl_previous, rtl_next] = nav_sides(true);
        assert!(std::ptr::eq(rtl_previous.0, &icons::CHEVRON_RIGHT) && rtl_previous.1, "previous at the right, pointing right");
        assert!(std::ptr::eq(rtl_next.0, &icons::CHEVRON_LEFT) && !rtl_next.1, "next at the left, pointing left");
    }

    #[test]
    fn content_lightbox_arrow_keys_step_and_stop_at_the_ends() {
        let mut rt = open(both()[0], 1);
        press(&mut rt, Key::Right);
        press(&mut rt, Key::Right);
        press(&mut rt, Key::Right);
        assert_eq!(rt.state.log, ["step 2", "step 3"], "the third → is past the end");
        press(&mut rt, Key::Left);
        assert_eq!(rt.state.log.last().map(String::as_str), Some("step 2"));
        rt.key(KeyEvent { key: Key::Left, mods: Mods { cmd: true, ..Mods::default() } });
        rt.frame(0.0);
        assert_eq!(rt.state.log.len(), 3, "⌘ ← is not a step");
        let mut first = open(both()[1], 0);
        press(&mut first, Key::Left);
        assert!(first.state.log.is_empty(), "nothing before the first");
    }

    #[test]
    fn content_lightbox_stepping_resets_the_zoom_to_fit() {
        let mut rt = open(both()[0], 1);
        rt.update(|s, _| s.reduced = true);
        rt.frame(0.0);
        click(&mut rt, "image-preview-zoom-in");
        assert!(rt.state.zoom.zoomed(), "zoomed in");
        click(&mut rt, "lb-next");
        assert!(!rt.state.zoom.zoomed(), "the next image opens fitted");
        assert_eq!(rt.state.viewing, Some(2));
    }

    #[test]
    fn content_lightbox_escape_fits_a_zoomed_image_first_then_closes() {
        let mut rt = open(both()[0], 1);
        rt.update(|s, _| s.reduced = true);
        rt.frame(0.0);
        click(&mut rt, "image-preview-zoom-in");
        press(&mut rt, Key::Escape);
        assert!(rt.state.log.is_empty() && !rt.state.zoom.zoomed(), "the first Escape zooms back out: {:?}", rt.state.log);
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.log, ["close"]);
        assert_eq!(rt.state.viewing, None);
    }

    #[test]
    fn content_lightbox_the_close_button_and_the_backdrop_close_it() {
        let mut rt = open(both()[0], 1);
        click(&mut rt, "image-preview-close");
        assert_eq!(rt.state.log, ["close"]);
        let mut rt = open(both()[1], 1);
        rt.pointer_down(WIN[0] - 2.0, 2.0);
        rt.pointer_up(WIN[0] - 2.0, 2.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["close"], "a press on the backdrop");
    }

    #[test]
    fn content_lightbox_one_image_has_no_buttons_and_no_counter() {
        let t = both()[0];
        let state = Lb { t, viewing: Some(0), zoom: ImageZoom::new(), reduced: false, log: Vec::new() };
        fn single(s: &Lb, _: &mut Cx<Lb>) -> El {
            let mut layer = Vec::new();
            Lightbox::new("lb", [100.0, 100.0], el().key("lb-image").fill(s.t.p.accent))
                .alt("Only")
                .window(WIN)
                .zoom(|s: &mut Lb| &mut s.zoom)
                .build(s.t, &s.zoom, &mut layer);
            el().key("window").w_full().h_full().children(layer)
        }
        let mut rt = Runtime::new(state, single, (WIN[0], WIN[1]), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        let keys: Vec<_> = rt.elements().into_iter().filter_map(|e| e.key).collect();
        assert!(["lb-previous", "lb-next", "lb-position"].iter().all(|k| !keys.iter().any(|x| x == k)), "{keys:?}");
        assert!(keys.iter().any(|k| k == "image-preview-close"), "it still closes and zooms");
    }

    #[test]
    fn content_lightbox_zoom_steps_land_at_once_under_reduce_motion() {
        let mut moving = open(both()[0], 1);
        click(&mut moving, "image-preview-zoom-in");
        assert!(moving.state.zoom.gliding(), "a glide runs until the app polls it");
        let mut reduced = mount_at(both()[0], Some(1), true);
        click(&mut reduced, "image-preview-zoom-in");
        assert!(reduced.state.zoom.zoomed() && !reduced.state.zoom.gliding(), "it lands at once");
    }

    #[test]
    fn content_lightbox_focus_stays_inside_and_returns_to_the_opener() {
        let mut rt = mount_at(both()[0], None, false);
        click(&mut rt, "opener");
        settle(&mut rt);
        assert_eq!(rt.state.viewing, Some(1));
        let inside = |rt: &Runtime<Lb>| rt.elements().into_iter().find(|e| e.focused).map(|e| e.path.starts_with(&info(rt, "image-preview").path));
        assert_eq!(inside(&rt), Some(true), "focus opens inside the lightbox");
        for _ in 0..4 {
            press(&mut rt, Key::Tab);
            assert_eq!(inside(&rt), Some(true), "Tab stays in");
        }
        press(&mut rt, Key::Escape);
        settle(&mut rt);
        assert_eq!(rt.state.viewing, None);
        let focused = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
        assert_eq!(focused.as_deref(), Some("opener"), "focus returns to what opened it");
    }

    /// A page of a gallery (three squares) and the lightbox it opens, as an app wires them.
    struct Fx {
        t: Theme<'static>,
        viewing: Option<usize>,
        zoom: ImageZoom,
        /// Whether the gallery and lightbox are wired to fly.
        flies: bool,
        /// Whether the caller keys the lightbox image by the picture it shows (an app must not).
        keyed: bool,
    }

    const IDS: [&str; 3] = ["a", "b", "c"];
    const FRAME: f64 = 1.0 / 60.0;
    /// More frames than the flight and the scrim take.
    const FRAMES: usize = 60;

    fn page(s: &Fx, _: &mut Cx<Fx>) -> El {
        let mut layer = Vec::new();
        let mut gallery = ImageGallery::new("g").width(240.0).row_height(100.0);
        for id in IDS {
            gallery = gallery.image(id, 1.0, el().fill(s.t.p.accent)).alt(id);
        }
        if s.flies {
            gallery = gallery.lightbox(s.viewing);
        }
        let gallery = gallery.on_open(|s: &mut Fx, i| s.viewing = Some(i)).build(s.t);
        if let Some(i) = s.viewing {
            let image = el().key(if s.keyed { format!("pic-{i}") } else { "lb-image".into() }).fill(s.t.p.accent);
            let mut lightbox = Lightbox::new("lb", [800.0, 600.0], image).alt(IDS[i]).at(i, IDS.len()).window(WIN);
            if s.flies {
                lightbox = lightbox.flies_from(picture_id("g", IDS[i]));
            }
            lightbox
                .zoom(|s: &mut Fx| &mut s.zoom)
                .on_step(|s: &mut Fx, i| s.viewing = Some(i))
                .on_close(|s: &mut Fx, _: &mut Tx| s.viewing = None)
                .build(s.t, &s.zoom, &mut layer);
        }
        el().key("window").w_full().h_full().child(el().key("page").padding(20.0).child(gallery)).children(layer)
    }

    fn mount_fx(t: Theme<'static>, flies: bool, reduced: bool) -> Runtime<Fx> {
        let mut rt =
            Runtime::new(Fx { t, viewing: None, zoom: ImageZoom::new(), flies, keyed: false }, page, (WIN[0], WIN[1]), Env::new(t.dark(), 2.0));
        rt.set_system_reduced_motion(reduced);
        rt.frame(0.0);
        rt
    }

    /// The lightbox image's rect and scale after each frame; `None` once it is gone.
    fn image_frames(rt: &mut Runtime<Fx>) -> Vec<Option<([f32; 4], f32)>> {
        (0..FRAMES)
            .map(|_| {
                rt.frame(FRAME);
                rt.elements().into_iter().find(|e| e.key.as_deref() == Some("lb-image") && !e.exiting).map(|e| (e.rect, e.scale))
            })
            .collect()
    }

    fn centre(r: [f32; 4]) -> [f32; 2] {
        [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0]
    }

    #[test]
    fn content_lightbox_flies_out_of_its_thumbnail_and_rests_in_its_place() {
        for t in both() {
            let mut rt = mount_fx(t, true, false);
            let thumb = info(&rt, "g-b-image").rect;
            click(&mut rt, "g-b");
            let frames = image_frames(&mut rt);
            let first = frames[0].map(|f| f.0).unwrap_or_default();
            let rest = frames.last().copied().flatten().map(|f| f.0).unwrap_or_default();
            assert!(rest[2] > thumb[2] * 2.0, "the lightbox image is far larger than its thumbnail: {rest:?} vs {thumb:?}");
            assert!(first[2] < rest[2] * 0.8, "it starts near the thumbnail's size: {first:?}");
            assert!((centre(first)[0] - centre(thumb)[0]).abs() < (centre(rest)[0] - centre(thumb)[0]).abs(), "and nearer its place: {first:?}");
            let widths: Vec<f32> = frames.iter().flatten().map(|f| f.0[2]).collect();
            assert!(widths.iter().any(|&w| w > first[2] + 1.0 && w < rest[2] - 1.0), "mid-flight it is between the two: {widths:?}");
            assert!(widths.windows(2).all(|w| w[1] >= w[0] - 1e-3), "it only grows: {widths:?}");
            assert!(frames.last().copied().flatten().is_some_and(|f| f.1 == 1.0), "at rest it is at full size");
        }
    }

    #[test]
    fn content_lightbox_without_a_thumbnail_to_fly_from_it_scales_in_as_before() {
        let mut rt = mount_fx(both()[0], false, false);
        click(&mut rt, "g-b");
        let frames = image_frames(&mut rt);
        assert!(frames.iter().flatten().any(|f| f.1 < 1.0 && f.1 >= motion::DIALOG_FROM), "it grows from DIALOG_FROM: {frames:?}");
        assert!(frames.last().copied().flatten().is_some_and(|f| f.1 == 1.0));
    }

    #[test]
    fn content_lightbox_the_thumbnails_picture_is_held_while_it_is_open_and_returns() {
        let mut rt = mount_fx(both()[1], true, false);
        assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("g-b-image")));
        click(&mut rt, "g-b");
        image_frames(&mut rt);
        let keys = |rt: &Runtime<Fx>| rt.elements().into_iter().filter(|e| !e.exiting).filter_map(|e| e.key).collect::<Vec<_>>();
        let open = keys(&rt);
        assert!(open.iter().any(|k| k == "g-b-image-held") && !open.iter().any(|k| k == "g-b-image"), "{open:?}");
        assert!(open.iter().any(|k| k == "g-a-image") && open.iter().any(|k| k == "g-c-image"), "the others keep theirs");
        press_close(&mut rt);
        let closed = keys(&rt);
        assert!(closed.iter().any(|k| k == "g-b-image") && !closed.iter().any(|k| k == "g-b-image-held"), "{closed:?}");
    }

    fn press_close(rt: &mut Runtime<Fx>) {
        click(rt, "image-preview-close");
        for _ in 0..FRAMES {
            rt.frame(FRAME);
        }
        assert_eq!(rt.state.viewing, None);
    }

    #[test]
    fn content_lightbox_flies_back_to_its_thumbnail_on_close() {
        let mut rt = mount_fx(both()[0], true, false);
        click(&mut rt, "g-b");
        image_frames(&mut rt);
        let thumb = info(&rt, "g-b-image-held").rect;
        click(&mut rt, "image-preview-close");
        let mut widths = Vec::new();
        for _ in 0..FRAMES {
            rt.frame(FRAME);
            if let Some(e) = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("g-b-image") && !e.exiting) {
                widths.push(e.rect[2]);
            }
        }
        assert!(widths.first().is_some_and(|&w| w > thumb[2] * 1.5), "it starts at the lightbox's size: {widths:?}");
        assert!(widths.iter().any(|&w| w > thumb[2] + 1.0 && w < thumb[2] * 1.5), "flies through the sizes between: {widths:?}");
        assert!(widths.windows(2).all(|w| w[1] <= w[0] + 1e-3), "it only shrinks: {widths:?}");
        assert_eq!(info(&rt, "g-b-image").rect, thumb, "to where its thumbnail rests");
    }

    #[test]
    fn content_lightbox_does_not_fly_under_reduce_motion() {
        for t in both() {
            let mut rt = mount_fx(t, true, true);
            let thumb = info(&rt, "g-b-image").rect;
            click(&mut rt, "g-b");
            let frames = image_frames(&mut rt);
            let rests = frames.last().copied().flatten().map(|f| f.0);
            assert!(frames.iter().flatten().all(|f| f.1 == 1.0), "no scale: {frames:?}");
            assert!(frames.iter().flatten().all(|f| Some(f.0) == rests), "it is at its place from the first frame: {frames:?}");
            assert_ne!(rests, Some(thumb), "in the lightbox, not the thumbnail");
            press_close(&mut rt);
            assert_eq!(info(&rt, "g-b-image").rect, thumb, "the thumbnail's picture is back where it was");
        }
    }

    #[test]
    fn content_lightbox_comes_to_rest() {
        let mut rt = open(both()[1], 2);
        settle(&mut rt);
        assert_eq!(info(&rt, "lb-image").scale, 1.0);
        assert!(!rt.state.zoom.gliding());
    }
}
