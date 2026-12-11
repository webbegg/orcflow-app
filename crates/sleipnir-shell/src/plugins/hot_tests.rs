//! Reloading a plugin from its folder: by hand (Reload) or when its files change.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rune::Runtime;
use sleipnir_plugin::{Life, Tier};

use super::hot;
use crate::App;
use crate::testing::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sleipnir-hot-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A plugin folder whose one command is titled `title`.
fn write_plugin(dir: &Path, title: &str) {
    fs::write(dir.join("plugin.json"), r#"{"id":"hot","name":"Hot","version":"1.0.0"}"#).unwrap();
    let init = format!(
        r#"module.exports = {{ activate(ctx) {{
            ctx.AddCommand({{ id: "hot.say", title: "{title}", run() {{}} }});
        }} }};"#
    );
    fs::write(dir.join("init.js"), init).unwrap();
}

fn running(dir: &Path, tier: Tier) -> Runtime<App> {
    let plugin = sleipnir_plugin::read_dir(dir, tier).unwrap();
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

/// A plugins folder of tier `tier`, watched by an app that has no plugins yet.
fn empty_root(name: &str, tier: Tier) -> (PathBuf, Runtime<App>) {
    let root = scratch(name);
    let mut app = App::with_plugins(Vec::new(), None);
    app.plugins.roots = vec![(tier, root.clone())];
    let mut rt = runtime_with(app, true);
    rt.frame(0.0);
    (root, rt)
}

/// The watcher saw `dir` change, appear, or go.
fn report(rt: &mut Runtime<App>, dir: &Path) {
    rt.state.plugins.hot().send(dir);
    settle(rt);
}

#[test]
fn a_new_folder_in_the_plugins_folder_shows_up_waiting_for_approval() {
    let (root, mut rt) = empty_root("new", Tier::User);
    let dir = root.join("hot");
    fs::create_dir(&dir).unwrap();
    write_plugin(&dir, "One");
    report(&mut rt, &dir);
    let p = rt.state.plugins.get("hot").expect("listed without a restart");
    assert_eq!(p.approval(&rt.state.settings.plugins_trusted), super::Approval::New);
    assert_eq!(title(&rt), None, "installed code waits for approval");
    open_plugins(&mut rt);
    assert!(shown(&rt, "plugin-hot-approve"), "and the Plugins page asks for it");
    click(&mut rt, "plugin-hot-approve");
    settle(&mut rt);
    assert_eq!(title(&rt).as_deref(), Some("One"), "approved, it runs");
}

#[test]
fn a_new_dev_folder_starts_at_once() {
    let (root, mut rt) = empty_root("new-dev", Tier::Dev);
    let dir = root.join("hot");
    fs::create_dir(&dir).unwrap();
    write_plugin(&dir, "One");
    report(&mut rt, &dir);
    assert_eq!(title(&rt).as_deref(), Some("One"));
}

#[test]
fn a_removed_folder_stops_its_plugin_and_drops_it() {
    let (root, mut rt) = empty_root("gone", Tier::Dev);
    let dir = root.join("hot");
    fs::create_dir(&dir).unwrap();
    write_plugin(&dir, "One");
    report(&mut rt, &dir);
    assert_eq!(title(&rt).as_deref(), Some("One"));
    fs::remove_dir_all(&dir).unwrap();
    report(&mut rt, &dir);
    assert!(rt.state.plugins.get("hot").is_none(), "gone from the list");
    assert_eq!(title(&rt), None, "its command went with it");
}

#[test]
fn a_new_folder_that_does_not_read_is_listed_until_it_does() {
    let (root, mut rt) = empty_root("half", Tier::Dev);
    let dir = root.join("hot");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("plugin.json"), "{ not json").unwrap();
    report(&mut rt, &dir);
    assert!(rt.state.plugins.get("hot").is_none());
    assert_eq!(rt.state.plugins.errors.len(), 1, "{:?}", rt.state.plugins.errors);
    write_plugin(&dir, "One");
    report(&mut rt, &dir);
    assert_eq!(title(&rt).as_deref(), Some("One"));
    assert!(rt.state.plugins.errors.is_empty(), "its error went once it read");
    fs::write(dir.join("plugin.json"), "{ not json").unwrap();
    fs::remove_dir_all(&dir).unwrap();
    report(&mut rt, &dir);
    assert!(rt.state.plugins.errors.is_empty());
}

#[test]
fn a_new_folder_cannot_take_a_loaded_plugins_id() {
    let (root, mut rt) = empty_root("twin", Tier::Dev);
    let (first, twin) = (root.join("a"), root.join("b"));
    fs::create_dir(&first).unwrap();
    write_plugin(&first, "One");
    report(&mut rt, &first);
    fs::create_dir(&twin).unwrap();
    write_plugin(&twin, "Twin");
    report(&mut rt, &twin);
    assert_eq!(title(&rt).as_deref(), Some("One"), "the one loaded keeps its id");
    assert_eq!(rt.state.plugins.get("hot").unwrap().plugin.dir.as_deref(), Some(first.as_path()));
    assert!(rt.state.plugins.errors.iter().any(|(_, why)| why.contains("hot") && why.contains("restart Quokka")), "{:?}", rt.state.plugins.errors);
}

#[test]
fn renaming_a_plugin_folder_keeps_the_plugin() {
    let (root, mut rt) = empty_root("rename", Tier::Dev);
    let (a, b) = (root.join("a"), root.join("b"));
    fs::create_dir(&a).unwrap();
    write_plugin(&a, "One");
    report(&mut rt, &a);
    fs::rename(&a, &b).unwrap();
    // As the watcher reports a rename: the new name, then the old one gone.
    rt.state.plugins.hot().send(&b);
    rt.state.plugins.hot().send(&a);
    settle(&mut rt);
    assert_eq!(title(&rt).as_deref(), Some("One"), "{:?}", rt.state.plugins.errors);
    assert_eq!(rt.state.plugins.get("hot").unwrap().plugin.dir.as_deref(), Some(b.as_path()));
    assert!(rt.state.plugins.errors.is_empty(), "{:?}", rt.state.plugins.errors);
}

#[cfg(unix)]
#[test]
fn a_link_in_the_plugins_folder_is_not_loaded() {
    let (root, mut rt) = empty_root("link", Tier::Dev);
    let elsewhere = scratch("link-target");
    write_plugin(&elsewhere, "One");
    let link = root.join("hot");
    std::os::unix::fs::symlink(&elsewhere, &link).unwrap();
    report(&mut rt, &link);
    assert!(rt.state.plugins.get("hot").is_none(), "as at launch, a link isn't followed");
    assert!(rt.state.plugins.errors.is_empty(), "{:?}", rt.state.plugins.errors);
}

#[test]
fn a_folder_outside_the_plugins_folders_is_ignored() {
    let (_root, mut rt) = empty_root("inside", Tier::Dev);
    let elsewhere = scratch("outside").join("hot");
    fs::create_dir(&elsewhere).unwrap();
    write_plugin(&elsewhere, "One");
    report(&mut rt, &elsewhere);
    assert!(rt.state.plugins.get("hot").is_none());
    assert!(rt.state.plugins.errors.is_empty());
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
    report(&mut rt, &dir);
    assert_eq!(rt.state.plugins.get("hot").unwrap().vm(), vm, "same files: the VM stays");
    write_plugin(&dir, "Two");
    report(&mut rt, &dir);
    assert_eq!(title(&rt).as_deref(), Some("Two"));
}

#[test]
fn an_installed_plugin_that_changes_waits_for_approval_again() {
    let dir = scratch("approval");
    write_plugin(&dir, "One");
    let mut rt = running(&dir, Tier::User);
    assert_eq!(title(&rt).as_deref(), Some("One"));
    write_plugin(&dir, "Two");
    report(&mut rt, &dir);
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
    report(&mut rt, &dir);
    let p = rt.state.plugins.get("hot").unwrap();
    assert_eq!(p.life, Life::Running);
    assert_eq!(title(&rt).as_deref(), Some("One"));
    assert!(p.reload_error.as_deref().is_some_and(|e| e.contains("Couldn't reload")), "{:?}", p.reload_error);
    open_plugins(&mut rt);
    assert!(shown(&rt, "plugin-hot-error"), "the Plugins page says why while the old code runs");
    write_plugin(&dir, "Two");
    report(&mut rt, &dir);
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
    report(&mut rt, &dir);
    assert!(rt.state.plugins.get("hot").unwrap().reload_error.is_some());
    fs::write(dir.join("plugin.json"), manifest).unwrap();
    report(&mut rt, &dir);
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
    assert_eq!(sleipnir_plugin::fingerprint(&dir), None, "the watcher doesn't look through it");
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
    assert!(p.reload_error.as_deref().is_some_and(|e| e.contains("other") && e.contains("restart Quokka")), "{:?}", p.reload_error);
}

#[test]
fn the_watcher_thread_is_named_for_the_app() {
    assert_eq!(hot::thread_name("quokka"), "quokka-plugin-watch");
}

#[test]
fn the_watcher_reports_folders_that_come_and_go() {
    let root = scratch("watch-root");
    let (tx, rx) = std::sync::mpsc::channel();
    let waker: rune::Waker = std::sync::Arc::new(|| {});
    let _watch = hot::watch("quokka", vec![root.clone()], Duration::from_millis(20), hot::Sender::new(tx), waker);
    std::thread::sleep(Duration::from_millis(100));
    let dir = root.join("hot");
    fs::create_dir(&dir).unwrap();
    write_plugin(&dir, "One");
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), dir, "a new folder");
    while rx.recv_timeout(Duration::from_millis(200)).is_ok() {}
    fs::create_dir(root.join(".hidden")).unwrap();
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "hidden folders don't count, as at launch");
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), dir, "a removed one");
    #[cfg(unix)]
    {
        // A plugin folder swapped for a link, then the link removed: both are seen.
        let elsewhere = scratch("watch-elsewhere");
        fs::create_dir(&dir).unwrap();
        write_plugin(&dir, "One");
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), dir);
        fs::remove_dir_all(&dir).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &dir).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), dir, "swapped for a link");
        while rx.recv_timeout(Duration::from_millis(200)).is_ok() {}
        fs::remove_file(&dir).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), dir, "the link removed");
    }
}

#[test]
fn the_watcher_reports_a_plugin_whose_kept_files_change() {
    let root = scratch("watch");
    let dir = root.join("hot");
    fs::create_dir(&dir).unwrap();
    write_plugin(&dir, "One");
    let (tx, rx) = std::sync::mpsc::channel();
    let (woke, woken) = std::sync::mpsc::channel();
    let waker: rune::Waker = std::sync::Arc::new(move || {
        let _ = woke.send(());
    });
    let _watch = hot::watch("quokka", vec![root.clone()], Duration::from_millis(20), hot::Sender::new(tx), waker);
    std::thread::sleep(Duration::from_millis(100));
    fs::write(dir.join("notes.txt"), "not a plugin file").unwrap();
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "files it doesn't keep don't count");
    write_plugin(&dir, "Two, longer");
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), dir);
    // The watcher wakes the window after sending, so the folder is waiting when it looks: the
    // wake can land just after `recv` returns.
    assert!(woken.recv_timeout(Duration::from_secs(5)).is_ok(), "the window is woken");
}
