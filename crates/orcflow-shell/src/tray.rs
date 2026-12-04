//! The menu-bar icon of an app's `orcflow.json` `tray`: its menu ([`items`]) and what a click on
//! it does ([`on_event`], [`action`], [`apply`]).

use rune::{AppHandle, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, Tx};

use crate::config::{AppConfig, MenuItem};
use crate::launch::{Fallback, Launch};
use crate::{App, AppDef};

/// A menu item's id: `tray-<index in the config's menu>`.
const ID_PREFIX: &str = "tray-";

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
    Running(Tray),
    /// It couldn't start: the app runs as a window app ([`failed`]).
    Failed,
}

/// Starts `def`'s tray on the running app `s` ([`run`](crate::run) asks for it once the app
/// runs: macOS makes a menu-bar item only once the app is up), and keeps it there; when it
/// can't, falls back as [`failed`] says.
pub fn start_on(s: &mut App, def: &'static AppDef, app: AppHandle<App>, plan: Launch) {
    match start(def, app.clone()) {
        Ok(tray) => s.tray = Status::Running(tray),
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
/// ([`quits_on_close`]), and returns what else brings it back as a window app.
pub fn failed(s: &mut App, plan: Launch, why: &str) -> Fallback {
    eprintln!("{}: the menu-bar icon couldn't start ({why}); running as a window app", s.def.id());
    s.tray = Status::Failed;
    plan.fallback()
}

/// Whether closing the window quits the app though it launched to keep running: its tray failed.
pub fn quits_on_close(s: &App) -> bool {
    matches!(s.tray, Status::Failed)
}

/// Starts `def`'s menu-bar icon, its clicks going to the app through `app`; keep it for the
/// app's life (dropping it removes the icon). Fails where the platform has no tray, or without a
/// `tray` and an icon that decodes ([`AppDef::check`] refuses those).
pub fn start(def: &'static AppDef, app: AppHandle<App>) -> Result<Tray, String> {
    let config = def.config.get();
    let t = config.tray.as_ref().ok_or("there is no \"tray\"")?;
    let icon = icon(def).ok_or("its icon isn't a PNG the shell can read")?;
    let spec = TraySpec::new(def.id(), def.name(), icon).tooltip(t.tooltip.as_str()).menu(items(config));
    let tray = Tray::new(spec, move |event| match (on_event(config, &event), event) {
        // A Wayland tray host hands over a token that lets the window take focus.
        (Some(Action::Open(_)), TrayEvent::Activate { token: Some(token) }) => app.activate(token),
        (Some(Action::Open(_)), _) => app.open(),
        (Some(Action::Command(id)), _) => app.update(move |s, tx| {
            if !apply(s, tx, id) {
                eprintln!("{}: the tray's command {id:?} didn't run: it is disabled", s.def.id());
            }
        }),
        (Some(Action::Quit), _) => app.quit(),
        (None, _) => {}
    })
    .map_err(|e| format!("{e:?}"))?;
    if !t.title.is_empty() {
        tray.set_title(t.title.as_str());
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
