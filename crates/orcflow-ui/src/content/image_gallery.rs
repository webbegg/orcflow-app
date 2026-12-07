//! ImageGallery: images in justified rows that keep their shapes (opencode's bento).
//!
//! ```ignore
//! ImageGallery::new("shots")
//!     .width(480.0)
//!     .row_height(120.0)
//!     .image("sunrise", 1.5, el().pixels_fit(&sunrise, SurfaceFit::Fill)).alt("Sunrise over a ridge")
//!     .image("tower", 0.6, tower_el).alt("A tall tower")
//!     .on_open(|s: &mut App, i| s.viewing = Some(i))
//!     .build(t)
//! ```
//!
//! - **Layout**: [`justify`] is the pure rule. Images fill a row left to right until one more
//!   would not fit at the row height; the row then takes whichever of "with it" and "without
//!   it" lands nearer [`row_height`](ImageGallery::row_height), and every picture in it is scaled
//!   by one factor so the row is exactly as wide as the gallery and each keeps its aspect (a
//!   tile never crops, so the caller's image fills its tile as is). The last row is never
//!   stretched past the row height: it stays ragged.
//! - **Thumbnails**: each is a `button` named by its [`alt`](ImageGallery::alt) text (the image's
//!   id when it has none), with [`RADIUS`]`.lg` corners that clip the picture, a hover and a
//!   pressed fill over it, and the shared focus ring. A press, and Enter or Space on the focused
//!   one, call [`on_open`](ImageGallery::on_open) with the image's index.
//! - **Order**: images keep the order they were added in; Tab walks them row by row.
//! - **Accessibility**: the gallery is a `group` named by [`name`](ImageGallery::name) when it
//!   has one (the library has no word to name it with, so the caller's own); the pictures
//!   themselves are hidden from the tree, the buttons carry their names.
//!
//! Keyed `<key>`; rows `<key>-row-<r>`; thumbnails `<key>-<id>`, their pictures `<key>-<id>-image`
//! and the fill over them `<key>-<id>-shade`. A gallery's thumbnails are keyed from its own key
//! and the image's id, so two galleries on a page never clash, and an image keeps its key when
//! the rows re-flow around it.
//!
//! - **Flying to the lightbox**: [`lightbox`](ImageGallery::lightbox) opts the gallery in, with
//!   the image the lightbox shows now (if any). Every picture then carries the flight id
//!   [`picture_id`]`(key, id)` (its own key), and the open one is drawn under a key of its own,
//!   `<key>-<id>-image-held`, with no id: the picture leaves the tree as the lightbox's image
//!   mounts with that id (see [`Lightbox::flies_from`](super::lightbox::Lightbox::flies_from)),
//!   which is what Rune matches, and comes back as it unmounts. The still frame is the same
//!   (the held picture draws what the other did). Without the call nothing is matched.
//!
//! The lightbox that opens from it is [`Lightbox`](super::lightbox::Lightbox).

use std::rc::Rc;

use rune::{El, Transition, col, el, row};

use crate::focus::FocusExt;
use crate::foundations::{RADIUS, SPACE, Theme};
use crate::motion::flight::Flight;

/// Between thumbnails, across and down.
pub const GAP: f32 = SPACE.xs;
/// The gallery's width unless `.width(w)` says otherwise.
pub const DEFAULT_WIDTH: f32 = 480.0;
/// The height rows aim for unless `.row_height(h)` says otherwise.
pub const DEFAULT_ROW_HEIGHT: f32 = 120.0;
/// The most and the least an aspect (width over height) can say: a picture past either is laid
/// out as if it were at the limit, so a hairline panorama or a zero never makes a row of no
/// height or a tile of no width.
pub const ASPECT_RANGE: [f32; 2] = [0.05, 20.0];
/// The thumbnails' corner radius.
const THUMB_RADIUS: f32 = RADIUS.lg;

/// The flight id of the picture of image `id` in the gallery keyed `gallery`: what
/// [`ImageGallery::lightbox`] gives its picture and what the lightbox's image takes to fly from it.
pub fn picture_id(gallery: &str, id: &str) -> String {
    format!("{gallery}-{id}-image")
}

/// An aspect as the layout reads it: finite, and inside [`ASPECT_RANGE`]; anything else (zero,
/// negative, NaN) is a square.
fn sane(aspect: f32) -> f32 {
    if aspect.is_finite() && aspect > 0.0 { aspect.clamp(ASPECT_RANGE[0], ASPECT_RANGE[1]) } else { 1.0 }
}

/// The height at which `sum` of aspects over `n` tiles fills `width` with `gap` between them.
fn fill_height(sum: f32, n: usize, width: f32, gap: f32) -> f32 {
    (width - gap * n.saturating_sub(1) as f32) / sum
}

/// Rows of image index and size, `[w, h]` in points, for pictures of these `aspects` (width over
/// height) in a block `width` wide, rows aiming for `target_h` and `gap` between tiles.
///
/// Every row but the last is exactly `width` wide (its tiles and the gaps between them) at one
/// height, each tile at its picture's aspect. The last is at `target_h` or less, never scaled up
/// to fill. Empty when there is nothing to lay out or no room for it: no aspects, or a `width`
/// or `target_h` that is not a positive number. A negative or unfinite `gap` is 0; an aspect
/// that is not a positive number is a square, and one beyond [`ASPECT_RANGE`] is held to it.
/// A picture wider than the block alone (a panorama) fills a row as short as its shape makes
/// it; beside others it shrinks the row to fit.
///
/// A row closes when the next picture would not fit at `target_h`: it keeps that picture or
/// leaves it for the next row, whichever lands the row's height nearer `target_h`.
pub fn justify(aspects: &[f32], width: f32, target_h: f32, gap: f32) -> Vec<Vec<(usize, [f32; 2])>> {
    let positive = |v: f32| v.is_finite() && v > 0.0;
    if aspects.is_empty() || !positive(width) || !positive(target_h) {
        return Vec::new();
    }
    let gap = if gap.is_finite() && gap > 0.0 { gap } else { 0.0 };
    let aspects: Vec<f32> = aspects.iter().map(|&a| sane(a)).collect();
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut cur: Vec<usize> = Vec::new();
    let mut sum = 0.0;
    for (i, &a) in aspects.iter().enumerate() {
        cur.push(i);
        sum += a;
        // Whether the row, at the target height, has reached the block's width.
        if sum * target_h + gap * ((cur.len() - 1) as f32) < width {
            continue;
        }
        if cur.len() > 1 {
            let with = fill_height(sum, cur.len(), width, gap);
            let without = fill_height(sum - a, cur.len() - 1, width, gap);
            // Keep it when the row then lands nearer the target (and has room at all).
            if with > 0.0 && (with - target_h).abs() > (without - target_h).abs() {
                cur.pop();
                rows.push(std::mem::take(&mut cur));
                cur.push(i);
                sum = a;
                if sum * target_h < width {
                    continue;
                }
            }
        }
        rows.push(std::mem::take(&mut cur));
        sum = 0.0;
    }
    let mut out: Vec<Vec<(usize, [f32; 2])>> = rows.into_iter().map(|r| sized(&r, &aspects, width, target_h, gap, true)).collect();
    if !cur.is_empty() {
        out.push(sized(&cur, &aspects, width, target_h, gap, false));
    }
    out
}

/// One row's tiles. A `full` row is scaled to exactly `width` (its last tile takes what the
/// others leave, so the sum is exact); a ragged one is at `target_h`, or less when it would
/// overflow.
fn sized(row: &[usize], aspects: &[f32], width: f32, target_h: f32, gap: f32, full: bool) -> Vec<(usize, [f32; 2])> {
    let sum: f32 = row.iter().map(|&i| aspects[i]).sum();
    let fit = fill_height(sum, row.len(), width, gap);
    let h = if full { fit } else { fit.min(target_h) };
    let mut left = width - gap * row.len().saturating_sub(1) as f32;
    row.iter()
        .enumerate()
        .map(|(k, &i)| {
            let w = if full && k + 1 == row.len() { left } else { aspects[i] * h };
            left -= w;
            (i, [w, h])
        })
        .collect()
}

/// One picture in the gallery.
struct Picture {
    id: String,
    aspect: f32,
    alt: Option<String>,
    image: El,
}

/// What a thumbnail does when pressed, made at `on_open` over the app's state type.
type Open = Rc<dyn Fn(El, usize) -> El>;

/// `ImageGallery::new("shots").width(480.0).image("a", 1.5, el).alt("A").on_open(..).build(t)`.
pub struct ImageGallery {
    key: String,
    width: f32,
    row_height: f32,
    name: Option<String>,
    pictures: Vec<Picture>,
    open: Option<Open>,
    /// `Some(shown)` when its pictures fly to a lightbox: the index it shows now.
    flies: Option<Option<usize>>,
}

impl ImageGallery {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), width: DEFAULT_WIDTH, row_height: DEFAULT_ROW_HEIGHT, name: None, pictures: Vec::new(), open: None, flies: None }
    }

    /// The pictures fly to and from a [`Lightbox`](super::lightbox::Lightbox) that shows image
    /// `shown` (an index in the order added) now, or none: pass what the app's `viewing` holds.
    /// The lightbox takes [`picture_id`] with `flies_from`. Without this nothing is matched.
    pub fn lightbox(mut self, shown: Option<usize>) -> Self {
        self.flies = Some(shown);
        self
    }

    /// The block's width in points (default [`DEFAULT_WIDTH`]): rows fill it.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// The height rows aim for, in points (default [`DEFAULT_ROW_HEIGHT`]).
    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = height;
        self
    }

    /// The gallery's name for assistive technology ("Screenshots").
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Adds a picture: `id` keys its thumbnail, `aspect` is its width over its height, `image`
    /// the element that draws it (the gallery sizes it to its tile).
    pub fn image(mut self, id: impl Into<String>, aspect: f32, image: El) -> Self {
        self.pictures.push(Picture { id: id.into(), aspect, alt: None, image });
        self
    }

    /// The alt text of the picture added last: the name of its button.
    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        if let Some(p) = self.pictures.last_mut() {
            p.alt = Some(alt.into());
        }
        self
    }

    /// A thumbnail pressed (pointer, Enter or Space): `f` gets the picture's index in the order
    /// added, to open it in a [`Lightbox`](super::lightbox::Lightbox).
    pub fn on_open<S: 'static>(mut self, f: impl Fn(&mut S, usize) + 'static) -> Self {
        let f = Rc::new(f);
        self.open = Some(Rc::new(move |thumb: El, i: usize| {
            let f = f.clone();
            thumb.press_on_return().on_press(move |s: &mut S| f(s, i))
        }));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let aspects: Vec<f32> = self.pictures.iter().map(|p| p.aspect).collect();
        let rows = justify(&aspects, self.width, self.row_height, GAP);
        let mut pictures: Vec<Option<Picture>> = self.pictures.into_iter().map(Some).collect();
        let key = self.key;
        let mut block = col().key(key.clone()).w(self.width).gap(GAP);
        if let Some(name) = self.name {
            block = block.role("group").label(name);
        }
        for (r, tiles) in rows.into_iter().enumerate() {
            let mut line = row().key(format!("{key}-row-{r}")).gap(GAP);
            for (i, [w, h]) in tiles {
                if let Some(p) = pictures.get_mut(i).and_then(Option::take) {
                    line = line.child(thumb(t, &key, p, [w, h], i, self.open.as_ref(), self.flies.map(|shown| shown == Some(i))));
                }
            }
            block = block.child(line);
        }
        block
    }
}

/// One thumbnail: the picture clipped to its corners under a hover and pressed fill.
///
/// `flies` is `Some(held)` when the gallery flies its pictures: `held` is the one the lightbox shows.
fn thumb(t: Theme, gallery: &str, p: Picture, [w, h]: [f32; 2], index: usize, open: Option<&Open>, flies: Option<bool>) -> El {
    let c = &t.k.c;
    let key = format!("{gallery}-{}", p.id);
    let image = p.image.absolute(0.0, 0.0).w_full().h_full().a11y_hidden();
    let image = match flies {
        // Nothing to match: another key, so the one that flies leaves, and no transition to show.
        Some(true) => image.key(format!("{key}-image-held")).transition(Transition::none()),
        Some(false) => Flight::new(picture_id(gallery, &p.id)).apply(image.key(picture_id(gallery, &p.id)).transition(Transition::none())),
        None => image.key(picture_id(gallery, &p.id)),
    };
    // The fills sit over the picture, which draws over its box's own fill and hover.
    let shade = el()
        .key(format!("{key}-shade"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .radius(THUMB_RADIUS)
        .fill(rune::Color::TRANSPARENT)
        .hover(c.hover)
        .press(c.pressed)
        .a11y_hidden();
    let button = el()
        .key(key)
        .size(w, h)
        .role("button")
        .label(p.alt.unwrap_or(p.id))
        .focusable(true)
        .focus_default(t.p)
        .radius(THUMB_RADIUS)
        .clip_rounded(THUMB_RADIUS)
        .child(image)
        .child(shade);
    match open {
        Some(open) => open(button, index),
        None => button,
    }
}

#[cfg(test)]
mod tests {
    use rune::{Key, KeyEvent, Mods};

    use super::*;
    use crate::elements::testing::{a11y, both, click, info, mount};

    const EPS: f32 = 1e-3;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() <= EPS
    }

    /// Every row but the last fills `width` exactly at one height, each tile at its aspect; the
    /// last is no taller than `target`; every image is placed once, in order.
    fn check(aspects: &[f32], width: f32, target: f32, gap: f32) {
        let rows = justify(aspects, width, target, gap);
        let order: Vec<usize> = rows.iter().flatten().map(|t| t.0).collect();
        assert_eq!(order, (0..aspects.len()).collect::<Vec<_>>(), "each image once, in order: {aspects:?}");
        for (r, row) in rows.iter().enumerate() {
            let h = row[0].1[1];
            let span: f32 = row.iter().map(|t| t.1[0]).sum::<f32>() + gap * (row.len() - 1) as f32;
            assert!(row.iter().all(|t| close(t.1[1], h)), "one height per row: {row:?}");
            for &(i, [w, tile_h]) in row {
                assert!(close(w / tile_h, sane(aspects[i])), "tile {i} keeps its aspect: {w} x {tile_h}");
            }
            if r + 1 < rows.len() {
                assert!(close(span, width), "row {r} spans {span}, not {width}");
            } else {
                assert!(h <= target + EPS && span <= width + EPS, "the last row stays ragged: {span} of {width} at {h}");
            }
        }
    }

    #[test]
    fn content_image_gallery_justify_empty_and_unusable_inputs_lay_out_nothing() {
        assert!(justify(&[], 300.0, 100.0, 4.0).is_empty());
        for (w, h) in [(0.0, 100.0), (-5.0, 100.0), (f32::NAN, 100.0), (300.0, 0.0), (300.0, -1.0), (300.0, f32::INFINITY)] {
            assert!(justify(&[1.0, 2.0], w, h, 4.0).is_empty(), "width {w}, target {h}");
        }
    }

    #[test]
    fn content_image_gallery_justify_equal_squares_make_full_rows_of_three() {
        let rows = justify(&[1.0; 6], 300.0, 100.0, 0.0);
        let expect = vec![
            vec![(0, [100.0, 100.0]), (1, [100.0, 100.0]), (2, [100.0, 100.0])],
            vec![(3, [100.0, 100.0]), (4, [100.0, 100.0]), (5, [100.0, 100.0])],
        ];
        assert_eq!(rows, expect);
    }

    #[test]
    fn content_image_gallery_justify_gaps_come_out_of_the_width_and_the_nearer_row_wins() {
        // Three squares at 100 would need 314 of 214: with the third they shrink to 66.7 (33
        // off the target), without it they grow to 103.5 (3.5 off), so the row is two.
        let rows = justify(&[1.0; 4], 214.0, 100.0, 7.0);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].iter().map(|t| t.0).collect::<Vec<_>>(), [0, 1]);
        assert!(rows[0].iter().all(|t| close(t.1[0], 103.5) && close(t.1[1], 103.5)), "{:?}", rows[0]);
        assert_eq!(rows[1], vec![(2, [100.0, 100.0]), (3, [100.0, 100.0])], "the last row is not stretched to 214");
        check(&[1.0; 4], 214.0, 100.0, 7.0);
    }

    #[test]
    fn content_image_gallery_justify_the_last_row_never_grows_past_the_target() {
        let rows = justify(&[1.5, 1.5, 1.0], 600.0, 100.0, 4.0);
        // All three at 100 need 400 + 8 of 600: one ragged row, left as it is.
        assert_eq!(rows.len(), 1);
        assert!(rows[0].iter().all(|t| t.1[1] == 100.0));
        let one = justify(&[0.5], 600.0, 100.0, 4.0);
        assert_eq!(one, vec![vec![(0, [50.0, 100.0])]]);
    }

    #[test]
    fn content_image_gallery_justify_mixed_aspects_keep_exact_sums_and_aspects() {
        let sets: [&[f32]; 6] = [
            &[1.5, 0.67, 1.0, 1.78, 0.75, 1.33, 2.4],
            &[1.0, 1.0, 1.0, 1.0, 1.0],
            &[0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5],
            &[3.0, 3.0, 0.3, 0.3, 1.0],
            &[1.7, 1.7, 1.7, 1.7, 1.7, 1.7, 1.7],
            &[0.9],
        ];
        for aspects in sets {
            for (width, target, gap) in [(480.0, 120.0, 4.0), (320.0, 90.0, 0.0), (1000.0, 200.0, 8.0), (97.0, 61.0, 3.0)] {
                check(aspects, width, target, gap);
            }
        }
    }

    #[test]
    fn content_image_gallery_justify_a_huge_panorama_fills_a_thin_row() {
        // Alone it spans the block at its own height; two of them are a row each.
        assert_eq!(justify(&[12.0], 300.0, 100.0, 0.0), vec![vec![(0, [300.0, 25.0])]]);
        assert_eq!(justify(&[12.0, 12.0], 300.0, 100.0, 0.0), vec![vec![(0, [300.0, 25.0])], vec![(1, [300.0, 25.0])]]);
        // Beside a square it shrinks the row (23 high, 77 off the target) rather than stretch the square to 300.
        let rows = justify(&[1.0, 12.0, 1.0], 300.0, 100.0, 0.0);
        assert_eq!(rows.len(), 2, "{rows:?}");
        let h = 300.0 / 13.0;
        assert!(close(rows[0][0].1[1], h) && close(rows[0][1].1[0], 12.0 * h), "{:?}", rows[0]);
        assert_eq!(rows[1], vec![(2, [100.0, 100.0])], "the square after it is the ragged last row");
        check(&[1.0, 12.0, 1.0], 300.0, 100.0, 0.0);
    }

    #[test]
    fn content_image_gallery_justify_zero_negative_and_unfinite_aspects_are_squares() {
        let odd = justify(&[0.0, -2.0, f32::NAN, f32::INFINITY, 1.0], 400.0, 100.0, 0.0);
        let square = justify(&[1.0; 5], 400.0, 100.0, 0.0);
        assert_eq!(odd, square);
        // Beyond the range they are held to it: a hairline picture still has a width.
        let thin = justify(&[1e-9], 400.0, 100.0, 0.0);
        assert!(thin[0][0].1[0] > 0.0);
        check(&[0.0, -2.0, 1e-9, 1e9, 1.0], 400.0, 100.0, 0.0);
    }

    #[test]
    fn content_image_gallery_justify_a_gap_wider_than_the_block_leaves_one_to_a_row() {
        let rows = justify(&[1.0, 1.0, 1.0], 50.0, 100.0, 80.0);
        assert!(rows.iter().all(|r| r.len() == 1), "{rows:?}");
        assert!(justify(&[1.0, 1.0], 50.0, 100.0, -3.0).iter().flatten().all(|t| t.1[0] > 0.0), "a negative gap is none");
    }

    fn view(t: Theme<'static>) -> El {
        ImageGallery::new("g")
            .width(240.0)
            .row_height(100.0)
            .name("Shots")
            .image("a", 1.0, el().fill(t.p.accent))
            .alt("Alpha")
            .image("b", 2.0, el().fill(t.p.success))
            .alt("Beta")
            .image("c", 1.0, el().fill(t.p.danger))
            .on_open(|s: &mut crate::elements::testing::Mounted, i| s.log.push(["open-0", "open-1", "open-2"][i]))
            .build(t)
    }

    #[test]
    fn content_image_gallery_thumbnails_are_buttons_named_by_alt_in_justified_rows() {
        for t in both() {
            let rt = mount(t, view);
            let a = info(&rt, "g-a");
            assert_eq!((a.role, a.label.as_deref(), a.focusable), ("button", Some("Alpha"), true));
            assert_eq!(info(&rt, "g-c").label.as_deref(), Some("c"), "without alt, its id names it");
            assert_eq!(a11y(&rt, "g").map(|n| n["role"].clone()), Some("group".into()));
            assert!(a11y(&rt, "g-a-image").is_none(), "the picture is not read twice");
            // a and b share a row (3 at 100 and a gap is 304 of 240, so they shrink to 78.7); c follows, ragged.
            let (b, c) = (info(&rt, "g-b"), info(&rt, "g-c"));
            assert!(close(b.rect[2] / b.rect[3], 2.0) && close(a.rect[2] / a.rect[3], 1.0));
            assert_eq!(a.rect[1], b.rect[1], "one row");
            assert!(close(a.rect[2] + GAP + b.rect[2], 240.0), "it fills the width");
            assert!(c.rect[1] > a.rect[1], "c follows");
            assert_eq!(a.radius, RADIUS.lg);
            assert_eq!(info(&rt, "g").rect[2], 240.0);
        }
    }

    #[test]
    fn content_image_gallery_a_press_and_enter_open_that_image() {
        let mut rt = mount(both()[0], view);
        click(&mut rt, "g-b");
        assert_eq!(rt.state.log, ["open-1"]);
        rt.update(|s, _| s.log.clear());
        // Tab to the first thumbnail and press Enter.
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(0.0);
        assert!(info(&rt, "g-a").focused || info(&rt, "g-b").focused || info(&rt, "g-c").focused, "Tab lands on a thumbnail");
        rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
        rt.frame(0.0);
        assert_eq!(rt.state.log.len(), 1, "Enter on the focused thumbnail opens it: {:?}", rt.state.log);
    }

    #[test]
    fn content_image_gallery_hover_lights_the_fill_over_the_picture() {
        let mut rt = mount(both()[1], view);
        let r = info(&rt, "g-a").rect;
        assert_eq!(info(&rt, "g-a-shade").hover, 0.0);
        rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.frame(0.0);
        assert!(info(&rt, "g-a-shade").hover > 0.0, "the pointer lights it");
    }
}
