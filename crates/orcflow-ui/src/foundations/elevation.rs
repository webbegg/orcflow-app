//! How far a surface stands off what is under it. Four levels, each the theme's stack of
//! shadows (two drops, a hairline ring outside the box and, in dark, a lit top edge):
//!
//! - flat: rows, cards drawn on their section, the window's ground;
//! - raised: the window's content panel, a card that stands on the ground, a pressed-out button;
//! - floating: menus, popovers, toasts, tooltips, a sidebar peeking over the page;
//! - overlay: dialogs and sheets over a scrim.

use rune::El;

use super::Theme;
use crate::palette::Elevate;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Elevation {
    #[default]
    Flat,
    Raised,
    Floating,
    Overlay,
}

impl Elevation {
    pub const ALL: [Elevation; 4] = [Elevation::Flat, Elevation::Raised, Elevation::Floating, Elevation::Overlay];

    pub const fn name(self) -> &'static str {
        match self {
            Elevation::Flat => "Flat",
            Elevation::Raised => "Raised",
            Elevation::Floating => "Floating",
            Elevation::Overlay => "Overlay",
        }
    }
}

impl Theme<'_> {
    /// `el` lifted to `level`: its shadows, nothing else (its fill and radius are its own).
    pub fn elevate(self, el: El, level: Elevation) -> El {
        match level {
            Elevation::Flat => el,
            Elevation::Raised => el.elevate(self.p.raised),
            Elevation::Floating => el.elevate(self.p.floating),
            Elevation::Overlay => el.elevate(self.p.overlay),
        }
    }
}
