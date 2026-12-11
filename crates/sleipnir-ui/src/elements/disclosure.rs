//! Disclosure: the triangle that says a fold is open or shut ([`DisclosureArrow`], opencode's
//! `Collapsible.Arrow`) and the one-line control that opens and closes a fold ([`DisclosureLink`],
//! hex's `disclosure_link`: "Advanced ▸").
//!
//! The arrow is one filled triangle, pointing down when open and along the line when shut: right
//! in a left-to-right window, left in a right-to-left one. It is drawn down and turned a quarter,
//! so opening and closing spring on [`motion::CONTROL`] instead of swapping glyphs.

use std::f32::consts::FRAC_PI_2;

use rune::{Color, El, Tx, icon, row, text};
use rune_kit::Acts;

use crate::focus::FocusExt;
use crate::foundations::{RADIUS, SPACE, TextRole, Theme, motion};
use crate::icons;

/// The arrow's default size: opencode's 16 pt glyph (a 5 × 6 triangle).
pub const ARROW: f32 = 16.0;
/// A link's height.
pub const LINK_H: f32 = 18.0;
/// The arrow of a link, smaller than the default so it sits beside a 13 pt label.
const LINK_ARROW: f32 = 14.0;
/// A link's sides.
const LINK_PX: f32 = 6.0;
/// A link's label to its arrow.
const LINK_GAP: f32 = SPACE.xxs;
/// A link's label line.
const LINK_LINE: f32 = 16.0;

/// How far the arrow is turned, clockwise in radians: the glyph is drawn pointing down, so
/// open is upright and shut is a quarter turn toward the line's direction (`rtl`: toward the
/// left, a clockwise quarter; otherwise toward the right, an anticlockwise one).
pub fn turn(open: bool, rtl: bool) -> f32 {
    match (open, rtl) {
        (true, _) => 0.0,
        (false, false) => -FRAC_PI_2,
        (false, true) => FRAC_PI_2,
    }
}

fn is_rtl() -> bool {
    sleipnir_i18n::direction() == sleipnir_i18n::Direction::Rtl
}

/// `DisclosureArrow::new(open).build(t)`: the filled triangle, down while `open`, in the
/// muted ink unless [`color`](Self::color) says otherwise. Decorative: the control it sits in
/// reports the state.
pub struct DisclosureArrow {
    open: bool,
    size: f32,
    color: Option<Color>,
}

impl DisclosureArrow {
    pub fn new(open: bool) -> Self {
        Self { open, size: ARROW, color: None }
    }

    /// The glyph's size in points (16 unless set).
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }

    pub fn build(self, t: Theme) -> El {
        icon(&icons::FILL_TRIANGLE_DOWN, self.size)
            .color(self.color.unwrap_or(t.muted()))
            .icon_rotation(turn(self.open, is_rtl()))
            .motion(motion::CONTROL)
            .a11y_hidden()
    }
}

/// `DisclosureLink::new("Advanced").open(open).on_toggle(..).build(t)`: a muted 13 pt label and
/// the arrow on an 18 pt line that fills on hover. A `button` that reads as expanded or
/// collapsed.
pub struct DisclosureLink {
    label: String,
    open: bool,
    acts: Acts,
}

impl DisclosureLink {
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), open: false, acts: Acts::new() }
    }

    /// Whether the fold it controls is open.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// What pressing it does (open or close the fold), over the app's state `S`.
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let e = row()
            .role("button")
            .label(self.label.clone())
            .expanded(self.open)
            .h(LINK_H)
            .px(LINK_PX)
            .gap(LINK_GAP)
            .center_y()
            .self_start()
            .radius(RADIUS.md)
            .focusable(true)
            .focus_default(t.p)
            .child(text(self.label).key("title").font(t.font(TextRole::Row).lh(LINK_LINE)).color(t.muted()).a11y_hidden())
            .child(DisclosureArrow::new(self.open).size(LINK_ARROW).color(c.icon_weaker).build(t).key("arrow"));
        self.acts.apply(t.k.interactive_with(e, c.hover, c.pressed), true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{both, info, inside, mount};

    fn view(t: Theme<'static>) -> El {
        rune::col()
            .gap(SPACE.sm)
            .child(DisclosureArrow::new(false).build(t).key("shut"))
            .child(DisclosureArrow::new(true).build(t).key("open"))
            .child(DisclosureLink::new("Advanced").build(t).key("link-shut"))
            .child(DisclosureLink::new("Advanced").open(true).build(t).key("link-open"))
    }

    #[test]
    fn elements_disclosure_arrow_points_down_when_open_and_along_the_line_when_shut() {
        assert_eq!(turn(true, false), 0.0);
        assert_eq!(turn(true, true), 0.0);
        // Anticlockwise a quarter turns the down arrow to the right; clockwise, to the left.
        assert_eq!(turn(false, false), -FRAC_PI_2);
        assert_eq!(turn(false, true), FRAC_PI_2);
    }

    #[test]
    fn elements_disclosure_arrow_is_decorative_and_sized() {
        for t in both() {
            let rt = mount(t, view);
            for key in ["shut", "open"] {
                let a = info(&rt, key);
                assert_eq!((a.rect[2], a.rect[3]), (ARROW, ARROW), "{key}");
            }
        }
    }

    #[test]
    fn elements_disclosure_link_reports_open_or_shut() {
        for t in both() {
            let rt = mount(t, view);
            for (key, open) in [("link-shut", false), ("link-open", true)] {
                let l = info(&rt, key);
                assert_eq!((l.role, l.label.as_deref(), l.expanded), ("button", Some("Advanced"), Some(open)), "{key}");
                assert_eq!(l.rect[3], LINK_H);
                assert!(l.focusable);
                assert_eq!(inside(&rt, key, "title").text_color, Some(t.muted()));
                assert_eq!(inside(&rt, key, "arrow").rect[3], LINK_ARROW);
            }
        }
    }
}
