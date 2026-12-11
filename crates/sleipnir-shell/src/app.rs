//! The window's state: what the shell shows, plus the kernel's registries.

use std::path::{Path, PathBuf};

use rune::Tracked;
use sleipnir_kernel::Kernel;
use sleipnir_settings::{Settings, Store};

use crate::AppDef;
use crate::shell::sidebar::{Resize, SIDEBAR_W};

/// The settings file's name in an app's data dir.
const SETTINGS_FILE: &str = "settings.json";

/// The settings that shape the window before it opens (its titlebar, the settings window):
/// the user's from `data_dir`, or the defaults in a `headless` run or without a data dir.
pub fn launch_settings(data_dir: Option<&Path>, headless: bool) -> Settings {
    match data_dir {
        Some(dir) if !headless => Store::open(&dir.join(SETTINGS_FILE)).1,
        _ => Settings::default(),
    }
}

/// Zoom levels the zoom keys step through (Chromium's, from 50% to 200%).
pub const ZOOM_LEVELS: [f32; 11] = [0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];

/// The level after `zoom` in `dir`'s direction, from wherever it is; `dir` 0 resets to 100%.
pub fn step_zoom(zoom: f32, dir: i32) -> f32 {
    let last = ZOOM_LEVELS[ZOOM_LEVELS.len() - 1];
    match dir.signum() {
        0 => 1.0,
        1 => ZOOM_LEVELS.into_iter().find(|l| *l > zoom + 0.01).unwrap_or(last),
        _ => ZOOM_LEVELS.into_iter().rev().find(|l| *l < zoom - 0.01).unwrap_or(ZOOM_LEVELS[0]),
    }
}

/// The whole window's state. View-visible fields are `Tracked` so memoized regions re-render
/// only when what they read changes.
pub struct App {
    /// The app built on the shell.
    pub def: &'static AppDef,
    pub kernel: Kernel<App>,
    /// Preferences; change them with [`App::change_settings`] so they save.
    pub settings: Tracked<Settings>,
    /// Where `settings` save; in memory for tests and snapshots.
    pub store: Store,
    /// What of `settings` was last handed to Rune (scheme, fonts, language).
    pub applied: crate::settings::Applied,
    /// The open main view's id ([`crate::views`]); `None` while the app has none.
    pub view: Tracked<Option<&'static str>>,
    pub sidebar_open: Tracked<bool>,
    pub sidebar_w: Tracked<f32>,
    /// The view groups folded in the sidebar, by id ([`crate::ViewGroup`]); none at launch.
    pub sidebar_folded: Tracked<Vec<&'static str>>,
    /// The sidebar edge's drag gesture; not drawn, so not tracked.
    pub sidebar_drag: Resize,
    /// Seconds since start on the app's clock, as the last poll saw them ([`crate::tick`]).
    pub clock: f64,
    pub plugins: crate::plugins::Plugins,
    /// The menu-bar icon, once [`run`](crate::run) started it ([`crate::tray`]).
    pub tray: crate::tray::Status,
    /// The panel or taskbar the tray icon sits on, which colours it ([`crate::tray_icon`]).
    pub panel: crate::tray_icon::Panel,
    /// The settings window, while open ([`crate::windows`]).
    pub settings_window: Option<rune::WindowHandle>,
    /// Where each window was ([`crate::placement`]): in memory, or the data folder's.
    pub placements: crate::placement::Placements,
    /// The main window is open: shown at launch, or opened since and not closed.
    pub main_open: bool,
    /// A toast may also go to the system's notifications ([`crate::shell::toast::route`]): only
    /// an app [`run`](crate::run) with a window does; a headless run or a test never.
    pub system_notices: bool,
    /// The Dock icon as last set ([`crate::dock`]).
    pub dock: crate::dock::Dock,
    /// The running app, once [`run`](crate::run) runs it: what opens the main window and sets
    /// the Dock icon from the app's hooks. `None` in tests.
    pub handle: Option<rune::AppHandle<App>>,
    /// The layout of the window focused last, which shows the palette and the toasts: the main
    /// window's until a settings window of its own takes the focus.
    pub front: Tracked<crate::config::Layout>,
    /// Each window's offset onto the app's clock, [`clock`](App::clock).
    pub clocks: crate::tick::Clocks,
    /// "Launch at login" ([`crate::login`]): how it is asked, and what the system said.
    pub login: Tracked<crate::login::Login>,
}

/// The test app ([`TEST_DEF`](crate::testing::TEST_DEF)), in memory.
#[cfg(any(test, feature = "testing"))]
impl Default for App {
    fn default() -> Self {
        Self::new(&crate::testing::TEST_DEF)
    }
}

impl App {
    /// `def`'s app with default preferences, kept in memory.
    ///
    /// # Panics
    ///
    /// When `def` can't be mounted ([`AppDef::check`]) or its tray state checks a command its
    /// tray doesn't run ([`crate::tray::check_state`]).
    pub fn new(def: &'static AppDef) -> Self {
        def.check();
        let mut app = Self {
            def,
            kernel: crate::kernel::build(def),
            settings: Settings::default().into(),
            store: Store::memory(),
            applied: Default::default(),
            view: def.views.first().map(|v| v.id).into(),
            sidebar_open: true.into(),
            sidebar_w: SIDEBAR_W.into(),
            sidebar_folded: Vec::new().into(),
            sidebar_drag: Resize::Idle,
            clock: 0.0,
            plugins: crate::plugins::Plugins::new(def, Vec::new(), None),
            tray: crate::tray::Status::None,
            panel: crate::tray_icon::Panel::default(),
            settings_window: None,
            placements: crate::placement::Placements::default(),
            main_open: def.window().create,
            system_notices: false,
            dock: crate::dock::Dock::default(),
            handle: None,
            front: def.window().layout.into(),
            clocks: crate::tick::Clocks::default(),
            login: crate::login::Login::default().into(),
        };
        // A `"settings"` window is its settings, from the first frame.
        if crate::settings::fills_window(&app) {
            crate::settings::open(&mut app);
        }
        crate::tray::check_state(&app);
        app
    }

    /// `def`'s app with its preferences loaded from `path` (and saving there).
    pub fn open(def: &'static AppDef, path: &Path) -> Self {
        let (mut store, mut settings) = Store::open(path);
        // One that can't lead is dropped, so the file gets the leader that is used; the user is
        // told and the original is kept, as for any value that doesn't load.
        if !settings.leader_key.parse::<rune::Chord>().is_ok_and(|c| crate::keymap::can_lead(&c)) {
            settings.leader_key = sleipnir_settings::Settings::default().leader_key;
            store.adjusted("leaderKey");
        }
        let mut app = Self { sidebar_open: settings.sidebar_on_launch.into(), settings: settings.into(), store, ..Self::new(def) };
        // `new` filled the open screen's font fields from the defaults; these are the user's.
        if crate::settings::fills_window(&app) {
            crate::settings::open(&mut app);
        }
        if let Some(why) = app.store.load_issue() {
            crate::log::warn(format_args!("{}: settings: {why}", def.id()));
            let notice = crate::shell::toast::Notice::new(sleipnir_i18n::t!("settings.load_issue"))
                .body(sleipnir_i18n::t!("settings.load_issue.desc"))
                .kind(crate::shell::toast::Kind::Warning);
            crate::shell::toast::show(&mut app, notice);
        }
        app
    }

    /// The first state: `def`'s app with preferences and plugins from its data dir
    /// ([`sleipnir_settings::app_dir`]), plus any `--plugin-dir` plugins. A headless tooling run
    /// (`--snap`, `--tree`, `--script`) reads and writes no user data.
    pub fn launch(def: &'static AppDef) -> Self {
        let dev = crate::plugins::dev_dir_arg(std::env::args().skip(1));
        Self::launch_from(def, sleipnir_settings::app_dir(def.id()), rune::is_headless(), dev)
    }

    /// [`App::launch`] from data dir `data_dir`. When `headless` (or with no data dir) it starts
    /// from default settings in memory with the bundled and `dev_dir` plugins only, saving
    /// nothing: a folder named on the command line isn't user data.
    pub fn launch_from(def: &'static AppDef, data_dir: Option<PathBuf>, headless: bool, dev_dir: Option<PathBuf>) -> Self {
        let data_dir = data_dir.filter(|_| !headless);
        let mut app = match &data_dir {
            Some(dir) => Self::open(def, &dir.join(SETTINGS_FILE)),
            None => Self::new(def),
        };
        app.plugins = crate::plugins::load(def, data_dir.as_deref(), dev_dir);
        app.placements = crate::placement::Placements::load(data_dir);
        app
    }

    pub fn zoom(&self) -> f32 {
        self.settings.zoom
    }

    pub fn toggle_sidebar(&mut self) {
        *self.sidebar_open = !*self.sidebar_open;
    }

    /// Steps the zoom one level in `dir` (0 resets).
    pub fn zoom_step(&mut self, dir: i32) {
        let next = step_zoom(self.zoom(), dir);
        self.change_settings(|s| s.zoom = next);
    }
}
