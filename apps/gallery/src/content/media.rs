//! Images.
//!
//! The page's state lives in a kernel slot ([`MEDIA`]) its [`Media`] feature registers.

use orcflow_kernel::{Feature, KernelBuilder, Slot};
use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

/// The page's state.
#[derive(Default)]
pub struct MediaState {}

pub static MEDIA: Slot<MediaState> = Slot::new();

/// The page's feature: its state's slot.
pub struct Media;

impl Feature<App> for Media {
    fn id(&self) -> &'static str {
        "gallery.media"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&MEDIA);
    }
}

/// Opens the lightbox on the first image (the `lightbox` scene).
pub fn open_lightbox(_s: &mut App) {}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(t, "media", "Images", "Images in rows that keep their shapes, and a lightbox that zooms and steps through them.", vec![])
}
