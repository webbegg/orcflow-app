//! Links to the app, for scripts and other apps: `<scheme>://open/<window label>` opens that
//! window (as the tray's `open` item does), `<scheme>://command/<id>` runs a command the tray
//! menu has a `command` item for, while it is enabled. Nothing else: any web page can open a
//! link, so a link can't run a command the tray doesn't offer (a plugin's, settings, the
//! palette) or name a file. What a tray `command` item does, any page can do, as often as it
//! likes and without asking: put there only commands that are safe so (a toggle, a pause), not
//! one that loses work.
//!
//! The scheme is the app's data folder name ([`scheme`]): `sleipnir-menubar://` in a release
//! build, `sleipnir-menubar-dev://` in a debug one, so a dev build never takes the installed
//! app's links. A second launch with a link hands it to the running app
//! ([`rune::single_instance`]). Making the system send the scheme to the app is an installer's
//! job; `SLEIPNIR_REGISTER_LINKS=1` asks it of the running build ([`register`]): Windows writes
//! it for the user, a bundled macOS app makes itself the scheme's default handler; an
//! unbundled macOS build and Linux (a desktop entry's job) only log why not.

use std::ffi::OsStr;
use std::future::Future;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};

use rune::{AppHandle, Tx};

use crate::App;
use crate::config::{AppConfig, MenuItem};
use crate::tray::Action;

/// The environment variable that asks a run to register its scheme with the system: `1`.
pub const REGISTER_ENV: &str = "SLEIPNIR_REGISTER_LINKS";

/// App `id`'s link scheme in a `debug` build or not: its data folder's name
/// ([`sleipnir_settings::app_dir_name`]). None when that is no URL scheme (RFC 3986: a letter,
/// then letters, digits, `+`, `-`, `.`): such an app has no links.
pub fn scheme(id: &str, debug: bool) -> Option<String> {
    let name = sleipnir_settings::app_dir_name(id, debug).to_ascii_lowercase();
    let valid =
        name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    valid.then_some(name)
}

/// What `url` on `scheme` asks of the app: [`Action::Open`] of one of its windows, or
/// [`Action::Command`] of a command its tray menu has. None for anything else, a link on
/// another scheme included; the text after `open/` or `command/` must be the label or id
/// exactly (no query, fragment, escapes or further path; one trailing `/` is let through, as
/// some browsers add it).
pub fn action(config: &'static AppConfig, scheme: &str, url: &str) -> Option<Action> {
    let (on, rest) = url.split_once("://")?;
    if !on.eq_ignore_ascii_case(scheme) {
        return None;
    }
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let (verb, name) = rest.split_once('/')?;
    if name.is_empty() || name.contains(['/', '?', '#', '%']) {
        return None;
    }
    match verb {
        "open" => config.windows.iter().find(|w| w.label == name).map(|w| Action::Open(&w.label)),
        "command" => config.tray.as_ref()?.menu.iter().find_map(|item| match item {
            MenuItem::Command { id, .. } if id == name => Some(Action::Command(id.as_str())),
            _ => None,
        }),
        _ => None,
    }
}

/// Rune's `App::on_open_url`: does what a link to the app asks ([`action`]), and logs one it
/// refuses.
pub fn on_open_url(s: &mut App, url: &str, tx: &mut Tx) {
    let config = s.def.config.get();
    let ours = scheme(s.def.id(), cfg!(debug_assertions));
    match ours.and_then(|on| action(config, &on, url)) {
        Some(Action::Open(label)) if config.settings_window().is_some_and(|w| w.label == label) => crate::windows::open_settings(s, tx),
        Some(Action::Open(_)) => crate::windows::open_main(s, None),
        Some(Action::Command(id)) => {
            if !crate::tray::apply(s, tx, id) {
                crate::log::warn(format_args!("{}: the link's command {id:?} didn't run: it is disabled", s.def.id()));
            }
        }
        Some(Action::Quit) | None => {
            let shown: String = url.chars().take(120).collect();
            crate::log::warn(format_args!("{}: ignored a link it doesn't take: {shown:?}", s.def.id()));
        }
    }
}

/// What a run sets up for links before it starts ([`setup`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    /// The schemes whose launch arguments are links (`rune::url_schemes`): this build's, or none
    /// when the app's id is no URL scheme.
    pub schemes: Vec<String>,
    /// The scheme to register with the system ([`register`]), when asked.
    pub register: Option<String>,
}

/// App `id`'s link setup in a `debug` build or not, `headless` or not, with `opt_in` the value
/// of [`REGISTER_ENV`].
pub fn setup(id: &str, debug: bool, headless: bool, opt_in: Option<&OsStr>) -> Setup {
    let scheme = scheme(id, debug);
    let register = scheme.clone().filter(|_| registers(opt_in, headless));
    Setup { schemes: scheme.into_iter().collect(), register }
}

/// Whether a run registers its scheme with the system: only when asked (`opt_in`, the value
/// of [`REGISTER_ENV`], is `1`) and never `headless`.
pub fn registers(opt_in: Option<&OsStr>, headless: bool) -> bool {
    !headless && opt_in.is_some_and(|v| v == "1")
}

/// Asks the system to send `scheme`'s links to this build, on a thread of its own that logs the
/// answer (an unbundled macOS build and Linux can't: it says why).
pub fn register(handle: &AppHandle<App>, id: &str, scheme: &str) {
    let asked = handle.register_url_scheme(scheme);
    let (app, on) = (id.to_owned(), scheme.to_owned());
    let spawned = std::thread::Builder::new().name("url scheme".into()).spawn(move || match block_on(asked) {
        Ok(()) => crate::log::write(crate::log::Level::Info, format_args!("{app}: {on}:// links now open this build")),
        Err(e) => crate::log::warn(format_args!(
            "{app}: {on}:// isn't registered: {e} (macOS: an .app bundle declaring it in Info.plist; Linux: a desktop entry with x-scheme-handler/{on})"
        )),
    });
    if let Err(e) = spawned {
        crate::log::warn(format_args!("{id}: {scheme}:// isn't registered: thread: {e}"));
    }
}

/// Wakes the thread that parked waiting for a future.
struct Unpark(std::thread::Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// Runs `future` to its end on this thread.
fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    loop {
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(out) => return out,
            Poll::Pending => std::thread::park(),
        }
    }
}
