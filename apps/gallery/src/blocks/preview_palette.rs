//! Preview palette. (Stub: the page is written in its own task.)

use orcflow_kernel::{Feature, KernelBuilder, Slot};
use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

/// The page's state.
#[derive(Default)]
pub struct PreviewPaletteState;

pub static PREVIEW_PALETTE: Slot<PreviewPaletteState> = Slot::new();

/// The page's feature: its state's slot.
pub struct PreviewPaletteDemo;

impl Feature<App> for PreviewPaletteDemo {
    fn id(&self) -> &'static str {
        "gallery.preview-palette"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&PREVIEW_PALETTE);
    }
}

/// Opens the palette (its scene does).
pub fn open_palette(s: &mut App) {
    let _ = s.kernel.slots.get_mut(&PREVIEW_PALETTE);
}

pub fn page_view(_s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(t, "preview-palette", "Preview palette", "A picker whose rows sit beside a preview of the highlighted one.", vec![])
}
