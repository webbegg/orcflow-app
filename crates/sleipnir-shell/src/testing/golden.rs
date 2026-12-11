//! Golden images: what each scene of an app draws, kept as PNGs beside its tests and compared
//! on every run. A change to what a window draws updates its goldens in the same PR
//! (`SLEIPNIR_UPDATE_GOLDENS=1 scripts/check goldens`).
//!
//! - `SLEIPNIR_UPDATE_GOLDENS=1` writes the goldens instead of comparing.
//! - `SLEIPNIR_SKIP_GOLDENS=1` skips them (CI, whose GPU draws differently).
//! - Without a GPU adapter they are skipped with a line on stderr, unless
//!   `SLEIPNIR_REQUIRE_GPU=1`.
//!
//! A missing or different golden writes what was drawn to
//! `<temp dir>/sleipnir-goldens/<app id>/<name>-actual.png`, and every failure of one test is
//! reported at once.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

use rune::Runtime;
use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer, write_png};

use crate::{App, AppDef};

/// How far one RGB channel may differ before the pixel counts as changed.
pub const CHANNEL_TOLERANCE: u8 = 12;
/// How many pixels in a thousand may change before the image counts as different (0.2%).
pub const CHANGED_PER_MILLE: usize = 2;

/// An image as RGBA8 rows: width, height, bytes.
pub type Image<'a> = (u32, u32, &'a [u8]);

/// Whether `actual` matches `golden`: same size, and at most 0.2% of pixels with an RGB channel
/// more than 12 off. Alpha isn't compared (the window is opaque).
///
/// # Errors
///
/// Saying how they differ.
pub fn compare(golden: Image<'_>, actual: Image<'_>) -> Result<(), String> {
    let ((gw, gh, g), (aw, ah, a)) = (golden, actual);
    if (gw, gh) != (aw, ah) {
        return Err(format!("size {aw}×{ah}, the golden is {gw}×{gh}"));
    }
    let pixels = g.len().min(a.len()) / 4;
    if g.len() != a.len() || pixels != (gw as usize) * (gh as usize) {
        return Err("pixel data doesn't match the size".into());
    }
    let changed =
        g.as_chunks::<4>().0.iter().zip(a.as_chunks::<4>().0).filter(|(g, a)| (0..3).any(|c| g[c].abs_diff(a[c]) > CHANNEL_TOLERANCE)).count();
    if changed * 1000 > pixels * CHANGED_PER_MILLE {
        let pct = changed as f64 * 100.0 / pixels as f64;
        return Err(format!("{changed} of {pixels} pixels changed ({pct:.2}%, at most 0.2%)"));
    }
    Ok(())
}

/// Checks the goldens of `def`'s start (`start`) and every scene ([`super::scene_runtime`]),
/// dark and light: `<dir>/<scene>-<dark|light>.png`. In an app with a settings window beside
/// its main one ([`super::has_settings_window`]) each scene has a golden of that window too:
/// `<scene>-settings-window-<dark|light>.png`. A PNG in `dir` that no scene draws fails (a
/// renamed or removed scene's). An app's `tests/goldens.rs` calls it once:
/// `goldens(&DEF, Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden")))`.
///
/// # Panics
///
/// Listing every missing, different or unused golden; without a GPU only when
/// `SLEIPNIR_REQUIRE_GPU=1`.
pub fn goldens(def: &'static AppDef, dir: &Path) {
    let Some(mut run) = Goldens::start(def.id(), dir) else { return };
    for scene in super::scenes_of(def) {
        let name = scene.unwrap_or("start");
        for dark in [true, false] {
            let theme = if dark { "dark" } else { "light" };
            let mut rt = super::scene_runtime(def, scene, dark);
            run.check(&format!("{name}-{theme}"), &mut rt);
            if let Some(window) = def.config.get().settings_window() {
                let mut beside = super::settings_scene_runtime(def, scene, dark);
                run.check_at(&format!("{name}-settings-window-{theme}"), window.size(), &mut beside);
            }
        }
    }
    run.unused();
    run.finish();
}

/// Runs app binary `bin` (`env!("CARGO_BIN_EXE_<name>")`) with `--snap` for `def`'s start and
/// each scene, under an empty `SLEIPNIR_DATA_DIR`, and checks that each run drew its PNG and wrote
/// nothing in that folder: a scripted run (CI, a golden, an agent) never touches a user's
/// settings, plugins, placements or logs. An app's `tests/snap.rs` calls it once.
///
/// # Panics
///
/// Naming the run that failed, took over [`SNAP_SECS`], didn't draw, or left files (listed);
/// without a GPU only when `SLEIPNIR_REQUIRE_GPU=1` (it skips otherwise, as [`goldens`] do).
pub fn snap_writes_nothing(def: &'static AppDef, bin: &str) {
    if flag("SLEIPNIR_SKIP_GOLDENS") {
        eprintln!("snap check skipped: SLEIPNIR_SKIP_GOLDENS=1");
        return;
    }
    match shared_gpu() {
        Ok(gpu) => drop(gpu),
        Err(e) if flag("SLEIPNIR_REQUIRE_GPU") => panic!("the snap check needs a GPU (SLEIPNIR_REQUIRE_GPU=1): {e}"),
        Err(e) => {
            eprintln!("snap check skipped: no GPU adapter ({e})");
            return;
        }
    }
    let base = std::env::temp_dir().join(format!("sleipnir-snap-{}-{}", def.id(), std::process::id()));
    let (data, out) = (base.join("data"), base.join("out"));
    let _ = std::fs::remove_dir_all(&base);
    // Gone however the check ends, a failure's panic included.
    let _cleanup = Cleanup(base.clone());
    std::fs::create_dir_all(&data).expect("a temp data folder");
    std::fs::create_dir_all(&out).expect("a temp output folder");
    for scene in super::scenes_of(def) {
        let name = scene.unwrap_or("start");
        let png = out.join(format!("{name}.png"));
        // Its stderr goes to a file: a pipe nobody reads while it runs could fill and stall it.
        let stderr = out.join(format!("{name}.stderr"));
        let mut cmd = std::process::Command::new(bin);
        cmd.arg("--snap").arg(&png).env(sleipnir_settings::DATA_DIR_ENV, &data);
        cmd.stdout(std::process::Stdio::null()).stderr(std::fs::File::create(&stderr).expect("a temp stderr file"));
        if let Some(scene) = scene {
            cmd.args(["--scene", scene]);
        }
        let status = run_for(&mut cmd, SNAP_SECS).unwrap_or_else(|why| panic!("{bin} --snap ({name}): {why}"));
        let said = std::fs::read_to_string(&stderr).unwrap_or_default();
        assert!(status.success(), "{bin} --snap ({name}) failed: {status}\n{said}");
        assert!(std::fs::metadata(&png).is_ok_and(|m| m.len() > 0), "{bin} --snap ({name}) drew no {}", png.display());
        let left = files_in(&data);
        assert!(left.is_empty(), "{bin} --snap ({name}) wrote into its data folder: {left:?}");
    }
}

/// How long one `--snap` run may take before [`snap_writes_nothing`] stops it and fails.
pub const SNAP_SECS: u64 = 60;

/// Removes its folder when dropped.
struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs `cmd` to its end, or kills it after `secs`: a run that hangs fails the test rather than
/// holding it forever (plain `cargo test` has no timeout).
fn run_for(cmd: &mut std::process::Command, secs: u64) -> Result<std::process::ExitStatus, String> {
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let until = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return Ok(status);
        }
        if std::time::Instant::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("still running after {secs}s: stopped"));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Every file and folder under `dir`, as paths from it.
fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut todo = vec![dir.to_owned()];
    while let Some(at) = todo.pop() {
        for entry in std::fs::read_dir(&at).into_iter().flatten().flatten() {
            let path = entry.path();
            found.push(path.strip_prefix(dir).unwrap_or(&path).to_owned());
            if path.is_dir() {
                todo.push(path);
            }
        }
    }
    found
}

/// One test's golden checks, holding the shared GPU until [`Goldens::finish`].
pub struct Goldens {
    gpu: MutexGuard<'static, Gpu>,
    /// A renderer of its own: one can't move between threads.
    renderer: Renderer,
    dir: PathBuf,
    actual_dir: PathBuf,
    update: bool,
    /// The goldens checked so far, by name.
    checked: Vec<String>,
    failures: Vec<String>,
}

impl Goldens {
    /// Checks against goldens in `dir`, writing failures under the temp dir's
    /// `sleipnir-goldens/<app>/`. `None` when goldens are skipped (`SLEIPNIR_SKIP_GOLDENS=1`, or no
    /// GPU adapter), saying so on stderr.
    ///
    /// # Panics
    ///
    /// Without a GPU adapter when `SLEIPNIR_REQUIRE_GPU=1`.
    pub fn start(app: &str, dir: &Path) -> Option<Self> {
        if flag("SLEIPNIR_SKIP_GOLDENS") {
            eprintln!("goldens skipped: SLEIPNIR_SKIP_GOLDENS=1");
            return None;
        }
        let made = shared_gpu().and_then(|gpu| Ok((Renderer::try_new(&gpu.device, OFFSCREEN_FORMAT)?, gpu)));
        let (renderer, gpu) = match made {
            Ok(made) => made,
            Err(e) if flag("SLEIPNIR_REQUIRE_GPU") => panic!("goldens need a GPU (SLEIPNIR_REQUIRE_GPU=1): {e}"),
            Err(e) => {
                eprintln!("goldens skipped: no GPU adapter ({e})");
                return None;
            }
        };
        // What an earlier failing run drew would read as this run's.
        let actual_dir = actual_dir(app);
        let _ = std::fs::remove_dir_all(&actual_dir);
        Some(Self {
            gpu,
            renderer,
            dir: dir.to_owned(),
            actual_dir,
            update: flag("SLEIPNIR_UPDATE_GOLDENS"),
            checked: Vec::new(),
            failures: Vec::new(),
        })
    }

    /// Draws `rt`, a main window (one frame in), and compares it with `<dir>/<name>.png`, or
    /// writes that golden when updating. A failure is kept for [`Goldens::finish`].
    pub fn check(&mut self, name: &str, rt: &mut Runtime<App>) {
        let size = rt.state.def.window().size();
        self.check_at(name, size, rt);
    }

    /// [`Goldens::check`] for a window of `size` points.
    pub fn check_at(&mut self, name: &str, size: (f32, f32), rt: &mut Runtime<App>) {
        let (w, h) = (size.0.round() as u32, size.1.round() as u32);
        self.checked.push(name.to_owned());
        let gpu = &*self.gpu;
        let target = Offscreen::new(&gpu.device, w, h);
        self.renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, rt);
        let pixels = target.read(&gpu.device);
        let golden = self.dir.join(format!("{name}.png"));
        if self.update {
            if let Err(e) = write_png(&golden, w, h, &pixels) {
                self.failures.push(format!("{name}: couldn't write {}: {e}", golden.display()));
            }
            return;
        }
        let problem = match std::fs::read(&golden) {
            Err(e) => Some(format!("no golden {} ({e})", golden.display())),
            Ok(bytes) => match rune::image::png_rgba_bytes(&bytes) {
                None => Some(format!("{} isn't a PNG", golden.display())),
                Some((gw, gh, g)) => compare((gw, gh, &g), (w, h, &pixels)).err(),
            },
        };
        if let Some(problem) = problem {
            let actual = self.actual_dir.join(format!("{name}-actual.png"));
            let wrote = match write_png(&actual, w, h, &pixels) {
                Ok(()) => format!("drawn: {}", actual.display()),
                Err(e) => format!("couldn't write {}: {e}", actual.display()),
            };
            self.failures.push(format!("{name}: {problem}; {wrote}"));
        }
    }

    /// Fails each PNG in the golden dir that no check of this run drew; when updating, removes
    /// it.
    pub fn unused(&mut self) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else { return };
        let mut stale: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "png"))
            .filter(|p| p.file_stem().is_none_or(|s| !self.checked.iter().any(|c| s == c.as_str())))
            .collect();
        stale.sort();
        for path in stale {
            if self.update {
                if let Err(e) = std::fs::remove_file(&path) {
                    self.failures.push(format!("couldn't remove unused {}: {e}", path.display()));
                }
            } else {
                self.failures.push(format!("{}: no scene draws it (remove it, or update goldens)", path.display()));
            }
        }
    }

    /// The failures so far, one line each.
    pub fn failures(&self) -> &[String] {
        &self.failures
    }

    /// Ends the run, releasing the GPU.
    ///
    /// # Panics
    ///
    /// Listing every failure.
    pub fn finish(self) {
        let failures = self.failures;
        drop(self.gpu);
        assert!(
            failures.is_empty(),
            "{} golden(s) failed (SLEIPNIR_UPDATE_GOLDENS=1 scripts/check goldens rewrites them):\n{}",
            failures.len(),
            failures.join("\n")
        );
    }
}

/// Where a failing golden test of `app` writes what it drew.
pub fn actual_dir(app: &str) -> PathBuf {
    std::env::temp_dir().join("sleipnir-goldens").join(app)
}

fn flag(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| v == "1")
}

/// The GPU every golden test of a process shares, one at a time, made on first use; an error
/// when there is no adapter.
fn shared_gpu() -> Result<MutexGuard<'static, Gpu>, String> {
    static GPU: OnceLock<Result<Mutex<Gpu>, String>> = OnceLock::new();
    let made = GPU.get_or_init(|| Gpu::try_new(Gpu::instance(), None).map(Mutex::new));
    match made {
        // A test that panicked holding it left nothing half-drawn: each check starts afresh.
        Ok(m) => Ok(m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)),
        Err(e) => Err(e.clone()),
    }
}
