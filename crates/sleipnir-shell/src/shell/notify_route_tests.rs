//! A toast also goes to the system's notifications while no window of the app is open (a tray
//! app with its window closed), never in a headless run or a test, and always into the history.

use super::toast::{self, Kind, Notice, Route};
use crate::App;
use crate::testing::TEST_DEF;

/// With no window open, the system shows it; with one, the toast does.
#[test]
fn notify_route_goes_to_the_system_only_with_no_window_open() {
    assert_eq!(toast::route(0, false), Route::System);
    assert_eq!(toast::route(1, false), Route::Window);
    assert_eq!(toast::route(2, false), Route::Window);
}

/// A headless run (`--snap`, a scripted run) never posts, window or not.
#[test]
fn notify_route_never_goes_to_the_system_headless() {
    assert_eq!(toast::route(0, true), Route::Window);
    assert_eq!(toast::route(1, true), Route::Window);
}

/// What the system is given: the app's own id for the toast and this run's, so neither a later
/// toast nor a later run's replaces it, its title and its body.
#[test]
fn notify_route_posts_the_title_and_body_under_the_apps_id() {
    let n = toast::system_notification("sleipnir-menubar", "r1", 7, &Notice::new("Paused").body("Back in 5 minutes").kind(Kind::Info), None);
    assert_eq!(n, rune_notify::Notification::new("sleipnir-menubar-r1-7", "Paused").body("Back in 5 minutes"));
    assert!(!toast::run_token().is_empty() && toast::run_token() == toast::run_token(), "one token for the run");
}

/// Shown with every window closed in an app run with a window, it is posted (to the test's
/// sink: a test never reaches the system's) and kept in the history; with a window open, or
/// in a headless run or a test (`system_notices` off, as `App::new` leaves it), only a toast.
#[test]
fn notify_route_show_posts_with_no_window_and_always_keeps_the_history() {
    let mut app = App::new(&TEST_DEF);
    assert!(!app.system_notices, "off until `run` turns it on");
    app.main_open = false;
    toast::take_posted();
    toast::show(&mut app, Notice::new("Headless"));
    assert!(toast::take_posted().is_empty(), "headless or a test: nothing posts");

    app.system_notices = true;
    toast::show(&mut app, Notice::new("Synced").body("3 files"));
    let posted = toast::take_posted();
    assert_eq!(posted, [rune_notify::Notification::new(format!("{}-{}-1", TEST_DEF.id(), toast::run_token()), "Synced").body("3 files")]);

    app.main_open = true;
    toast::show(&mut app, Notice::new("Windowed"));
    assert!(toast::take_posted().is_empty(), "not with a window open");
    assert_eq!(toast::history(&app).iter().map(|p| p.title.as_str()).collect::<Vec<_>>(), ["Windowed", "Synced", "Headless"], "all in the history");
}

/// A burst of toasts (a plugin's loop) queues at most so many posts; the rest are dropped,
/// never one thread each.
#[test]
fn notify_route_a_burst_queues_a_bounded_number_of_posts() {
    let (tx, rx) = toast::post_queue();
    let taken = (0..100).filter(|i| toast::enqueue(&tx, rune_notify::Notification::new(i.to_string(), "x")) == toast::Queued::Taken).count();
    assert_eq!(taken, toast::POST_QUEUE);
    assert_eq!(rx.try_iter().count(), toast::POST_QUEUE);
}

/// A plugin's toast that reaches the system says whose it is: the system shows it as the app's,
/// and a plugin's words could pass for the app's own.
#[test]
fn notify_route_a_plugins_post_names_the_plugin() {
    let n = toast::system_notification("sleipnir-menubar", "r1", 3, &Notice::new("Synced").body("3 files").plugin("sync"), Some("Sync Helper"));
    assert_eq!(n, rune_notify::Notification::new("sleipnir-menubar-r1-3", "Sync Helper: Synced").body("3 files"), "its name, not its id");
    let unknown = toast::system_notification("sleipnir-menubar", "r1", 4, &Notice::new("Hi").plugin("gone"), None);
    assert_eq!(unknown, rune_notify::Notification::new("sleipnir-menubar-r1-4", "gone: Hi"), "its id when no name is known");
}

/// The words a plugin's post is labelled with: its name, cut short, and never one that passes
/// for the app's (then its id).
#[test]
fn notify_route_a_plugins_label_cannot_pass_for_the_app() {
    assert_eq!(toast::plugin_label("Menubar", "sync", "Sync Helper"), "Sync Helper");
    assert_eq!(toast::plugin_label("Menubar", "sync", "  menubar "), "sync", "the app's name: its id instead");
    assert_eq!(toast::plugin_label("Menubar", "sync", "Menubar: Security"), "sync", "starting as the app's: its id");
    assert_eq!(toast::plugin_label("Menubar", "sync", ""), "sync");
    let long = toast::plugin_label("Menubar", "sync", &"x".repeat(500));
    assert_eq!(long.chars().count(), toast::PLUGIN_LABEL_MAX, "cut");
    assert!(long.ends_with('…'));
    assert_eq!(toast::plugin_label("Menubar", "sync", "Sync\nHelper"), "Sync Helper", "one line");
}

/// End to end: a plugin's toast, shown with every window closed, is posted under its name.
#[test]
fn notify_route_a_plugins_toast_reaches_the_system_named() {
    let hello = sleipnir_plugin::Plugin::from_files(
        sleipnir_plugin::Tier::Bundled,
        [
            ("plugin.json", r#"{"id":"hello","name":"Hello There","version":"1.0.0"}"#),
            ("init.js", r#"module.exports = { activate(ctx) { ctx.AddCommand({ id: "hello.greet", title: "Greet", run() { ctx.Toast("Hi", "from JS"); } }); } };"#),
        ],
    )
    .unwrap();
    let mut rt = crate::testing::runtime_with(App::with_plugins(vec![hello], None), true);
    rt.update(|s, _| {
        s.system_notices = true;
        s.main_open = false;
    });
    toast::take_posted();
    rt.update(|s, tx| {
        crate::plugins::run_command(s, "hello.greet", tx);
    });
    let posted = toast::take_posted();
    assert_eq!(posted.len(), 1, "{posted:?}");
    assert_eq!(posted[0], rune_notify::Notification::new(format!("{}-{}-0", TEST_DEF.id(), toast::run_token()), "Hello There: Hi").body("from JS"));
}

/// A post the queue can't take is dropped, and the log says so once per cause: a full queue (a
/// burst) or a notifications thread that is gone.
#[test]
fn notify_route_a_dropped_post_is_said_once_per_cause() {
    let (tx, rx) = toast::post_queue();
    let mut drops = toast::Drops::default();
    for i in 0..toast::POST_QUEUE {
        assert_eq!(toast::enqueue(&tx, rune_notify::Notification::new(i.to_string(), "x")), toast::Queued::Taken);
    }
    let full = toast::enqueue(&tx, rune_notify::Notification::new("over", "x"));
    assert_eq!(full, toast::Queued::Full);
    assert!(drops.note(full).is_some_and(|why| why.contains("full")), "said");
    assert_eq!(drops.note(toast::Queued::Full), None, "once");
    drop(rx);
    let gone = toast::enqueue(&tx, rune_notify::Notification::new("late", "x"));
    assert_eq!(gone, toast::Queued::Gone);
    assert!(drops.note(gone).is_some_and(|why| why.contains("thread")), "a new cause, said");
    assert_eq!(drops.note(toast::Queued::Gone), None);
    assert_eq!(drops.note(toast::Queued::Taken), None, "nothing dropped, nothing said");
}

/// A post that panics (a platform API's surprise) is caught: the thread goes on with the next.
#[test]
fn notify_route_a_panicking_post_leaves_the_thread_running() {
    assert_eq!(toast::post_caught(|| true), toast::Posted::Shown);
    assert_eq!(toast::post_caught(|| false), toast::Posted::Refused);
    assert_eq!(toast::post_caught(|| panic!("no bus")), toast::Posted::Panicked("no bus".into()));
}

/// Linux names a notification's sender from the identity the app registers: its own name, not
/// the executable's.
#[test]
fn notify_route_the_app_posts_under_its_name() {
    assert_eq!(toast::identity(&TEST_DEF), rune_notify::Identity::new(TEST_DEF.id(), TEST_DEF.name()));
}

/// A second layer under `App::system_notices`: built for a test (or the `testing` feature), a
/// post goes to the test's sink, never the system's.
#[test]
fn notify_route_a_test_never_reaches_the_system() {
    assert!(!toast::reaches_system(), "tests and the `testing` feature post to the sink only");
}
