#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Env, Key, KeyEvent, Mods, Runtime};

use super::sidebar::{Resize, ResizeEvent, SIDEBAR_MAX, SIDEBAR_MIN, SIDEBAR_W, resize_step};
use super::*;

fn runtime() -> Runtime<App> {
    let mut rt = Runtime::new(App::default(), view, crate::WINDOW_SIZE, Env::new(true, 1.0));
    rt.on_key = Some(keys::on_key);
    rt.poll = Some(crate::tick::poll);
    rt.frame(0.0);
    rt
}

fn rect(rt: &Runtime<App>, key: &str) -> Option<[f32; 4]> {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect)
}

fn width(rt: &Runtime<App>, key: &str) -> Option<f32> {
    rect(rt, key).map(|r| r[2])
}

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
}

fn click(rt: &mut Runtime<App>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} on screen"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn primary() -> Mods {
    Mods { cmd: true, ctrl: !cfg!(target_os = "macos"), logo: cfg!(target_os = "macos"), ..Mods::default() }
}

fn chord(rt: &mut Runtime<App>, c: char) {
    rt.key(KeyEvent { key: Key::Command(c), mods: primary() });
    rt.frame(0.0);
}

// --- layout -------------------------------------------------------------------------------

#[test]
fn the_window_shows_a_sidebar_beside_a_raised_main_panel() {
    let rt = runtime();
    assert_eq!(width(&rt, "sidebar-content"), Some(SIDEBAR_W));
    let panel = rect(&rt, "panel").expect("main panel");
    assert!(panel[0] >= SIDEBAR_W, "the panel starts past the sidebar: {panel:?}");
    assert!(panel[0] + panel[2] < crate::WINDOW_SIZE.0, "the panel keeps an inset from the window edge");
    assert!(panel[2] > crate::WINDOW_SIZE.0 - SIDEBAR_W - 40.0, "and fills the rest: {panel:?}");
}

/// A window laid out as Windows and Linux under Rune's frame lay it out, whatever the platform
/// running the test: a titlebar row, with caption buttons `caption_w` wide at its end.
fn caption_row_runtime(caption_w: f32) -> (Runtime<App>, chrome::CaptionRow) {
    let row = chrome::with_caption_row();
    let mut rt = runtime();
    let mut frame = rune::ChromeInsets::default();
    (frame.trailing, frame.height) = (caption_w, chrome::TITLEBAR_H);
    rt.set_chrome_insets(frame);
    settle(&mut rt);
    (rt, row)
}

/// GNOME on Wayland: Rune takes winit's grey bar away and draws its close button at the top
/// right, 41 pt wide; the app's own row runs across the top in the sidebar's colour.
#[test]
fn under_runes_own_frame_the_app_draws_the_titlebar_row_in_its_theme() {
    let (rt, _row) = caption_row_runtime(41.0);
    let bar = rect(&rt, "titlebar").expect("a titlebar row");
    assert_eq!((bar[1], bar[3]), (0.0, chrome::TITLEBAR_H), "across the top, the frame's height");
    let toggle = rect(&rt, "sidebar-toggle").expect("the toggle");
    assert!(toggle[1] + toggle[3] <= chrome::TITLEBAR_H, "the toggle sits in the row: {toggle:?}");
    assert!(rect(&rt, "sidebar-header").is_none(), "no second header line under the row");
    let panel = rect(&rt, "panel").unwrap();
    assert!(panel[1] >= chrome::TITLEBAR_H, "the panel starts under the row: {panel:?}");
    let p = sleipnir_ui::palette::pal(true);
    assert_eq!(crate::testing::fill_of(&rt, "titlebar"), p.bg_deep, "the sidebar's colour, not a grey bar");
}

#[cfg(target_os = "linux")]
#[test]
fn under_a_native_frame_there_is_no_row() {
    let rt = runtime();
    assert!(rect(&rt, "titlebar").is_none());
    assert!(rect(&rt, "sidebar-header").is_some());
}

/// The window opens with the titlebar of the saved zoom, as the view then declares it: the
/// traffic lights (macOS) or the caption row (Windows, Rune's frame on Linux) don't move after
/// the first frame, which is drawn once.
#[test]
fn the_window_opens_with_the_titlebar_of_the_saved_zoom() {
    for zoom in [1.0, 1.5, 0.8] {
        let settings = sleipnir_settings::Settings { zoom, ..sleipnir_settings::Settings::default() };
        let want = if cfg!(target_os = "macos") { chrome::mac_titlebar(zoom) } else { rune::Titlebar::new(chrome::titlebar_height(zoom)) };
        assert_eq!(chrome::launch_titlebar(&settings), Some(want), "at {zoom}");
    }
}

/// What a window opening is handed, as `rune::App` and `rune::SharedWindowSpec` would take it.
#[derive(Debug, Default, PartialEq)]
struct Opened {
    scheme: Option<rune::ColorScheme>,
    titlebar: Option<rune::Titlebar>,
    chrome: Option<rune::Chrome>,
}

impl chrome::Opening for Opened {
    fn color_scheme(self, scheme: rune::ColorScheme) -> Self {
        Opened { scheme: Some(scheme), ..self }
    }
    fn titlebar(self, bar: rune::Titlebar) -> Self {
        Opened { titlebar: Some(bar), ..self }
    }
    fn chrome(self, chrome: rune::Chrome) -> Self {
        Opened { chrome: Some(chrome), ..self }
    }
}

/// Both windows open in the saved light or dark (not the OS's for a frame first) and with the
/// app's own titlebar, unless the user keeps the system's: then in the saved scheme alone.
#[test]
fn a_window_opens_in_the_saved_colour_scheme_and_titlebar() {
    use rune::ColorScheme;
    use sleipnir_settings::{Scheme, Settings};
    for (scheme, want) in [(Scheme::Light, ColorScheme::Light), (Scheme::Dark, ColorScheme::Dark), (Scheme::System, ColorScheme::System)] {
        let settings = Settings { scheme, zoom: 1.25, ..Settings::default() };
        let own = Opened { scheme: Some(want), titlebar: chrome::launch_titlebar(&settings), chrome: Some(chrome::LAUNCH_CHROME) };
        assert!(own.titlebar.is_some());
        assert_eq!(chrome::opening(Opened::default(), &settings), own, "{scheme:?}, the app's titlebar");
        let system = Settings { system_titlebar: true, ..settings };
        assert_eq!(chrome::opening(Opened::default(), &system), Opened { scheme: Some(want), ..Opened::default() }, "{scheme:?}, the OS's");
    }
}

/// The caption buttons' symbols: a system contrast theme's text colour (Desktop's
/// `window-text`), else white or black, whichever reads over the titlebar.
#[test]
fn the_caption_buttons_take_a_contrast_themes_text_colour() {
    let mut p = *sleipnir_ui::palette::pal(true);
    assert_eq!(chrome::caption_ink(&p), chrome::caption_color(p.bg_deep), "a plain theme");
    (p.forced, p.text) = (true, p.accent);
    assert_eq!(chrome::caption_ink(&p), p.accent, "the contrast theme");
}

/// Whether a press at `(x, y)` that then moves asks Rune to move the window.
fn drags_window(rt: &mut Runtime<App>, x: f32, y: f32) -> bool {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_move(x + 12.0, y);
    let drags = rt.take_titlebar_action() == Some(rune::TitlebarAction::Drag);
    rt.pointer_up(x + 12.0, y);
    rt.frame(0.0);
    drags
}

/// macOS keeps `.window_drag()` regions only (`LAUNCH_CHROME`): the inset above the panel is
/// one, so a window whose sidebar (and its header line) is closed still moves.
#[test]
fn the_inset_above_the_panel_moves_the_window_with_the_sidebar_open_or_closed() {
    let mut rt = runtime();
    let x = crate::WINDOW_SIZE.0 / 2.0;
    assert!(drags_window(&mut rt, x, 4.0), "open: the inset above the panel drags");
    click(&mut rt, "sidebar-toggle");
    settle(&mut rt);
    assert!(!*rt.state.sidebar_open);
    assert!(drags_window(&mut rt, x, 4.0), "closed: the inset above the panel drags");
    assert!(drags_window(&mut rt, 4.0, 4.0), "closed: so does the window's top-left corner");
    assert!(!drags_window(&mut rt, x, 200.0), "the panel itself doesn't");
    click(&mut rt, "sidebar-toggle");
    settle(&mut rt);
    assert!(*rt.state.sidebar_open, "the toggle keeps its presses");
    // Under everything else in the window: whatever the sidebar or panel puts in the inset keeps
    // its presses.
    let order: Vec<_> = rt.elements().into_iter().filter_map(|e| e.key).collect();
    let at = |k: &str| order.iter().position(|o| o == k).unwrap_or_else(|| panic!("{k}"));
    assert_eq!(at("drag-inset"), at("window") + 1, "the window's first child, beneath all the rest: {order:?}");
}

/// Windows' three caption buttons, and Linux under Rune's frame: the inset lies under the
/// titlebar row, stops at the caption buttons, and leaves the row's controls their presses.
#[test]
fn under_a_titlebar_row_the_inset_leaves_the_row_and_its_caption_buttons_alone() {
    const CAPTION_W: f32 = 138.0;
    let (mut rt, _row) = caption_row_runtime(CAPTION_W);
    let w = crate::WINDOW_SIZE.0;
    let (inset, bar, panel) = (rect(&rt, "drag-inset").unwrap(), rect(&rt, "titlebar").unwrap(), rect(&rt, "panel").unwrap());
    assert!(inset[0] + inset[2] <= w - CAPTION_W + 0.5, "it stops at the caption buttons: {inset:?}");
    let order: Vec<_> = rt.elements().into_iter().filter_map(|e| e.key).collect();
    let at = |k: &str| order.iter().position(|o| o == k).unwrap_or_else(|| panic!("{k}"));
    assert!(at("drag-inset") < at("titlebar-band"), "beneath the row: {order:?}");

    let row_mid = bar[1] + bar[3] / 2.0;
    assert!(drags_window(&mut rt, w / 2.0, row_mid), "the row's gap moves the window");
    assert!(drags_window(&mut rt, w / 2.0, panel[1] - 0.5), "so does the panel's outline under it");
    let (tx, ty) = rt.find("sidebar-toggle").expect("the toggle in the row");
    assert!(ty < bar[1] + bar[3], "the toggle is in the row");
    assert!(!drags_window(&mut rt, tx, ty), "the toggle doesn't move the window");
    settle(&mut rt);
    let open = *rt.state.sidebar_open;
    click(&mut rt, "sidebar-toggle");
    settle(&mut rt);
    assert_ne!(*rt.state.sidebar_open, open, "it keeps its press");
}

// --- sidebar toggle -----------------------------------------------------------------------

#[test]
fn the_toggle_button_hides_and_shows_the_sidebar() {
    let mut rt = runtime();
    click(&mut rt, "sidebar-toggle");
    settle(&mut rt);
    assert!(!*rt.state.sidebar_open);
    assert!(width(&rt, "sidebar").unwrap_or(0.0) < 1.0, "sidebar collapsed");
    assert!(rect(&rt, "panel").unwrap()[0] < 20.0, "the panel takes the room");

    click(&mut rt, "sidebar-toggle");
    settle(&mut rt);
    assert!(*rt.state.sidebar_open);
}

#[test]
fn mod_b_toggles_the_sidebar() {
    let mut rt = runtime();
    chord(&mut rt, 'b');
    assert!(!*rt.state.sidebar_open);
    chord(&mut rt, 'b');
    assert!(*rt.state.sidebar_open);
}

// --- sidebar resize -----------------------------------------------------------------------

#[test]
fn resize_clamps_between_min_and_max_and_cancel_restores() {
    let mut st = Resize::Idle;
    assert_eq!(resize_step(&mut st, ResizeEvent::Press(240.0)), None);
    assert_eq!(resize_step(&mut st, ResizeEvent::Move(1000.0)), Some(SIDEBAR_MAX));
    assert_eq!(resize_step(&mut st, ResizeEvent::Move(-1000.0)), Some(SIDEBAR_MIN));
    assert_eq!(resize_step(&mut st, ResizeEvent::Move(20.0)), Some(260.0));
    assert_eq!(resize_step(&mut st, ResizeEvent::Cancel), Some(240.0));
    assert_eq!(st, Resize::Idle);
}

#[test]
fn a_press_without_movement_changes_nothing() {
    let mut st = Resize::Idle;
    resize_step(&mut st, ResizeEvent::Press(240.0));
    assert_eq!(resize_step(&mut st, ResizeEvent::Move(0.0)), None);
    assert_eq!(resize_step(&mut st, ResizeEvent::Release), None);
    assert_eq!(st, Resize::Idle);
}

#[test]
fn dragging_the_sidebar_edge_resizes_it() {
    let mut rt = runtime();
    let (x, y) = rt.find("sidebar-resize").expect("resize handle");
    rt.pointer_down(x, y);
    rt.pointer_move(x + 60.0, y);
    rt.pointer_up(x + 60.0, y);
    settle(&mut rt);
    assert!((*rt.state.sidebar_w - (SIDEBAR_W + 60.0)).abs() < 0.5, "width {}", *rt.state.sidebar_w);
    assert_eq!(rt.state.sidebar_drag, Resize::Idle);
}

/// The edge is the library's ResizeHandle: a named separator, and a double-click puts the
/// sidebar back to its default width.
#[test]
fn the_sidebar_edge_is_a_named_separator_a_double_click_resets() {
    let mut rt = runtime();
    let edge = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("sidebar-resize")).expect("resize handle");
    assert_eq!((edge.role, edge.label.as_deref()), ("separator", Some("Resize")));
    rt.update(|s, _| *s.sidebar_w = 300.0);
    settle(&mut rt);
    let (x, y) = rt.find("sidebar-resize").expect("resize handle");
    for _ in 0..2 {
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
    }
    settle(&mut rt);
    assert_eq!(*rt.state.sidebar_w, SIDEBAR_W);
}

// --- zoom ---------------------------------------------------------------------------------

#[test]
fn zoom_keys_step_through_the_levels_and_reset() {
    let mut rt = runtime();
    chord(&mut rt, '=');
    assert_eq!(rt.state.zoom(), 1.1);
    chord(&mut rt, '=');
    assert_eq!(rt.state.zoom(), 1.25);
    chord(&mut rt, '-');
    assert_eq!(rt.state.zoom(), 1.1);
    chord(&mut rt, '0');
    assert_eq!(rt.state.zoom(), 1.0);
}

#[test]
fn zoom_steps_stop_at_the_ends() {
    assert_eq!(crate::app::step_zoom(2.0, 1), 2.0);
    assert_eq!(crate::app::step_zoom(0.5, -1), 0.5);
    assert_eq!(crate::app::step_zoom(1.3, -1), 1.25, "from a pinch's level, the next one down");
}

// --- kernel wiring ------------------------------------------------------------------------

#[test]
fn the_shell_registers_its_commands_in_the_kernel() {
    let app = App::default();
    let ids: Vec<_> = app.kernel.commands.iter().map(|c| c.id).collect();
    for id in ["sidebar.toggle", "zoom.in", "zoom.out", "zoom.reset"] {
        assert!(ids.contains(&id), "{id} in {ids:?}");
    }
    assert!(app.kernel.has_feature("shell"));
}
