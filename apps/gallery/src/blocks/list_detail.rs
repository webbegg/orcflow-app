//! List & detail. (Stub: the page is written in its own task.)

use orcflow_kernel::{Feature, KernelBuilder, Slot};
use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

/// The page's state.
#[derive(Default)]
pub struct ListDetailState;

pub static LIST_DETAIL: Slot<ListDetailState> = Slot::new();

/// The page's feature: its state's slot.
pub struct ListDetail;

impl Feature<App> for ListDetail {
    fn id(&self) -> &'static str {
        "gallery.list-detail"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&LIST_DETAIL);
    }
}

pub fn page_view(_s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(t, "list-detail", "List & detail", "A list grouped by day, searchable, beside the detail of what it selects.", vec![])
}
