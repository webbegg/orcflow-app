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
    let n = toast::system_notification("orcflow-menubar", "r1", 7, &Notice::new("Paused").body("Back in 5 minutes").kind(Kind::Info));
    assert_eq!(n, rune_notify::Notification::new("orcflow-menubar-r1-7", "Paused").body("Back in 5 minutes"));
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
    let taken = (0..100).filter(|i| toast::enqueue(&tx, rune_notify::Notification::new(i.to_string(), "x"))).count();
    assert_eq!(taken, toast::POST_QUEUE);
    assert_eq!(rx.try_iter().count(), toast::POST_QUEUE);
}

/// A second layer under `App::system_notices`: built for a test (or the `testing` feature), a
/// post goes to the test's sink, never the system's.
#[test]
fn notify_route_a_test_never_reaches_the_system() {
    assert!(!toast::reaches_system(), "tests and the `testing` feature post to the sink only");
}
