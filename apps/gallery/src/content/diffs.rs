//! Diffs.
//!
//! The page's state lives in a kernel slot ([`DIFFS`]) its [`Diffs`] feature registers.

use orcflow_kernel::{Feature, KernelBuilder, Slot};
use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

/// The page's state.
#[derive(Default)]
pub struct DiffsState {}

pub static DIFFS: Slot<DiffsState> = Slot::new();

/// The page's feature: its state's slot.
pub struct Diffs;

impl Feature<App> for Diffs {
    fn id(&self) -> &'static str {
        "gallery.diffs"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&DIFFS);
    }
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(t, "diffs", "Diffs", "What changed in a file: its header and line counts over the diff.", vec![])
}
