//! What a timeline puts around its rows, shared by [`Timeline`](super::Timeline) and
//! [`VirtualTimeline`](super::VirtualTimeline): the viewport (its fades, `scroll_anchor`, its
//! region name, `stick_bottom` while following, the end and far reports), the column held to
//! [`READING_W`], the empty slot and the element over the bottom edge.

use std::rc::Rc;

use rune::{El, ScrollFade, col};
use sleipnir_ui::foundations::{SPACE, Theme};
use sleipnir_ui::scroller::{Bar, scroller};

use super::follow::Event;
use super::scroll::{FAR_MIN, OVER_LIFT, scroll_key};
use crate::READING_W;

/// Room beside the rows when the window is narrower than [`READING_W`], and above and below.
pub(super) const SIDE: f32 = SPACE.lg;
pub(super) const PAD_Y: f32 = SPACE.lg;
/// How far an edge fades into rows running on past it.
const FADE: f32 = SPACE.lg;

type Watch = Box<dyn FnOnce(El) -> El>;

/// The setters both builders share, and the build around their rows.
pub(super) struct Frame {
    pub(super) key: String,
    pub(super) following: bool,
    pub(super) label: Option<String>,
    pub(super) empty: Option<El>,
    pub(super) over: Option<El>,
    watch: Option<Watch>,
}

impl Frame {
    pub(super) fn new(key: String) -> Self {
        Self { key, following: true, label: None, empty: None, over: None, watch: None }
    }

    pub(super) fn on_event<S: 'static>(&mut self, f: impl Fn(&mut S, Event) + 'static) {
        let f = Rc::new(f);
        let at_end = f.clone();
        self.watch = Some(Box::new(move |viewport| {
            viewport
                .on_at_bottom(move |s: &mut S, at| at_end(s, Event::AtEnd(at)))
                .on_far_from_bottom(FAR_MIN, move |s: &mut S, far| f(s, Event::Far(far)))
        }));
    }

    /// The column the rows stack in, keyed `<key>-rows`.
    pub(super) fn rows(&self) -> El {
        col().key(format!("{}-rows", self.key)).w_full().max_w(READING_W).px(SIDE).py(PAD_Y)
    }

    /// The timeline around `rows` (from [`Frame::rows`]), or its empty slot when `empty` and
    /// it has one.
    pub(super) fn build(self, t: Theme, rows: El, empty: bool) -> El {
        let key = self.key;
        let body = match (empty, self.empty) {
            (true, Some(slot)) => col().key(format!("{key}-empty")).grow(1.0).shrink().w_full().center().child(slot),
            _ => {
                let mut viewport =
                    col().grow(1.0).shrink().w_full().items_center().scroll_fade(ScrollFade::strength(FADE)).scroll_margin(FADE).scroll_anchor();
                if let Some(label) = self.label {
                    viewport = viewport.role("region").label(label).focusable(true).tab_index(-1).no_focus_ring();
                }
                if let Some(watch) = self.watch {
                    viewport = watch(viewport);
                }
                let mut scroll = scroller(scroll_key(&key)).bar(Bar::ScrollView);
                if self.following {
                    scroll = scroll.stick_bottom();
                }
                scroll.build::<()>(t.p, viewport, rows)
            }
        };
        let over = self.over.map(|over| col().key(format!("{key}-over")).pin(Some(0.0), None, Some(0.0), Some(OVER_LIFT)).items_center().child(over));
        col().key(key).grow(1.0).shrink().w_full().child(body).children(over)
    }
}
