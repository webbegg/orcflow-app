//! The library's foundations: the one [`Theme`] handle every component paints with, and the
//! tokens behind it.
//!
//! - [`space`]: the 4 pt spacing scale, the page rails and the per-[`Density`] metrics;
//! - [`radius`]: corner radii and the concentric rule (`inner = outer - inset`);
//! - [`text`]: six sizes of type, named by role ([`TextRole`]);
//! - [`elevation`]: flat, raised, floating and overlay surfaces;
//! - [`tone`]: the neutral, accent and status colours of badges, dots and banners;
//! - [`motion`]: named curves and springs.
//!
//! Components never name a colour, size or duration of their own: they read it from the
//! [`Theme`] (colours, type) or from a token here (sizes, motion). A number a component needs
//! and this module lacks becomes a new token with a name. The rules are in
//! `docs/ui-library.md`.

pub mod elevation;
pub mod motion;
pub mod radius;
pub mod space;
pub mod text;
pub mod tone;

#[cfg(test)]
mod tests;

use rune::{Color, Cx};
use rune_kit::Kit;

pub use elevation::Elevation;
pub use radius::RADIUS;
pub use space::{Density, METRICS, Metrics, SPACE};
pub use text::TextRole;
pub use tone::{Tone, ToneInk};

use crate::palette::{Pal, kit};

/// Everything a component needs to paint itself: the app's palette, the rune-kit [`Kit`] that
/// follows it (pass `t.k` to a kit component's `.build`), one device pixel in points for
/// hairlines, and the density its rows take.
///
/// Built once per view and passed by value: `Theme::of(p, cx)`.
#[derive(Clone, Copy)]
pub struct Theme<'a> {
    pub p: &'a Pal,
    pub k: &'static Kit,
    /// One device pixel, in points: the width of a hairline rule or ring.
    pub hair: f32,
    pub density: Density,
}

impl<'a> Theme<'a> {
    /// The theme for `p` at `scale` device pixels per point, comfortable.
    pub fn new(p: &'a Pal, scale: f32) -> Self {
        let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
        Self { p, k: kit(p), hair: 1.0 / scale, density: Density::Comfortable }
    }

    /// The theme for `p` at the scale of the window `cx` builds.
    pub fn of<S>(p: &'a Pal, cx: &Cx<S>) -> Self {
        Self::new(p, cx.env().scale)
    }

    /// The same theme at density `d`: what a compact list or menu builds its rows with.
    pub fn density(self, d: Density) -> Self {
        Self { density: d, ..self }
    }

    /// The metrics of this theme's density.
    pub fn metrics(self) -> Metrics {
        self.density.metrics()
    }

    pub fn dark(self) -> bool {
        self.p.dark
    }

    // --- colour shorthands: the inks most views need ---

    /// Body text.
    pub fn text(self) -> Color {
        self.k.c.text_base
    }
    /// Secondary text: descriptions, labels, values at rest.
    pub fn muted(self) -> Color {
        self.k.c.text_muted
    }
    /// Tertiary text: times, counts, placeholders.
    pub fn faint(self) -> Color {
        self.k.c.text_faint
    }
    /// Links and the one accent a screen has.
    pub fn accent(self) -> Color {
        self.k.c.text_accent
    }
    /// The hairline border of cards and fields.
    pub fn border(self) -> Color {
        self.k.c.border_base
    }
    /// A quieter border: rules between rows.
    pub fn border_muted(self) -> Color {
        self.k.c.border_muted
    }
}
