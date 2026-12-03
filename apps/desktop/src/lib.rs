//! Orcflow desktop: the app shell (window, sidebar, main panel) on Rune.

#![forbid(unsafe_code)]

pub mod app;
pub mod commands;
pub mod kernel;
pub mod keymap;
pub mod plugins;
pub mod prefs;
pub mod settings;
pub mod shell;
#[cfg(test)]
mod test_support;
pub mod tick;

pub use app::App;
use rune::AppSpec;

pub const TITLE: &str = "Orcflow";
pub const WINDOW_SIZE: (f32, f32) = (1280.0, 800.0);
/// Wide enough for settings' side list beside a comfortable page; short enough for a 768 pt
/// screen, since Rune doesn't fit the minimum to the screen.
pub const MIN_SIZE: (f32, f32) = (1050.0, 640.0);

type Scene = (&'static str, fn(&mut App));

/// Named starting states for `--snap out.png --scene NAME`.
const SCENES: &[Scene] = &[
    ("palette", |s| shell::palette::show(s)),
    ("palette-query", |s| {
        shell::palette::show(s);
        s.kernel.slots.get_mut(&shell::palette::PALETTE).query.replace_text("o");
    }),
    ("palette-recent", |s| {
        s.settings.recent_commands = vec!["zoom.in".into(), "sidebar.toggle".into()];
        shell::palette::show(s);
    }),
    ("palette-settings", |s| {
        shell::palette::show(s);
        s.kernel.slots.get_mut(&shell::palette::PALETTE).query.replace_text("zoom");
    }),
    ("key-sequence", |s| {
        s.settings.keybinds.insert("sidebar.toggle".into(), "mod+j mod+s".into());
        s.settings.keybinds.insert("zoom.in".into(), "mod+j mod+i".into());
        s.settings.keybinds.insert("zoom.out".into(), "mod+j o x".into());
        s.kernel.slots.get_mut(&shell::sequence::HELD).0 = vec![rune::Chord::parse("mod+j").unwrap_or_else(|e| panic!("{e}"))];
    }),
    ("palette-empty", |s| {
        shell::palette::show(s);
        s.kernel.slots.get_mut(&shell::palette::PALETTE).query.replace_text("qqq");
    }),
    ("toast", |s| {
        use shell::toast::{Kind, Notice, show};
        show(s, Notice::new("Settings saved").kind(Kind::Success));
        show(s, Notice::new("Shortcut taken").body("“Open settings” already has these keys.").kind(Kind::Warning).action("Open settings", "settings.open"));
        show(s, Notice::new("Could not save settings").body("Permission denied (os error 13)").kind(Kind::Error));
    }),
    ("key-sequence-toast", |s| {
        use shell::toast::{Kind, Notice, show};
        s.settings.keybinds.insert("sidebar.toggle".into(), "mod+j mod+s".into());
        s.settings.keybinds.insert("zoom.in".into(), "mod+j mod+i".into());
        show(s, Notice::new("Settings saved").kind(Kind::Success));
        s.kernel.slots.get_mut(&shell::sequence::HELD).0 = vec![rune::Chord::parse("mod+j").unwrap_or_else(|e| panic!("{e}"))];
    }),
    ("collapsed", |s| *s.sidebar_open = false),
    ("settings", |s| settings::open(s)),
    ("settings-appearance", |s| {
        settings::open(s);
        settings::show_page(s, settings::Page::Appearance);
    }),
    ("settings-theme", |s| {
        settings::open(s);
        settings::show_page(s, settings::Page::Appearance);
        settings::state_mut(s).select = Some("settings-theme");
    }),
    ("settings-shortcuts", |s| {
        settings::open(s);
        settings::show_page(s, settings::Page::Shortcuts);
        settings::state_mut(s).capture = settings::shortcuts::Capture::Recording { id: "zoom.in", prefix: Vec::new() };
    }),
    ("settings-notifications", |s| {
        settings::open(s);
        settings::show_page(s, settings::Page::Notifications);
        shell::toast::notify(s, "Plugin loaded", "Welcome 1.0.0 is running.");
        shell::toast::say(s, "Settings saved");
        s.settings.toast_spot = orcflow_settings::Corner::TopRight;
    }),
    ("settings-plugins", |s| {
        settings::open(s);
        settings::show_page(s, settings::Page::Plugins);
    }),
    ("settings-plugin-page", |s| {
        settings::open(s);
        // Plugins start on the first poll; the page is shown once its plugin is running.
        settings::show_page(s, settings::Page::Plugin("welcome.settings"));
    }),
    ("settings-search", |s| {
        settings::open(s);
        settings::show_page(s, settings::Page::Appearance);
        let find = &mut settings::state_mut(s).find;
        find.query = rune::TextEdit::new("font".to_owned());
        find.query.focused = true;
    }),
    ("settings-about", |s| {
        settings::open(s);
        settings::show_page(s, settings::Page::About);
    }),
];

pub fn spec() -> AppSpec<App> {
    AppSpec {
        min_size: Some(MIN_SIZE),
        scenes: SCENES,
        setup: Some(tick::setup),
        poll: Some(tick::poll),
        on_key: Some(shell::keys::on_key),
        ..AppSpec::new(TITLE, WINDOW_SIZE, App::launch, shell::view)
    }
}

/// The app as `spec` describes it, with the hooks `AppSpec` has no field for.
pub fn app(spec: AppSpec<App>) -> rune::App<App> {
    rune::App::new(spec).on_key_capture(shell::keys::on_key_capture)
}

pub fn run() {
    // The frame is chosen when the window opens, so the preference is read before `init`.
    let settings = orcflow_settings::default_path().map(|p| orcflow_settings::Store::open(&p).1).unwrap_or_default();
    let app = app(spec());
    // The app draws its own titlebar: no native bar over the theme (GNOME's grey one included).
    let app = match shell::chrome::launch_titlebar(&settings) {
        Some(bar) => app.titlebar(bar).chrome(shell::chrome::LAUNCH_CHROME),
        None => app,
    };
    app.on_close(|s, _| prefs::on_close(s)).on_quit(|s, _| prefs::on_close(s)).run();
}
