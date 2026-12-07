//! DockFrame: the box a dock's face sits in when it takes the composer's place.
//!
//! A question or a permission request replaces the composer while it waits (the app draws the
//! one or the other). Its frame is the composer's own: the same inset from the sides and the
//! bottom ([`DOCK_INSET`]), the same raised box with the composer's radius and fill, so the swap
//! reads as the composer's face changing, not a new panel. It arrives by
//! [`presence::soft`](orcflow_ui::motion::presence::soft) (a slight scale and a fade; a
//! crossfade in place under Reduce Motion), and the app keeps the composer's text, so swapping
//! back loses nothing.
//!
//! ```ignore
//! DockFrame::new("ask", "Permission required").child(face).build(t)
//! ```
//!
//! - **Accessibility**: the box is a `dialog` named by the title the face shows; the face's
//!   own controls are what take focus.
//! - **Height**: at most [`DOCK_MAX_H`]; a face taller than that scrolls its own body.
//!
//! Keyed `<key>` (the dock) and `<key>-box`.

use orcflow_ui::foundations::{Elevation, RADIUS, Theme};
use orcflow_ui::motion::presence;
use rune::{El, col};

use crate::composer::DOCK_INSET;

/// The tallest a dock's box grows, its face included.
pub const DOCK_MAX_H: f32 = 420.0;

/// `DockFrame::new(key, title).child(face).build(t)`.
pub struct DockFrame {
    key: String,
    title: String,
    face: Vec<El>,
}

impl DockFrame {
    /// A frame keyed `key`, named `title` for assistive technology.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), face: Vec::new() }
    }

    /// One more part of the face, under the ones before it.
    pub fn child(mut self, el: El) -> Self {
        self.face.push(el);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let fill = if t.dark() { c.layer_01 } else { c.bg_base };
        // The clip sits inside the raised box, so it never cuts the box's own shadow.
        let face = col().w_full().max_h(DOCK_MAX_H).clip_rounded(RADIUS.xl).children(self.face);
        let boxed = col().key(format!("{}-box", self.key)).role("dialog").label(self.title).w_full().radius(RADIUS.xl).fill(fill).child(face);
        let boxed = t.elevate(boxed, Elevation::Raised);
        col().key(self.key).w_full().px(DOCK_INSET).pb(DOCK_INSET).transition(presence::soft()).child(boxed)
    }
}

#[cfg(test)]
mod tests {
    use orcflow_ui::elements::testing::{a11y, both, info, mount};
    use rune::{El, el};

    use super::*;

    /// Taller than the cap, so the frame has to hold it.
    const FACE_H: f32 = DOCK_MAX_H * 2.0;

    fn view(t: Theme<'static>) -> El {
        DockFrame::new("ask", "Permission required").child(el().key("face").h(FACE_H).w_full()).build(t)
    }

    #[test]
    fn chat_dock_frame_is_a_dialog_named_by_its_title_inset_like_the_composer_and_capped() {
        for t in both() {
            let rt = mount(t, view);
            let node = a11y(&rt, "ask-box").unwrap_or_default();
            assert_eq!((node["role"].as_str(), node["name"].as_str()), (Some("dialog"), Some("Permission required")), "{node}");
            let (dock, boxed) = (info(&rt, "ask").rect, info(&rt, "ask-box").rect);
            assert_eq!(boxed[0] - dock[0], DOCK_INSET);
            assert_eq!(dock[0] + dock[2] - (boxed[0] + boxed[2]), DOCK_INSET);
            assert!(boxed[3] <= DOCK_MAX_H, "{boxed:?}");
        }
    }
}
