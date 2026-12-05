//! Corner radii, and the concentric rule that nests them.
//!
//! A shape inside a rounded one, closer to its corner than that corner's radius, rounds by
//! what is left: `inner = outer - inset`, the inset equal on both axes. Further in than the
//! radius (`inset >= outer`) it is free and takes its own token. The pairs the library uses
//! are checked below at compile time, so a token change that breaks one fails the build.

/// The radius scale, in points. `xs`…`xl` are rune-kit's own (`Kit::radius`); `capsule` is a
/// floating shell's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    /// 2: a badge, a tone tag, a keycap.
    pub xs: f32,
    /// 4: a sidebar item, a small button, a value button.
    pub sm: f32,
    /// 6: a push button, a select, a field, a list row's fill.
    pub md: f32,
    /// 8: a card, a detail card, a menu.
    pub lg: f32,
    /// 10: a window's content panel, a modal, a picker, the composer.
    pub xl: f32,
    /// 14: a floating capsule (island, banner, panel): it changes size, never its corners.
    pub capsule: f32,
}

pub const RADIUS: Radii = Radii { xs: 2.0, sm: 4.0, md: 6.0, lg: 8.0, xl: 10.0, capsule: 14.0 };

/// The radius of a shape `inset` in from a corner of radius `outer`; `None` when it sits
/// further in than the curve, where it takes its own token.
pub const fn concentric(outer: f32, inset: f32) -> Option<f32> {
    if inset >= outer { None } else { Some(outer - inset) }
}

/// [`concentric`] for a pair that must nest: the inner radius, or 0 when it is free (only the
/// compile-time checks below should call it with such a pair, and they would fail).
pub const fn inner(outer: f32, inset: f32) -> f32 {
    match concentric(outer, inset) {
        Some(r) => r,
        None => 0.0,
    }
}

/// How far in a capsule's chips and its rows and buttons sit, so each lands on a scale radius.
pub const CAPSULE_CHIP_INSET: f32 = 4.0;
pub const CAPSULE_ROW_INSET: f32 = 6.0;

const _: () = assert!(inner(RADIUS.capsule, CAPSULE_CHIP_INSET) == RADIUS.xl);
const _: () = assert!(inner(RADIUS.capsule, CAPSULE_ROW_INSET) == RADIUS.lg);
