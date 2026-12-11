//! Golden images: the pure comparison, and how a run reports what fails (on a GPU).

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use super::golden::{Goldens, actual_dir, compare};
use super::{TEST_DEF, runtime_for};
use crate::App;

/// A `w`×`h` image of one grey.
fn flat(w: u32, h: u32, v: u8) -> Vec<u8> {
    [v, v, v, 255].repeat((w * h) as usize)
}

#[test]
fn golden_compare_equal_images_match() {
    let img = flat(10, 10, 100);
    assert_eq!(compare((10, 10, &img), (10, 10, &img)), Ok(()));
}

#[test]
fn golden_compare_a_channel_off_by_12_matches() {
    let golden = flat(10, 10, 100);
    let mut actual = golden.clone();
    for px in actual.as_chunks_mut::<4>().0 {
        px[1] = 112;
    }
    assert_eq!(compare((10, 10, &golden), (10, 10, &actual)), Ok(()));
}

#[test]
fn golden_compare_alpha_isnt_compared() {
    let golden = flat(10, 10, 100);
    let mut actual = golden.clone();
    actual[3] = 0;
    assert_eq!(compare((10, 10, &golden), (10, 10, &actual)), Ok(()));
}

#[test]
fn golden_compare_up_to_0_2_percent_changed_matches_and_0_3_doesnt() {
    let golden = flat(100, 100, 100);
    let off = |n: usize| {
        let mut a = golden.clone();
        for px in a.as_chunks_mut::<4>().0.iter_mut().take(n) {
            px[0] = 113;
        }
        a
    };
    assert_eq!(compare((100, 100, &golden), (100, 100, &off(20))), Ok(()), "0.2% of 10,000");
    let err = compare((100, 100, &golden), (100, 100, &off(30))).unwrap_err();
    assert!(err.contains("30 of 10000"), "{err}");
}

#[test]
fn golden_compare_a_size_change_fails() {
    let err = compare((10, 10, &flat(10, 10, 0)), (10, 11, &flat(10, 11, 0))).unwrap_err();
    assert!(err.contains("10×11") && err.contains("10×10"), "{err}");
}

/// A fresh golden dir and app name for one report test.
fn fresh() -> (PathBuf, String) {
    static N: AtomicU32 = AtomicU32::new(0);
    let app = format!("golden-report-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed));
    let dir = std::env::temp_dir().join(&app).join("golden");
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(actual_dir(&app));
    fs::create_dir_all(&dir).unwrap();
    (dir, app)
}

/// Removes what a passing report test of `app` wrote.
fn clean(app: &str) {
    let _ = fs::remove_dir_all(std::env::temp_dir().join(app));
    let _ = fs::remove_dir_all(actual_dir(app));
}

fn quokka(dark: bool) -> rune::Runtime<App> {
    runtime_for(App::new(&TEST_DEF), dark)
}

/// Goldens for `app` in `dir`, or `None` when this run skips them (no GPU, or skipping or
/// updating goldens).
fn run(app: &str, dir: &std::path::Path) -> Option<Goldens> {
    if std::env::var_os("SLEIPNIR_UPDATE_GOLDENS").is_some_and(|v| v == "1") {
        return None;
    }
    Goldens::start(app, dir)
}

/// The panic message of `f`.
fn panic_of(f: impl FnOnce()) -> String {
    let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).expect_err("it fails");
    err.downcast_ref::<String>().cloned().unwrap_or_default()
}

#[test]
fn golden_report_a_missing_golden_fails_and_writes_what_was_drawn() {
    let (dir, app) = fresh();
    let Some(mut g) = run(&app, &dir) else { return };
    g.check("start-dark", &mut quokka(true));
    let msg = panic_of(|| g.finish());
    assert!(msg.contains("start-dark: no golden"), "{msg}");
    let actual = actual_dir(&app).join("start-dark-actual.png");
    assert!(actual.is_file(), "{msg}");
    assert!(dir.read_dir().unwrap().next().is_none(), "no golden written");
    clean(&app);
}

#[test]
fn golden_report_a_matching_golden_passes_and_another_scenes_fails() {
    let (dir, app) = fresh();
    let Some(mut g) = run(&app, &dir) else { return };
    g.check("dark", &mut quokka(true));
    g.check("light", &mut quokka(false));
    assert_eq!(g.failures().len(), 2);
    drop(g);
    fs::copy(actual_dir(&app).join("dark-actual.png"), dir.join("dark.png")).unwrap();
    fs::remove_dir_all(actual_dir(&app)).unwrap();

    let mut g = run(&app, &dir).unwrap();
    g.check("dark", &mut quokka(true));
    g.finish();
    assert!(!actual_dir(&app).exists(), "a match writes nothing");

    // Another scene's golden copied over this one.
    fs::copy(dir.join("dark.png"), dir.join("light.png")).unwrap();
    let mut g = run(&app, &dir).unwrap();
    g.check("light", &mut quokka(false));
    let msg = panic_of(|| g.finish());
    assert!(msg.contains("light: ") && msg.contains("pixels changed"), "{msg}");
    assert!(actual_dir(&app).join("light-actual.png").is_file(), "{msg}");
    clean(&app);
}

#[test]
fn golden_report_a_golden_no_scene_draws_fails() {
    let (dir, app) = fresh();
    let Some(mut g) = run(&app, &dir) else { return };
    g.check("kept", &mut quokka(true));
    drop(g);
    let drawn = actual_dir(&app).join("kept-actual.png");
    fs::copy(&drawn, dir.join("kept.png")).unwrap();
    fs::copy(&drawn, dir.join("renamed.png")).unwrap();

    let mut g = run(&app, &dir).unwrap();
    assert!(!drawn.exists(), "a new run clears the last one's drawings");
    g.check("kept", &mut quokka(true));
    g.unused();
    let msg = panic_of(|| g.finish());
    assert!(msg.contains("renamed.png: no scene draws it") && !msg.contains("kept"), "{msg}");
    clean(&app);
}

#[test]
fn golden_report_every_failure_of_a_run_is_reported_together() {
    let (dir, app) = fresh();
    let Some(mut g) = run(&app, &dir) else { return };
    g.check("one", &mut quokka(true));
    g.check("two", &mut quokka(false));
    let msg = panic_of(|| g.finish());
    assert!(msg.contains("2 golden(s) failed"), "{msg}");
    assert!(msg.contains("one: no golden") && msg.contains("two: no golden"), "{msg}");
    clean(&app);
}
