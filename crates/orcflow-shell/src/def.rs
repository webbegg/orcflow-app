//! What an app built on the shell says about itself, once: [`AppDef`].

use orcflow_kernel::Feature;
use orcflow_plugin::Plugin;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::App;

/// A named starting state for `--snap out.png --scene NAME`.
pub type Scene = (&'static str, fn(&mut App));

/// An app built on the shell: its window and what it brings. Apps declare one as a
/// `pub static` and hand it to [`run`](crate::run).
pub struct AppDef {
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
