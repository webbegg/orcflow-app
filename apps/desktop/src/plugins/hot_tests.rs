//! Reloading a plugin from its folder: by hand (Reload) or when its files change.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use orcflow_plugin::{Life, Tier};
use rune::Runtime;

use super::hot;
use crate::App;
use crate::test_support::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("orcflow-hot-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A plugin folder whose one command is titled `title`.
fn write_plugin(dir: &Path, title: &str) {
    fs::write(dir.join("plugin.json"), r#"{"id":"hot","name":"Hot","version":"1.0.0"}"#).unwrap();
    let init = format!(
        r#"return {{ activate = function(ctx)
            ctx:AddCommand({{ id = "hot.say", title = "{title}", run = function() end }})
        end }}"#
    );
    fs::write(dir.join("init.luau"), init).unwrap();
}

fn running(dir: &Path, tier: Tier) -> Runtime<App> {
    let plugin = orcflow_plugin::read_dir(dir, tier).unwrap();
    let mut app = App::with_plugins(vec![plugin.clone()], None);
    if tier == Tier::User {
        app.settings.plugins_trusted.insert("hot".into(), plugin.digest);
    }
    let mut rt = runtime_with(app, true);
    rt.frame(0.0);
    rt
}

fn title(rt: &Runtime<App>) -> Option<String> {
    crate::commands::get(&rt.state, "hot.say").map(|c| c.title)
}

fn settle(rt: &mut Runtime<App>) {
    rt.frame(0.0);
    rt.frame(0.0);
}

#[test]
fn reload_reads_the_folder_again() {
    let dir = scratch("reload");
    write_plugin(&dir, "One");
    let mut rt = running(&dir, Tier::Dev);
    assert_eq!(title(&rt).as_deref(), Some("One"));
    write_plugin(&dir, "Two");
    rt.state.plugins.reload("hot");
    settle(&mut rt);
    assert_eq!(title(&rt).as_deref(), Some("Two"));
}

#[test]
fn a_changed_folder_reloads_on_its_own_and_an_unchanged_one_does_not() {
    let dir = scratch("changed");
    write_plugin(&dir, "One");
    let mut rt = running(&dir, Tier::Dev);
    let vm = rt.state.plugins.get("hot").unwrap().vm();
    rt.state.plugins.hot().send("hot");
    settle(&mut rt);
    assert_eq!(rt.state.plugins.get("hot").unwrap().vm(), vm, "same files: the VM stays");
    write_plugin(&dir, "Two");
    rt.state.plugins.hot().send("hot");
    settle(&mut rt);
    assert_eq!(title(&rt).as_deref(), Some("Two"));
}

#[test]
fn an_installed_plugin_that_changes_waits_for_approval_again() {
    let dir = scratch("approval");
    write_plugin(&dir, "One");
    let mut rt = running(&dir, Tier::User);
    assert_eq!(title(&rt).as_deref(), Some("One"));
    write_plugin(&dir, "Two");
    rt.state.plugins.hot().send("hot");
    settle(&mut rt);
    let p = rt.state.plugins.get("hot").unwrap();
    assert_eq!(p.approval(&rt.state.settings.plugins_trusted), super::Approval::Changed);
    assert_eq!(title(&rt), None, "its changed code doesn't run, and the old code stopped");
}

#[test]
fn a_folder_that_no_longer_reads_keeps_the_running_code() {
    let dir = scratch("broken");
    write_plugin(&dir, "One");
    let mut rt = running(&dir, Tier::Dev);
    fs::write(dir.join("plugin.json"), "{ not json").unwrap();
    rt.state.plugins.hot().send("hot");
    settle(&mut rt);
    let p = rt.state.plugins.get("hot").unwrap();
    assert_eq!(p.life, Life::Running);
    assert_eq!(title(&rt).as_deref(), Some("One"));
    assert!(p.reload_error.as_deref().is_some_and(|e| e.contains("Couldn't reload")), "{:?}", p.reload_error);
    open_plugins(&mut rt);
    assert!(shown(&rt, "plugin-hot-error"), "the Plugins page says why while the old code runs");
    write_plugin(&dir, "Two");
    rt.state.plugins.hot().send("hot");
    settle(&mut rt);
    assert_eq!(title(&rt).as_deref(), Some("Two"));
    assert_eq!(rt.state.plugins.get("hot").unwrap().reload_error, None);
}

#[test]
fn putting_the_files_back_clears_the_reload_error() {
    let dir = scratch("revert");
    write_plugin(&dir, "One");
    let mut rt = running(&dir, Tier::Dev);
    let manifest = fs::read_to_string(dir.join("plugin.json")).unwrap();
    fs::write(dir.join("plugin.json"), "{ not json").unwrap();
    rt.state.plugins.hot().send("hot");
    settle(&mut rt);
    assert!(rt.state.plugins.get("hot").unwrap().reload_error.is_some());
    fs::write(dir.join("plugin.json"), manifest).unwrap();
    rt.state.plugins.hot().send("hot");
    settle(&mut rt);
    assert_eq!(rt.state.plugins.get("hot").unwrap().reload_error, None);
}

#[cfg(unix)]
#[test]
fn a_plugin_folder_swapped_for_a_symlink_is_not_followed() {
    let (dir, elsewhere) = (scratch("swap"), scratch("elsewhere"));
    write_plugin(&dir, "One");
    write_plugin(&elsewhere, "Elsewhere");
    let mut rt = running(&dir, Tier::Dev);
    fs::remove_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &dir).unwrap();
    assert_eq!(orcflow_plugin::fingerprint(&dir), None, "the watcher doesn't look through it");
    rt.state.plugins.reload("hot");
    settle(&mut rt);
    assert_eq!(title(&rt).as_deref(), Some("One"));
    assert!(rt.state.plugins.get("hot").unwrap().reload_error.is_some());
}

fn open_plugins(rt: &mut Runtime<App>) {
    press(rt, rune::Key::Command(','), primary());
    click(rt, "settings-nav-plugins");
}

#[test]
fn a_plugin_cannot_take_another_id_on_reload() {
    let dir = scratch("id");
    write_plugin(&dir, "One");
    let mut rt = running(&dir, Tier::Dev);
    fs::write(dir.join("plugin.json"), r#"{"id":"other","name":"Hot","version":"1.0.0"}"#).unwrap();
    rt.state.plugins.reload("hot");
    settle(&mut rt);
    let p = rt.state.plugins.get("hot").unwrap();
    assert_eq!(p.plugin.manifest.id, "hot");
    assert!(p.reload_error.as_deref().is_some_and(|e| e.contains("other")), "{:?}", p.reload_error);
}

#[test]
fn the_watcher_reports_a_plugin_whose_kept_files_change() {
    let dir = scratch("watch");
    write_plugin(&dir, "One");
    let (tx, rx) = std::sync::mpsc::channel();
    let woken = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let w = woken.clone();
    let waker: rune::Waker = std::sync::Arc::new(move || {
        w.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });
    let _watch = hot::watch(vec![("hot".into(), dir.clone())], Duration::from_millis(20), hot::Sender::new(tx), waker);
    std::thread::sleep(Duration::from_millis(100));
    fs::write(dir.join("notes.txt"), "not a plugin file").unwrap();
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "files it doesn't keep don't count");
    write_plugin(&dir, "Two, longer");
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "hot");
    assert!(woken.load(std::sync::atomic::Ordering::SeqCst) > 0, "the window is woken");
}
