//! The menu-bar icon of an app's `orcflow.json` `tray`: its menu ([`items`]), what a click on it
//! does ([`on_event`], [`action`], [`apply`]), and what it shows as the app's state changes
//! ([`TrayState`], [`display`], [`sync`]).

use rune::{AppHandle, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, Tx};

use crate::config::{AppConfig, MenuItem};
use crate::launch::{Fallback, Launch};
use crate::{App, AppDef};

/// A menu item's id: `tray-<index in the config's menu>`.
const ID_PREFIX: &str = "tray-";

/// What an app's state makes its tray show ([`AppDef::tray_state`]); what it leaves `None` or
/// out stays as the config has it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrayState {
    /// The text beside the icon, instead of the config's `title` (`""` shows none).
    pub title: Option<String>,
    /// The hover text, instead of the config's `tooltip`.
    pub tooltip: Option<String>,
    /// Command items drawn as check items, by command id, and whether each is checked: a
    /// toggle's item stays a check item, checked or not.
    pub checks: Vec<(&'static str, bool)>,
}

/// Stops the app when its [`TrayState`] for `s` checks a command no tray menu item runs (a
/// typo, a renamed command): [`App::new`] runs it on the fresh app.
///
/// # Panics
///
/// On such a check.
pub fn check_state(s: &App) {
    let (Some(tray), Some(state)) = (&s.def.config.get().tray, s.def.tray_state) else { return };
    for (command, _) in state(s).checks {
        let ran = tray.menu.iter().any(|item| matches!(item, MenuItem::Command { id, .. } if id == command));
        assert!(ran, "orcflow.json: AppDef.tray_state checks {command:?}, which no tray menu item runs");
    }
}

/// What the tray shows ([`display`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub title: String,
    pub tooltip: String,
    pub menu: Vec<TrayItem>,
}

/// What the tray shows now: the config's tray as the app's [`TrayState`] changes it, each
/// command item greyed while its command is disabled. Nothing without a tray.
pub fn display(s: &App) -> Shown {
    let Some(tray) = &s.def.config.get().tray else { return Shown::default() };
    let state = s.def.tray_state.map(|f| f(s)).unwrap_or_default();
    let menu = tray.menu.iter().enumerate().map(|(i, item)| {
        let id = format!("{ID_PREFIX}{i}");
        match item {
            MenuItem::Command { title, id: command } => {
                let enabled = s.kernel.commands.get(command).is_some_and(|c| c.is_enabled(s));
                let item = match state.checks.iter().find(|(c, _)| c == command) {
                    Some(&(_, checked)) => TrayItem::check(id, title, checked),
                    None => TrayItem::action(id, title),
                };
                item.enabled(enabled)
            }
            MenuItem::Open { title, .. } | MenuItem::Quit { title } => TrayItem::action(id, title),
            MenuItem::Separator => TrayItem::Separator,
        }
    });
    Shown {
        title: state.title.unwrap_or_else(|| tray.title.clone()),
        tooltip: state.tooltip.unwrap_or_else(|| tray.tooltip.clone()),
        menu: menu.collect(),
    }
}

/// What the native tray is told when what it shows goes from one [`Shown`] to another: only
/// what differs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub title: Option<String>,
    pub tooltip: Option<String>,
    pub menu: Option<Vec<TrayItem>>,
}

/// What changed from `was` to `now`.
pub fn changes(was: &Shown, now: &Shown) -> Changes {
    let differs = |a: &String, b: &String| (a != b).then(|| b.clone());
    Changes {
        title: differs(&was.title, &now.title),
        tooltip: differs(&was.tooltip, &now.tooltip),
        menu: (was.menu != now.menu).then(|| now.menu.clone()),
    }
}

/// Brings the running tray up to the app's state ([`display`]), telling it only what changed.
/// [`run`](crate::run) calls it after each turn of the app (an event, an `AppHandle::update`, a
/// frame); without a running tray it does nothing.
pub fn sync(s: &mut App) {
    if !matches!(s.tray, Status::Running { .. }) {
        return;
    }
    let now = display(s);
    let Status::Running { tray, shown } = &mut s.tray else { return };
    let Changes { title, tooltip, menu } = changes(shown, &now);
    if let Some(title) = title {
        tray.set_title(title);
    }
    if let Some(tooltip) = tooltip {
        tray.set_tooltip(tooltip);
    }
    if let Some(menu) = menu {
        tray.set_menu(menu);
    }
    *shown = now;
}

/// What a tray click asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Open and focus the window with this label.
    Open(&'static str),
    /// Run this command of the shell or the app ([`apply`]).
    Command(&'static str),
    Quit,
}

/// The tray's menu, in the config's order; each item's id is `tray-<index>`.
pub fn items(config: &AppConfig) -> Vec<TrayItem> {
    let menu = config.tray.iter().flat_map(|t| &t.menu);
    menu.enumerate()
        .map(|(i, item)| match item {
            MenuItem::Open { title, .. } | MenuItem::Command { title, .. } | MenuItem::Quit { title } => {
                TrayItem::action(format!("{ID_PREFIX}{i}"), title)
            }
            MenuItem::Separator => TrayItem::Separator,
        })
        .collect()
}

/// What the menu item `id` ([`items`]) does; nothing for an id it didn't make.
pub fn action(config: &'static AppConfig, id: &str) -> Option<Action> {
    let i: usize = id.strip_prefix(ID_PREFIX)?.parse().ok()?;
    match config.tray.as_ref()?.menu.get(i)? {
        MenuItem::Open { window, .. } => Some(Action::Open(window)),
        MenuItem::Command { id, .. } => Some(Action::Command(id)),
        MenuItem::Quit { .. } => Some(Action::Quit),
        MenuItem::Separator => None,
    }
}

/// What a tray `event` does: clicking the icon opens the window (on macOS a right-click or
/// Control-click shows the menu instead); picking an item does its [`action`].
pub fn on_event(config: &'static AppConfig, event: &TrayEvent) -> Option<Action> {
    match event {
        TrayEvent::Activate { .. } => Some(Action::Open(&config.window().label)),
        TrayEvent::Menu(id) => action(config, id),
        _ => None,
    }
}

/// Runs a tray item's `command` on the app's state, as the palette runs it; false when there is
/// no such enabled command.
pub fn apply(s: &mut App, tx: &mut Tx, command: &str) -> bool {
    crate::commands::run(s, command, tx)
}

/// The app's menu-bar icon, kept in its state ([`App::tray`]) for the app's life.
#[derive(Default)]
pub enum Status {
    /// None asked for, or not started yet.
    #[default]
    None,
    /// It runs, showing `shown`.
    Running { tray: Tray, shown: Shown },
    /// It couldn't start: the app runs as a window app ([`failed`]).
    Failed,
}

/// Starts `def`'s tray on the running app `s` ([`run`](crate::run) asks for it once the app
/// runs: macOS makes a menu-bar item only once the app is up), and keeps it there; when it
/// can't, falls back as [`failed`] says.
pub fn start_on(s: &mut App, def: &'static AppDef, app: AppHandle<App>, plan: Launch) {
    let shown = display(s);
    match start(def, app.clone(), &shown) {
        Ok(tray) => s.tray = Status::Running { tray, shown },
        Err(e) => {
            let fallback = failed(s, plan, &e);
            if fallback.dock_icon {
                app.set_dock_icon(true);
            }
            if fallback.open {
                app.open();
            }
        }
    }
}

/// The app `s` lost its tray (`why`): says so, marks it so closing its window quits
/// ([`quits_on_close`]) and its Dock icon stays ([`crate::dock`]), and returns what else brings
/// it back as a window app, its main window open.
pub fn failed(s: &mut App, plan: Launch, why: &str) -> Fallback {
    crate::log::warn(format_args!("{}: the menu-bar icon couldn't start ({why}); running as a window app", s.def.id()));
    s.tray = Status::Failed;
    s.dock = crate::dock::Dock::launched(false);
    s.main_open = true;
    plan.fallback()
}

/// Whether closing the window quits the app though it launched to keep running: its tray failed.
pub fn quits_on_close(s: &App) -> bool {
    matches!(s.tray, Status::Failed)
}

/// Starts `def`'s menu-bar icon showing `shown`, its clicks going to the app through `app`; keep
/// it for the app's life (dropping it removes the icon). Fails where the platform has no tray, or
/// without a `tray` and an icon that decodes ([`AppDef::check`] refuses those).
pub fn start(def: &'static AppDef, app: AppHandle<App>, shown: &Shown) -> Result<Tray, String> {
    let config = def.config.get();
    config.tray.as_ref().ok_or("there is no \"tray\"")?;
    let icon = icon(def).ok_or("its icon isn't a PNG the shell can read")?;
    let spec = TraySpec::new(def.id(), def.name(), icon).tooltip(shown.tooltip.as_str()).menu(shown.menu.clone());
    let tray = Tray::new(spec, move |event| match (on_event(config, &event), event) {
        // The settings window beside the main one opens from the app's state.
        (Some(Action::Open(label)), _) if config.settings_window().is_some_and(|w| w.label == label) => {
            app.update(crate::windows::open_settings);
        }
        // A Wayland tray host hands over a token that lets the main window take focus.
        (Some(Action::Open(_)), event) => {
            let token = match event {
                TrayEvent::Activate { token } => token,
                _ => None,
            };
            app.update(move |s, _| crate::windows::open_main(s, token));
        }
        (Some(Action::Command(id)), _) => app.update(move |s, tx| {
            // `run`'s turn_scope syncs the tray after this turn.
            if !apply(s, tx, id) {
                crate::log::warn(format_args!("{}: the tray's command {id:?} didn't run: it is disabled", s.def.id()));
            }
        }),
        (Some(Action::Quit), _) => app.quit(),
        (None, _) => {}
    })
    .map_err(|e| format!("{e:?}"))?;
    if !shown.title.is_empty() {
        tray.set_title(shown.title.as_str());
    }
    Ok(tray)
}

/// `def`'s tray icon, decoded, a template image unless the config's `iconIsTemplate` is false;
/// none without a tray or a PNG that decodes.
pub fn icon(def: &AppDef) -> Option<TrayIcon> {
    let tray = def.config.get().tray.as_ref()?;
    let (w, h, pixels) = rune::image::png_rgba_bytes(def.tray_icon?)?;
    Some(TrayIcon::rgba(w, h, pixels).template(tray.icon_is_template))
}
