//! IconTile: an icon on a small neutral tile with a hairline edge (hex's `icons::tile`). It
//! leads an empty state, a feature card or a what's-new row. Decorative: the words beside it
//! say what it means, so it is hidden from assistive technology.

use rune::{El, Icon, el, icon};

use crate::foundations::{RADIUS, Theme, Tone};

/// A tile's sides, in points.
pub const TILE_SM: f32 = 28.0;
pub const TILE_MD: f32 = 40.0;
pub const TILE_LG: f32 = 56.0;
/// A tile bigger than this has a card's corners ([`RADIUS`]`.lg`); this size and smaller, a
/// control's (`md`). The icon is far inside the corner, so only the tile's own radius matters.
pub const LARGE_ABOVE: f32 = 40.0;
/// The glyph's side as a share of the tile's, rounded to a whole point.
const GLYPH_SHARE: f32 = 0.5;

/// The corners of a tile `size` points on a side.
pub fn tile_radius(size: f32) -> f32 {
    if size > LARGE_ABOVE { RADIUS.lg } else { RADIUS.md }
}

/// `IconTile::new(&icons::CUBE).size(TILE_LG).tone(Tone::Accent).build(t)`: the icon at half
/// the tile's side, on `layer_02` with a hairline, or on a tone's soft fill, edge and icon ink.
pub struct IconTile {
    icon: &'static Icon,
    size: f32,
    tone: Option<Tone>,
}

impl IconTile {
    pub fn new(i: &'static Icon) -> Self {
        Self { icon: i, size: TILE_MD, tone: None }
    }

    /// The tile's side in points (default [`TILE_MD`]; use [`TILE_SM`] or [`TILE_LG`]).
    pub fn size(mut self, side: f32) -> Self {
        self.size = if side.is_finite() { side.max(0.0) } else { TILE_MD };
        self
    }

    /// Tint the tile with a tone (a warning, a success) instead of the neutral layer.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let (fill, edge, ink) = match self.tone {
            Some(tone) => {
                let ink = t.tone(tone);
                (ink.bg, ink.border, ink.icon)
            }
            None => (c.layer_02, t.border_muted(), c.icon_base),
        };
        el().size(self.size, self.size)
            .center()
            .radius(tile_radius(self.size))
            .fill(fill)
            .border(t.hair, edge)
            .a11y_hidden()
            .child(icon(self.icon, (self.size * GLYPH_SHARE).round()).key("glyph").color(ink))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{both, info, inside, mount};
    use crate::icons;

    #[test]
    fn elements_icon_tile_rounds_by_size_and_sits_on_layer_02() {
        fn view(t: Theme<'static>) -> El {
            rune::row()
                .child(IconTile::new(&icons::CUBE).size(TILE_SM).build(t).key("sm"))
                .child(IconTile::new(&icons::CUBE).build(t).key("md"))
                .child(IconTile::new(&icons::CUBE).size(TILE_LG).build(t).key("lg"))
        }
        for t in both() {
            let rt = mount(t, view);
            for (key, side, radius) in [("sm", TILE_SM, RADIUS.md), ("md", TILE_MD, RADIUS.md), ("lg", TILE_LG, RADIUS.lg)] {
                let tile = info(&rt, key);
                assert_eq!((tile.rect[2], tile.rect[3], tile.radius), (side, side, radius), "{key}");
                assert_eq!((tile.fill, tile.border_color), (t.k.c.layer_02, Some(t.border_muted())), "{key}");
                assert_eq!(inside(&rt, key, "glyph").rect[2], (side * GLYPH_SHARE).round(), "{key}");
            }
        }
    }

    #[test]
    fn elements_icon_tile_takes_a_tones_fill_and_icon_ink() {
        fn view(t: Theme<'static>) -> El {
            IconTile::new(&icons::FOLDER).tone(Tone::Warning).build(t).key("tile")
        }
        for t in both() {
            let rt = mount(t, view);
            let (tile, ink) = (info(&rt, "tile"), t.tone(Tone::Warning));
            assert_eq!((tile.fill, tile.border_color), (ink.bg, Some(ink.border)));
            assert_eq!(inside(&rt, "tile", "glyph").rect[2], (TILE_MD * GLYPH_SHARE).round());
        }
    }
}
