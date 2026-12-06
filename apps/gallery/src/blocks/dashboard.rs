//! Dashboard. (Stub: the page is written in its own task.)

use orcflow_kernel::{Feature, KernelBuilder, Slot};
use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

/// The page's state.
#[derive(Default)]
pub struct DashboardState;

pub static DASHBOARD: Slot<DashboardState> = Slot::new();

/// The page's feature: its state's slot.
pub struct Dashboard;

impl Feature<App> for Dashboard {
    fn id(&self) -> &'static str {
        "gallery.dashboard"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&DASHBOARD);
    }
}

pub fn page_view(_s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(t, "dashboard", "Dashboard", "A dashboard app's window: its sidebar, titlebar and home page of stats and panels.", vec![])
}
