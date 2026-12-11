//! What starts at launch, from an app's `sleipnir.json`: [`plan`].

use crate::config::AppConfig;

/// What [`run`](crate::run) starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Launch {
    /// The main window opens at launch.
    pub open: bool,
    /// The settings window beside it ([`AppConfig::settings_window`]) opens at launch.
    pub settings: bool,
    /// Closing the window leaves the app running (it quits from its tray).
    pub keep_running: bool,
    /// No Dock icon (macOS).
    pub accessory: bool,
    /// The menu-bar icon starts.
    pub tray: bool,
    /// One process per app ([`rune::single_instance`]): a second launch hands over to the
    /// running one, which brings its window forward, and exits.
    pub single_instance: bool,
    /// The GPU starts before the event loop does ([`rune::prewarm_gpu`]), as a window opens
    /// at launch.
    pub prewarm_gpu: bool,
}

/// What starts for `config`. In a `headless` run (`--snap`, `--tree`, …: `rune::is_headless`)
/// the windows open, so they can be drawn (`--window <label>` picks the settings one), and
/// nothing else starts: it runs beside the app (no single instance) and draws offscreen (no
/// GPU prewarm).
pub fn plan(config: &AppConfig, headless: bool) -> Launch {
    let open = config.window().create;
    let settings = config.settings_window().is_some_and(|w| w.create || headless);
    let tray = config.tray.is_some();
    let launch = Launch {
        open,
        settings,
        keep_running: tray,
        accessory: tray && !open && !settings,
        tray,
        single_instance: !headless,
        prewarm_gpu: !headless && (open || settings),
    };
    if headless { launch.without_tray() } else { launch }
}

/// The argument a login launch passes ([`hidden_arg`], `Launch::hidden`).
pub const HIDDEN: &str = "--hidden";

/// Whether the app was launched with [`HIDDEN`] among `args` (the ones after the program).
pub fn hidden_arg(args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter().any(|a| a == HIDDEN)
}

impl Launch {
    /// The launch at login ([`HIDDEN`]): an app with a tray opens no window and no Dock icon,
    /// and waits in its tray. One without a tray (or a headless run, which starts none) opens
    /// as ever, so it is never out of reach.
    pub fn hidden(self) -> Self {
        if !self.tray {
            return self;
        }
        Self { open: false, settings: false, accessory: true, prewarm_gpu: false, ..self }
    }

    /// The launch when the tray can't start: a plain window app, its window open and closing
    /// it quitting, so the app is never left unreachable.
    pub fn without_tray(self) -> Self {
        Self { open: true, keep_running: false, accessory: false, tray: false, ..self }
    }

    /// What brings the app to [`without_tray`](Launch::without_tray) when its tray fails once
    /// the app runs (the tray can only start then: macOS has no menu bar before). Closing its
    /// window then quits it ([`tray::quits_on_close`](crate::tray::quits_on_close)).
    pub fn fallback(self) -> Fallback {
        Fallback { open: !self.open, dock_icon: self.accessory }
    }
}

/// What [`Launch::fallback`] does on a running app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fallback {
    /// Open the window, which didn't open at launch.
    pub open: bool,
    /// Bring back the Dock icon (macOS) the app launched without.
    pub dock_icon: bool,
}
