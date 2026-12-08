//! Devflow: a dev-session orchestrator on the Orcflow shell. A ticket goes through research
//! and triage, a grill only when it lacks information, a spec and tickets, and then parallel
//! agents on an opencode server, tracked on a board.
//!
//! This is its scaffold, copied from `apps/starter`: its own strings (`locales/app/en.json`,
//! read with [`t!`]), one main view, [`home`], a feature, [`Devflow`], with its state in
//! [`STATE`] and a command, and a settings page, [`settings_page`], in its settings window.
//! The home view and the "Show tips" switch are placeholders until the opencode connection.

#![forbid(unsafe_code)]

use orcflow_kernel::{CommandEntry, CommandTitle, Feature, KernelBuilder, Slot};
use orcflow_shell::settings::{self, Page, widgets};
use orcflow_shell::{App, AppDef, Config, Scene, SearchRow, SettingsPage, View, views};
use orcflow_ui::palette::Pal;
use orcflow_ui::style::{H2, UI};
use rune::{Cx, El, col, text};

// --- strings ---

include!(concat!(env!("OUT_DIR"), "/i18n.rs"));

pub use rune_i18n::Key;

/// Devflow's translator.
pub static I18N: rune_i18n::I18n = rune_i18n::I18n::new(&CATALOG);

/// The message for a key of Devflow's catalog, checked at compile time.
#[macro_export]
macro_rules! t {
    ($key:literal) => {
        $crate::I18N.text($crate::key!($key))
    };
}

/// A key of Devflow's catalog as a constant, checked at compile time.
#[macro_export]
macro_rules! key {
    ($key:literal) => {{
        const KEY: $crate::Key = $crate::Key::named($crate::KEYS, $key);
        KEY
    }};
}

/// The Language setting's choice for Devflow's catalog: that language if the catalog has it,
/// else its source language (English). Returns whether it changed.
pub fn set_locale(id: &str) -> bool {
    I18N.set_locale(I18N.find_locale(id).unwrap_or(0))
}

// --- the app ---

/// Devflow.
pub static DEF: AppDef = AppDef {
    config: Config::new(include_str!("../orcflow.json")),
    version: env!("CARGO_PKG_VERSION"),
    scenes: SCENES,
    bundled: Vec::new,
    features: &[&Devflow],
    views: &[View::new("home", || t!("home.title"), home)],
    settings_pages: &[SettingsPage {
        id: "devflow",
        title: || t!("settings.title"),
        rows: &[SearchRow {
            key: "devflow-tips",
            title: || t!("settings.tips"),
            description: || t!("settings.tips.desc"),
            keywords: "tip hint help",
        }],
        render: settings_page,
    }],
    set_locale: Some(set_locale),
    tray_icon: None,
    tray_state: None,
    tray_text: None,
};

/// Named starting states for `--snap out.png --scene NAME`.
pub const SCENES: &[Scene] = &[
    ("home", |s| views::open(s, "home")),
    ("settings", |s| {
        settings::open(s);
        settings::show_page(s, Page::App("devflow"));
    }),
];

/// Devflow's own state, kept in a kernel slot its feature registers.
#[derive(Default)]
pub struct State {
    /// Whether the home view shows its tip (a placeholder setting).
    pub tips: bool,
}

pub static STATE: Slot<State> = Slot::new();

/// Devflow's feature: its state and its command.
pub struct Devflow;

impl Feature<App> for Devflow {
    fn id(&self) -> &'static str {
        "devflow"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&STATE);
        b.add_command(
            CommandEntry::new("devflow.home", CommandTitle::Fn(|| t!("command.home")), 30, |s: &mut App, _| views::open(s, "home"))
                .keybind("mod+1")
                .section("view"),
        );
    }
}

/// The main view: a placeholder line, and a tip when the setting asks for one.
pub fn home(s: &App, p: &Pal, _: &mut Cx<App>, _: &mut Vec<El>) -> El {
    let view = col().key("devflow-home").padding(32.0).gap(8.0).child(text(t!("home.hello")).key("devflow-hello").font(H2).color(p.text));
    if s.kernel.slots.get(&STATE).tips { view.child(text(t!("home.tip")).key("devflow-tip").font(UI).color(p.muted).wrap()) } else { view }
}

/// Settings › Devflow: one switch, drawn with the shell's row builders so search can reveal it.
pub fn settings_page(s: &App, p: &Pal, _: &mut Vec<El>) -> El {
    let tips = s.kernel.slots.get(&STATE).tips;
    let flip = widgets::switch(p, "devflow-tips", tips, |s| {
        let st = s.kernel.slots.get_mut(&STATE);
        st.tips = !st.tips;
    });
    let row = widgets::setting(p, "devflow-tips", t!("settings.tips"), t!("settings.tips.desc"), flip);
    widgets::page(p, "settings-devflow", t!("settings.title"), t!("settings.desc"), vec![widgets::section(p, "devflow-main", None, vec![row])])
}
