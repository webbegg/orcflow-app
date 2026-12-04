//! What an app built on the shell says about itself, once: [`AppDef`].

use orcflow_kernel::Feature;
use orcflow_plugin::Plugin;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::{App, Config};

/// A named starting state for `--snap out.png --scene NAME`.
pub type Scene = (&'static str, fn(&mut App));

/// An app built on the shell: its window and what it brings. Apps declare one as a
/// `pub static` and hand it to [`run`](crate::run).
pub struct AppDef {
    /// What the app mounts: its `orcflow.json`, next to its `Cargo.toml`,
    /// `Config::new(include_str!("../orcflow.json"))`.
    pub config: Config,
    /// Names the app's folders (its settings in `<config>/<id>/settings.json`), its log lines and
    /// its threads: lowercase, no spaces.
    pub id: &'static str,
    /// What the app is called wherever the shell names it (sidebar, About, messages), and its
    /// version, shown in About.
    pub name: &'static str,
    pub version: &'static str,
    /// The window's title.
    pub title: &'static str,
    /// The window's size at launch, and the smallest it may shrink to, in points.
    pub window_size: (f32, f32),
    pub min_size: (f32, f32),
    /// Starting states for `--snap` (`--scene NAME`).
    pub scenes: &'static [Scene],
    /// The plugins built into the app, below the ones the user installs.
    pub bundled: fn() -> Vec<Plugin>,
    /// The app's own features (commands, slots, overlays, tick hooks), registered after the
    /// shell's, in this order.
    pub features: &'static [&'static (dyn Feature<App> + Sync)],
    /// The app's main views, listed in the sidebar in this order; the first is open at launch.
    /// None leaves the panel empty.
    pub views: &'static [View],
    /// The app's own Settings pages, in the rail after the shell's and before About.
    pub settings_pages: &'static [SettingsPage],
    /// Hands the app's own string catalog the language the Language setting chose (an id from
    /// the shell's catalog), each time it is applied; returns whether the app's language changed,
    /// so cached text redraws. A catalog without that language falls back to its source one.
    pub set_locale: Option<fn(&str) -> bool>,
    /// The menu-bar icon of the config's `tray`: a PNG (`include_bytes!`).
    pub tray_icon: Option<&'static [u8]>,
}

/// A Settings page of the app. Draw its rows with [`settings::widgets`](crate::settings::widgets)
/// (`page`, `section`, `setting`, …): `setting(p, key, …)` keys a row `setting-<key>`, which is
/// what a search result for one of `rows` reveals. Sections plugins add go only on the shell's
/// own pages, not on these.
pub struct SettingsPage {
    /// Names the page (`settings-nav-<id>`); its rows' search and palette ids are
    /// `setting:<id>:<key>`.
    pub id: &'static str,
    pub title: fn() -> &'static str,
    /// The rows settings search and the palette find, by their title, description and keywords.
    pub rows: &'static [SearchRow],
    /// Draws it; open selects' lists go into the last argument.
    pub render: fn(&App, &Pal, &mut Vec<El>) -> El,
}

/// A row of an app's settings page, as search finds it.
pub struct SearchRow {
    /// The row's key: drawn as `setting(p, key, …)`.
    pub key: &'static str,
    pub title: fn() -> &'static str,
    pub description: fn() -> &'static str,
    /// More words that find it, space-separated.
    pub keywords: &'static str,
}

impl AppDef {
    /// Stops the app when two views, or two Settings pages (the shell's among them), share an id:
    /// their rows, keys and search results would clash without a word.
    pub(crate) fn check(&self) {
        self.config.get();
        let mut views = Vec::new();
        for v in self.views {
            assert!(!views.contains(&v.id), "view id {:?} is taken: give {}'s view another", v.id, self.name);
            views.push(v.id);
        }
        let mut pages: Vec<&str> = crate::settings::Page::ALL.iter().map(|p| p.id()).collect();
        for p in self.settings_pages {
            assert!(!pages.contains(&p.id), "settings page id {:?} is taken: give {}'s page another", p.id, self.name);
            pages.push(p.id);
        }
    }
}

/// A main view of the app: what fills the panel while it is open (settings aside).
pub struct View {
    /// Names it for [`views::open`](crate::views::open) and keys its sidebar row
    /// (`sidebar-view-<id>`).
    pub id: &'static str,
    /// Its name in the sidebar.
    pub title: fn() -> &'static str,
    /// Draws it; open selects' lists go into the last argument, as settings pages do.
    pub render: fn(&App, &Pal, &mut Cx<App>, &mut Vec<El>) -> El,
}
