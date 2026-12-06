//! Settings page. (Stub: the page is written in its own task.)

use orcflow_kernel::{Feature, KernelBuilder, Slot};
use orcflow_shell::App;
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::page::page;

/// The page's state.
#[derive(Default)]
pub struct SettingsPageState;

pub static SETTINGS_PAGE: Slot<SettingsPageState> = Slot::new();

/// The page's feature: its state's slot.
pub struct SettingsPageDemo;

impl Feature<App> for SettingsPageDemo {
    fn id(&self) -> &'static str {
        "gallery.settings-page"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&SETTINGS_PAGE);
    }
}

pub fn page_view(_s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    page(t, "settings-page", "Settings page", "An app's settings: the rail of pages and its search beside the current page.", vec![])
}
