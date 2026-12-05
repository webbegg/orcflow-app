//! `mod+1`…`mod+9` open the rail's pages while the settings screen has the keyboard.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use orcflow_kernel::{CommandEntry, CommandTitle, Feature, KernelBuilder};
use rune::{Key, Mods, Runtime};

use super::{Page, state};
use crate::config::{Config, Layout};
use crate::testing::*;
use crate::{App, AppDef};

/// An app command on `mod+1`, as Starter's "Home": it hides the sidebar.
struct Home;

impl Feature<App> for Home {
    fn id(&self) -> &'static str {
        "home"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.add_command(CommandEntry::new("home.go", CommandTitle::Fn(|| "Home"), 30, |s: &mut App, _| *s.sidebar_open = false).keybind("mod+1"));
    }
}

static HOMED: AppDef = AppDef { features: &[&Home], ..BASE };

/// Quokka with its `mod+1` command, and its settings in a window labelled `prefs`.
static TWO: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka-keys", "name": "Quokka", "windows": [
            {"label": "main", "layout": "shell", "title": "Quokka", "width": 1280, "height": 800},
            {"label": "prefs", "layout": "settings", "title": "Quokka Settings", "width": 900, "height": 640}]}"#,
    ),
    features: &[&Home],
    ..BASE
};

fn digit(rt: &mut Runtime<App>, n: char) {
    press(rt, Key::Command(n), primary());
}

#[test]
fn settings_page_keys_open_the_rails_nth_page() {
    let mut rt = runtime();
    press(&mut rt, Key::Command(','), primary());
    digit(&mut rt, '2');
    assert_eq!(state(&rt.state).page, Page::Appearance);
    assert!(shown(&rt, "settings-appearance"));
    digit(&mut rt, '6');
    assert_eq!(state(&rt.state).page, Page::About, "the last of six");
    digit(&mut rt, '9');
    assert_eq!(state(&rt.state).page, Page::About, "no ninth page: nothing");
    digit(&mut rt, '1');
    assert_eq!(state(&rt.state).page, Page::General);
    press(&mut rt, Key::Text("2".into()), Mods::default());
    assert_eq!(state(&rt.state).page, Page::General, "a bare digit isn't one");
}

#[test]
fn settings_page_keys_come_before_an_apps_command_only_in_settings() {
    let mut rt = runtime_for(App::new(&HOMED), true);
    press(&mut rt, Key::Command(','), primary());
    digit(&mut rt, '3');
    digit(&mut rt, '1');
    assert_eq!(state(&rt.state).page, Page::General);
    assert!(*rt.state.sidebar_open, "the app's mod+1 didn't run");
    press(&mut rt, Key::Escape, Mods::default());
    digit(&mut rt, '1');
    assert!(!*rt.state.sidebar_open, "outside settings it is the app's");
}

#[test]
fn settings_page_keys_work_in_the_settings_window_and_not_beside_it() {
    let mut rt = settings_runtime_for(App::new(&TWO), true);
    *rt.state.front = Layout::Settings;
    digit(&mut rt, '4');
    assert_eq!(state(&rt.state).page, Page::Shortcuts);
    assert!(*rt.state.sidebar_open);
    *rt.state.front = Layout::Shell;
    digit(&mut rt, '1');
    assert_eq!(state(&rt.state).page, Page::Shortcuts, "keys in the main window aren't the settings'");
    assert!(!*rt.state.sidebar_open, "they are the app's");
}

#[test]
fn settings_page_keys_wait_while_a_shortcut_is_recorded() {
    let mut rt = runtime();
    press(&mut rt, Key::Command(','), primary());
    digit(&mut rt, '4');
    click(&mut rt, "shortcut-sidebar.toggle-keys");
    assert!(state(&rt.state).capture.recording().is_some());
    digit(&mut rt, '2');
    assert_eq!(state(&rt.state).page, Page::Shortcuts, "mod+2 is the recorded shortcut");
}
