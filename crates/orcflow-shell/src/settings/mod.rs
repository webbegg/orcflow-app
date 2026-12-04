//! The settings screen: a full page in the main panel (`mod+,` toggles it, Escape leaves it),
//! a rail of pages, and rows whose controls change [`crate::App::settings`] live.
//!
//! A key-only overlay in the kernel's stack, so Escape closes whatever is on top first (the
//! command palette, an open select) and the screen after. The rail's search ([`search`]) finds
//! pages and rows; Escape clears it before it leaves.

mod apply;
mod notifications;
mod pages;
pub mod search;
pub mod shortcuts;
mod view;
pub mod widgets;

use orcflow_i18n::key;
use orcflow_kernel::{CommandEntry, Feature, KernelBuilder, OverlayEntry, OverlayEvent, OverlayKind, OverlayRegistration, Slot};
use rune::{TextEdit, Tx};

use crate::App;
use crate::tick::stage;

pub use apply::{Applied, dark, sync_theme};
pub use view::screen;

pub const ID: &str = "settings";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Appearance,
    Notifications,
    Shortcuts,
    Plugins,
    About,
    /// A page a plugin added: `<plugin>.<page>`.
    Plugin(&'static str),
    /// A page the app added ([`AppDef::settings_pages`](crate::AppDef::settings_pages)), by id.
    App(&'static str),
}

impl Page {
    pub const ALL: [Page; 6] = [Page::General, Page::Appearance, Page::Notifications, Page::Shortcuts, Page::Plugins, Page::About];

    pub fn id(self) -> &'static str {
        match self {
            Page::General => "general",
            Page::Appearance => "appearance",
            Page::Notifications => "notifications",
            Page::Shortcuts => "shortcuts",
            Page::Plugins => "plugins",
            Page::About => "about",
            Page::Plugin(id) | Page::App(id) => id,
        }
    }
}

/// `s`'s pages in the rail's order: the shell's, the app's own before About.
pub fn pages(s: &App) -> Vec<Page> {
    let (about, shells) = Page::ALL.split_last().unwrap_or((&Page::About, &[]));
    let apps = s.def.settings_pages.iter().map(|p| Page::App(p.id));
    shells.iter().copied().chain(apps).chain([*about]).collect()
}

/// The screen's window-local state; nothing here is saved.
#[derive(Default)]
pub struct Screen {
    pub open: bool,
    pub page: Page,
    /// The key of the select whose list is open.
    pub select: Option<&'static str>,
    pub ui_font: TextEdit,
    pub code_font: TextEdit,
    pub capture: shortcuts::Capture,
    pub find: search::Find,
}

pub static SCREEN: Slot<Screen> = Slot::new();

pub fn state(s: &App) -> &Screen {
    s.kernel.slots.get(&SCREEN)
}

pub fn state_mut(s: &mut App) -> &mut Screen {
    s.kernel.slots.get_mut(&SCREEN)
}

pub fn is_open(s: &App) -> bool {
    state(s).open
}

/// Opens the screen on General, its font fields filled from the settings.
pub fn open(s: &mut App) {
    let (ui, code) = (s.settings.ui_font.clone(), s.settings.code_font.clone());
    *state_mut(s) = Screen { open: true, ui_font: TextEdit::new(ui), code_font: TextEdit::new(code), ..Screen::default() };
    s.kernel.step_overlay(OverlayEvent::Push(OverlayEntry::new(ID, OverlayKind::Inline)));
}

pub fn close(s: &mut App) {
    let st = state_mut(s);
    st.open = false;
    st.select = None;
    st.capture = shortcuts::Capture::Idle;
    s.kernel.step_overlay(OverlayEvent::Close(ID));
}

pub fn toggle(s: &mut App, tx: &mut Tx) {
    if is_open(s) {
        close(s);
        tx.blur();
    } else {
        open(s);
    }
}

pub fn show_page(s: &mut App, page: Page) {
    let st = state_mut(s);
    st.page = page;
    st.select = None;
    st.capture = shortcuts::Capture::Idle;
    search::leave(s);
}

pub struct Settings;

impl Feature<App> for Settings {
    fn id(&self) -> &'static str {
        "settings"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&SCREEN)
            .register_overlay(
                OverlayRegistration::new(ID)
                    .with_key_in(crate::kernel::band::DIALOGS, shortcuts::key)
                    .with_dismiss(|s: &mut App, _: &mut Tx| close(s)),
            );
        b.schedule(stage::DERIVE, "settings.fonts", apply::fonts_from_fields);
        b.schedule(stage::REACT, "settings.apply", apply::apply);
        b.schedule(stage::REACT, "settings.search", search::poll);
        b.add_command(CommandEntry::from_key("settings.open", key!("command.settings.open"), 0, toggle).keybind("mod+comma, leader comma"));
        b.add_command(
            CommandEntry::from_key("settings.search", key!("command.settings.search"), 1, search::focus).keybind("mod+f").when(is_open),
        );
    }
}

#[cfg(test)]
mod app_pages_tests;
#[cfg(test)]
mod search_tests;
#[cfg(test)]
mod shortcuts_tests;
#[cfg(test)]
mod tests;
