//! The home view (phase 1): what the opencode connection is, as [`Conn`] says. Connected shows
//! the server and an empty list of flows; starting shows the library's spinner; a failed check
//! or a stopped server shows a state page naming what was found, with its way out.

use rune::{Cx, El, Tx, col, row, text};
use sleipnir_blocks::feed::state_page::StatePage;
use sleipnir_shell::settings::{self, Page};
use sleipnir_shell::{App, views};
use sleipnir_ui::feedback::alert::Banner;
use sleipnir_ui::feedback::empty::EmptyState;
use sleipnir_ui::foundations::{Theme, Tone};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;
use sleipnir_ui::style::{H2, UI, activity_ring_sized};

use crate::state::{Conn, Problem, STATE, State, is_live};
use crate::t;

/// The id of the settings page "Open settings" goes to.
pub const SETTINGS_PAGE: &str = "devflow";

/// The spinner's size beside its line.
const SPINNER: f32 = 16.0;

/// The id of the home view.
pub const VIEW: &str = "home";

/// Whether this run is the live one, where a server is being started. Never on a platform
/// without the sidecar (D13).
fn live_run(s: &App) -> bool {
    cfg!(unix) && is_live(s.handle.is_some(), rune::is_headless())
}

/// The main view.
pub fn home(s: &App, p: &Pal, cx: &mut Cx<App>, _: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let st = s.kernel.slots.get(&STATE);
    let conn = st.shown(live_run(s));
    let banner = st.banner && matches!(conn, Conn::Connected { .. } | Conn::Starting);
    let body = match &conn {
        Conn::Connected { version, address } => connected(t, version, address),
        Conn::Starting => starting(t),
        Conn::Problem(problem) => problem_page(t, problem),
        Conn::Stopped { tail } => stopped_page(t, tail),
    };
    let banner = banner.then(|| {
        Banner::new("devflow-banner", t!("banner.stopped"))
            .tone(Tone::Warning)
            .on_dismiss(|s: &mut App, _: &mut Tx| s.kernel.slots.get_mut(&STATE).banner = false)
            .build(t)
    });
    col().key("devflow-home").w_full().grow(1.0).shrink().children(banner).child(body)
}

/// The server's version and address above the flows, which there are none of yet.
fn connected(t: Theme, version: &str, address: &str) -> El {
    let p = t.p;
    let head = col()
        .key("devflow-server")
        .gap(4.0)
        .padding(32.0)
        .child(text(t!("home.server", version = version)).key("devflow-version").font(H2).color(p.text))
        .child(text(t!("home.address", address = address)).key("devflow-address").font(UI).color(p.muted));
    let flows = EmptyState::new("devflow-flows", &icons::FOLDER, t!("home.flows.empty")).hint(t!("home.flows.hint")).build(t);
    col().key("devflow-connected").w_full().grow(1.0).shrink().child(head).child(flows)
}

/// A line with the spinner, which rests under Reduce motion.
fn starting(t: Theme) -> El {
    let p = t.p;
    let line = row()
        .key("devflow-starting")
        .gap(10.0)
        .center_y()
        .child(activity_ring_sized(p, SPINNER))
        .child(text(t!("home.starting")).key("devflow-starting-text").font(UI).color(p.muted));
    col().w_full().grow(1.0).shrink().center().child(line)
}

/// "Open settings", on a page that wants a setting changed.
fn open_settings(s: &mut App, tx: &mut Tx) {
    settings::show_page(s, Page::App(SETTINGS_PAGE));
    settings::show(s, tx);
}

fn problem_page(t: Theme, problem: &Problem) -> El {
    let (key, title, hint) = match problem {
        Problem::NoBinary { looked_for } => ("devflow-no-binary", t!("state.no_binary.title"), t!("state.no_binary.hint", name = looked_for)),
        Problem::UnsupportedVersion { found } => {
            let supported = supported_range();
            ("devflow-unsupported-version", t!("state.unsupported.title"), t!("state.unsupported.hint", found = found, supported = supported))
        }
        Problem::MissingSkills { path } => ("devflow-missing-skills", t!("state.skills.title"), t!("state.skills.hint", path = path.display())),
    };
    StatePage::failed(key, title).hint(hint).action(t!("state.open_settings"), open_settings).build(t)
}

/// The versions devflow supports, as the page words them.
fn supported_range() -> &'static str {
    #[cfg(unix)]
    {
        crate::sidecar::version::SUPPORTED
    }
    #[cfg(not(unix))]
    {
        "2.4.x"
    }
}

fn stopped_page(t: Theme, tail: &str) -> El {
    let tail = tail.trim();
    let hint = if tail.is_empty() { t!("state.stopped.silent").to_owned() } else { t!("state.stopped.hint", tail = tail) };
    StatePage::failed("devflow-stopped", t!("state.stopped.title")).hint(hint).action(t!("state.restart"), restart).build(t)
}

/// "Restart": a fresh start of the server in a live run, nothing otherwise.
fn restart(s: &mut App, _: &mut Tx) {
    #[cfg(unix)]
    crate::live::restart(s.kernel.slots.get_mut(&STATE), std::time::Instant::now());
    #[cfg(not(unix))]
    let _ = s;
}

/// Opens the home view with `conn` as its connection: a scene's start.
pub fn show(s: &mut App, conn: Option<Conn>) {
    views::open(s, VIEW);
    let st: &mut State = s.kernel.slots.get_mut(&STATE);
    st.conn = conn;
}
