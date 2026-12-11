//! "Launch at login", for an app with a tray: the row in General ([`row`]) and what it asks the
//! system through [`LoginItems`].
//!
//! The system keeps the state (nothing goes in `settings.json`). The login item is the app's
//! data folder's name ([`sleipnir_settings::app_dir_name`]), so a debug build (`-dev`) never
//! replaces the installed app's, and it launches with [`HIDDEN`](crate::launch::HIDDEN):
//! Windows and Linux then start the app in its tray ([`crate::launch::Launch::hidden`]); macOS
//! ignores launch arguments, and starts a tray app with `"create": false` windowless anyway.
//!
//! Asking the system blocks, so a running app asks off the UI thread ([`start`], and its
//! switch); a test runtime has no handle to come back through and asks inline, of the fixed
//! backend `testing::runtime_for` installs ([`LoginItems::OFF`]): nothing reaches the OS.

use rune::{El, LoginItemError, LoginItemOptions, LoginItemStatus, Tx, row, text};
use sleipnir_i18n::t;
use sleipnir_ui::palette::Pal;
use sleipnir_ui::style::{UI, UI_MED};

use crate::App;
use crate::settings::widgets::{setting, switch};

/// How the app reaches login items: the system's ([`LoginItems::SYSTEM`]) or a test's.
#[derive(Clone, Copy)]
pub struct LoginItems {
    /// Whether the app is set to launch at login. Blocks.
    pub status: fn(&LoginItemOptions) -> LoginItemStatus,
    /// Sets it on or off, returning the status after. Blocks.
    pub set: fn(bool, &LoginItemOptions) -> Result<LoginItemStatus, LoginItemError>,
}

impl LoginItems {
    /// The system's, through Rune (`rune::login_item`).
    pub const SYSTEM: Self = Self { status: rune::login_item::status_with, set: rune::login_item::set_enabled_with };

    /// Always off, and turning it on or off only says so: what a test runtime uses.
    pub const OFF: Self =
        Self { status: |_| LoginItemStatus::Disabled, set: |on, _| Ok(if on { LoginItemStatus::Enabled } else { LoginItemStatus::Disabled }) };
}

/// The app's login item as the settings row shows it.
#[derive(Clone, Default)]
pub struct Login {
    /// How it is asked; `None` is the system's ([`LoginItems::SYSTEM`]), so a test runtime can
    /// tell it never got one of its own.
    pub items: Option<LoginItems>,
    /// What the system last said; `None` while it is asked ("Checking…"). [`start`] asks once
    /// the app runs.
    pub status: Option<LoginItemStatus>,
    /// Why the last change didn't happen, shown under the row until the next one.
    pub error: Option<String>,
    /// A change is on its way: the switch waits for its answer, so two never race.
    pub busy: bool,
}

impl Login {
    /// Through `items`, its status read now (a test's).
    pub fn with(items: LoginItems) -> Self {
        Self { items: Some(items), status: Some((items.status)(&LoginItemOptions::new())), ..Self::default() }
    }

    /// How it is asked.
    pub fn items(&self) -> LoginItems {
        self.items.unwrap_or(LoginItems::SYSTEM)
    }
}

/// `items`' status for `opts`; one that panics (off the UI thread, where nothing else would
/// catch it) is taken as no login items, so the row never says "Checking…" forever.
pub fn ask_status(items: LoginItems, opts: &LoginItemOptions) -> LoginItemStatus {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (items.status)(opts))).unwrap_or(LoginItemStatus::Unsupported)
}

/// `items` set on or off for `opts`; one that panics is a failure the row shows.
pub fn ask_set(items: LoginItems, on: bool, opts: &LoginItemOptions) -> Result<LoginItemStatus, LoginItemError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (items.set)(on, opts)))
        .unwrap_or_else(|_| Err(LoginItemError::Failed("the system's login items stopped".into())))
}

/// The login item `def`'s app registers: its data folder's name, its own name for Linux's
/// autostart entry, launched hidden.
pub fn options(s: &App) -> LoginItemOptions {
    LoginItemOptions::new()
        .app_id(sleipnir_settings::app_dir_name(s.def.id(), cfg!(debug_assertions)))
        .display_name(s.def.name())
        .arg(crate::launch::HIDDEN)
}

/// Whether General shows the row: an app with a tray, on a system that has login items.
pub fn shown(s: &App) -> bool {
    s.def.config.get().tray.is_some() && s.login.status != Some(LoginItemStatus::Unsupported)
}

/// Once the app runs: asks the system for the status, off the UI thread (a headless run's
/// memory backend inline). Nothing for an app without a tray.
pub fn start(s: &mut App) {
    if s.def.config.get().tray.is_none() || s.login.status.is_some() {
        return;
    }
    let (opts, items) = (options(s), s.login.items());
    match s.handle.clone().filter(|_| !rune::is_headless()) {
        Some(handle) => {
            std::thread::spawn(move || {
                let now = ask_status(items, &opts);
                handle.update(move |s, tx| arrived(s, now, tx));
            });
        }
        None => s.login.status = Some(ask_status(items, &opts)),
    }
}

/// The system's answer: the row shows it, without motion ("Checking…" is not a state the
/// switch moves from).
pub fn arrived(s: &mut App, status: LoginItemStatus, tx: &mut Tx) {
    tx.instant();
    s.login.status = Some(status);
}

/// The switch: turns it on when off, off when on. Nothing while a change is on its way, or when
/// the system said neither (a disabled switch has no press, and this holds without it too).
fn flip(s: &mut App) {
    let on = match s.login.status {
        Some(LoginItemStatus::Enabled) => false,
        Some(LoginItemStatus::Disabled) => true,
        _ => return,
    };
    if s.login.busy {
        return;
    }
    s.login.busy = true;
    let (opts, items) = (options(s), s.login.items());
    match s.handle.clone() {
        Some(handle) => {
            std::thread::spawn(move || {
                let after = ask_set(items, on, &opts);
                handle.update(move |s, _| changed(s, after));
            });
        }
        None => changed(s, ask_set(items, on, &opts)),
    }
}

/// A change's answer: the status after it, or why it didn't happen. The switch takes clicks
/// again.
pub fn changed(s: &mut App, after: Result<LoginItemStatus, LoginItemError>) {
    s.login.busy = false;
    match after {
        Ok(status) => {
            s.login.status = Some(status);
            s.login.error = None;
        }
        Err(e) => s.login.error = Some(e.to_string()),
    }
}

/// Where "Open settings" takes a login item waiting for the user's approval: macOS's Login
/// Items, Windows' Startup apps. Linux never asks.
const APPROVAL_URL: Option<&str> = if cfg!(target_os = "macos") {
    Some("x-apple.systempreferences:com.apple.LoginItems-Settings.extension")
} else if cfg!(target_os = "windows") {
    Some("ms-settings:startupapps")
} else {
    None
};

/// The row, when [`shown`]: by status, "Checking…", a switch, a disabled switch with why, or a
/// button to the system's settings; and the last change's error under it.
pub fn row_el(s: &App, p: &Pal) -> Option<El> {
    if !shown(s) {
        return None;
    }
    let note = |words: &str| text(words.to_owned()).key("setting-launch-at-login-note").font(UI).color(p.muted);
    let control = match s.login.status {
        None => note(t!("settings.launch_at_login.checking")),
        Some(LoginItemStatus::NotFound) => row().gap(12.0).center_y().child(note(t!("settings.launch_at_login.not_found"))).child(switch_off(p)),
        Some(LoginItemStatus::RequiresApproval) => match APPROVAL_URL {
            Some(url) => approve(p, url),
            None => note(t!("settings.launch_at_login.approval")),
        },
        Some(status) => switch(p, "launch-at-login", status.is_enabled(), flip),
    };
    let el = setting(p, "launch-at-login", t!("settings.launch_at_login"), &t!("settings.launch_at_login.desc", name = s.def.name()), control);
    Some(match &s.login.error {
        Some(why) => rune::col().key("launch-at-login-row").w_full().child(el).child(
            text(t!("settings.launch_at_login.failed", why = why.as_str()))
                .key("setting-launch-at-login-error")
                .font(UI)
                .color(p.danger)
                .wrap()
                .pb(12.0),
        ),
        None => el,
    })
}

/// A switch that can't be turned on: off, dimmed, with no press.
fn switch_off(p: &Pal) -> El {
    rune_kit::Switch::new(false)
        .web()
        .disabled(true)
        .build(sleipnir_ui::palette::kit(p))
        .key("setting-launch-at-login-switch")
        .labelled_by("title")
        .described_by("about")
}

/// "Open settings", to the system's Login Items.
fn approve(p: &Pal, url: &'static str) -> El {
    row()
        .key("setting-launch-at-login-approve")
        .role("button")
        .label(t!("settings.launch_at_login.open_settings"))
        .focusable(true)
        .h(28.0)
        .px(10.0)
        .radius(6.0)
        .center_y()
        .border(1.0, p.border_muted)
        .hover(p.hover)
        .on_press(move |s: &mut App, tx: &mut Tx| {
            if let Err(e) = tx.open_url(url) {
                s.login.error = Some(e.to_string());
            }
        })
        .child(text(t!("settings.launch_at_login.open_settings")).font(UI_MED).color(p.text))
}
