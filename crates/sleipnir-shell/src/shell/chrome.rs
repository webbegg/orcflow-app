//! Where the window's own controls sit over the shell (`Cx::chrome_insets`).
//!
//! - macOS: no titlebar row; the traffic lights share the sidebar's header line.
//! - Windows (unless the user keeps the system title bar), and Linux where Rune draws the frame (GNOME Wayland): a 44 pt row with the
//!   caption buttons at its trailing end.
//! - Linux under a native frame (X11, KDE, Sway, Hyprland): no row.
//!
//! GNOME on Wayland draws no window frame of its own, so Rune draws one, and it has limits:
//!
//! - The caption buttons are the ones the desktop's button layout names. GNOME's default
//!   (`appmenu:close`) is close alone; minimize and maximize appear only if the user adds them
//!   (`org.gnome.desktop.wm.preferences button-layout`). Double-clicking the row's empty space
//!   maximizes the window, and right-clicking it opens the compositor's window menu.
//! - The window has no shadow and square corners, and it resizes from a band just inside its
//!   edges rather than from outside them.
//! - Opting out (Appearance › Use system title bar, or `RUNE_LINUX_FRAME=0`) doesn't bring a
//!   GNOME header bar: there is none to bring. It brings winit's plain grey bar above the app.
//!
//! `RUNE_LINUX_FRAME=1` draws Rune's frame under any Wayland compositor.

use std::cell::Cell;

use rune::{Chrome, ChromeInsets, Color, ColorScheme, Titlebar};
use sleipnir_ui::palette::Pal;

/// The titlebar the window declares: 44 pt on Windows and Linux, the sidebar header's 48 on macOS.
pub const TITLEBAR_H: f32 = if cfg!(any(target_os = "windows", target_os = "linux")) { 44.0 } else { 48.0 };
/// The shell's inset above the sidebar and panel.
const TOP_INSET: f32 = 8.0;
/// Below a titlebar row, only the panel's outline stays clear.
const TOP_INSET_UNDER_ROW: f32 = 1.0;

/// This frame's window chrome: plain data, read once per frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowChrome {
    /// Where the traffic lights end from the leading edge; 0 without them.
    pub lights_end: f32,
    /// The titlebar row's height; 0 where the shell has none.
    pub row_h: f32,
    /// What the caption buttons take of the row's trailing end.
    pub caption_w: f32,
}

thread_local! {
    static CHROME: Cell<WindowChrome> = const { Cell::new(WindowChrome { lights_end: 0.0, row_h: 0.0, caption_w: 0.0 }) };
}

/// The titlebar height in window points at `zoom`: it grows with zoom in and holds zoomed out.
pub fn titlebar_height(zoom: f32) -> f32 {
    TITLEBAR_H * zoom.max(1.0)
}

/// macOS: the sidebar header's 48 pt line with the traffic lights centred on it.
pub fn mac_titlebar(zoom: f32) -> Titlebar {
    Titlebar::new(TITLEBAR_H).traffic_lights((20.0 * zoom - 7.0).round(), (24.0 * zoom - 7.0).round())
}

/// The titlebar the window opens with (`rune::App::titlebar`). Rune decides the frame when it
/// makes the window, so this is what takes GNOME's grey bar away; the view's `set_titlebar` and
/// `titlebar_height` then follow the zoom. It is already the saved zoom's, as the view's first
/// frame declares it: the traffic lights and the caption row don't move after that frame, which
/// is drawn once. `None` when the user keeps the OS's title bar (Appearance › Use system title
/// bar): a window without one keeps its native frame.
pub fn launch_titlebar(settings: &sleipnir_settings::Settings) -> Option<Titlebar> {
    if settings.system_titlebar {
        return None;
    }
    let zoom = settings.zoom;
    Some(if cfg!(target_os = "macos") { mac_titlebar(zoom) } else { Titlebar::new(titlebar_height(zoom)) })
}

/// macOS: only `.window_drag()` regions move the window, so the sidebar header's controls keep
/// their presses. Other platforms ignore it.
pub const LAUNCH_CHROME: Chrome = Chrome { full_size_content: true, traffic_lights: None, drag_regions: true };

/// A window about to open, as `rune::App` (the main window) and `rune::SharedWindowSpec` (the
/// settings window) take what [`opening`] decides. Rune reads none of it back, so a test can
/// stand in for them.
pub(crate) trait Opening: Sized {
    fn color_scheme(self, scheme: ColorScheme) -> Self;
    fn titlebar(self, bar: Titlebar) -> Self;
    fn chrome(self, chrome: Chrome) -> Self;
}

impl Opening for rune::App<crate::App> {
    fn color_scheme(self, scheme: ColorScheme) -> Self {
        rune::App::color_scheme(self, scheme)
    }
    fn titlebar(self, bar: Titlebar) -> Self {
        rune::App::titlebar(self, bar)
    }
    fn chrome(self, chrome: Chrome) -> Self {
        rune::App::chrome(self, chrome)
    }
}

impl Opening for rune::SharedWindowSpec<crate::App> {
    fn color_scheme(self, scheme: ColorScheme) -> Self {
        rune::SharedWindowSpec::color_scheme(self, scheme)
    }
    fn titlebar(self, bar: Titlebar) -> Self {
        rune::SharedWindowSpec::titlebar(self, bar)
    }
    fn chrome(self, chrome: Chrome) -> Self {
        rune::SharedWindowSpec::chrome(self, chrome)
    }
}

/// `window` as the saved `settings` open it, decided before Rune makes it: in their light or
/// dark, not the OS's for a frame first, and with the app's own titlebar ([`launch_titlebar`])
/// unless the user keeps the system's.
pub(crate) fn opening<W: Opening>(window: W, settings: &sleipnir_settings::Settings) -> W {
    let window = window.color_scheme(crate::settings::color_scheme(settings.scheme));
    match launch_titlebar(settings) {
        Some(bar) => window.titlebar(bar).chrome(LAUNCH_CHROME),
        None => window,
    }
}

/// Notes the chrome for this frame's view, at the app's `zoom`.
pub fn set_chrome(insets: ChromeInsets, zoom: f32) {
    // Only where Rune replaced the native frame: a system title bar reports no height.
    let caption_row = caption_row_here() && insets.height > 0.0;
    let row_h = if caption_row { titlebar_height(zoom) / zoom } else { 0.0 };
    CHROME.with(|c| c.set(WindowChrome { lights_end: insets.leading, row_h, caption_w: insets.trailing }));
}

/// Whether this platform keeps a titlebar row under Rune's frame: Windows, and Linux.
fn caption_row_here() -> bool {
    #[cfg(test)]
    if let Some(here) = CAPTION_ROW_HERE.with(Cell::get) {
        return here;
    }
    cfg!(any(target_os = "windows", target_os = "linux"))
}

#[cfg(test)]
thread_local! {
    static CAPTION_ROW_HERE: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Tests: lay this thread's windows out as Windows and Linux do, with a titlebar row under
/// Rune's frame, whatever the platform running them, until the guard drops. Only the row's
/// layout follows: its height (`TITLEBAR_H`) and the native titlebar the view declares stay the
/// platform's.
#[cfg(test)]
#[must_use = "the row is laid out only while the guard lives"]
pub fn with_caption_row() -> CaptionRow {
    CAPTION_ROW_HERE.with(|c| c.set(Some(true)));
    CaptionRow(())
}

/// While it lives, [`with_caption_row`] holds on its thread.
#[cfg(test)]
pub struct CaptionRow(());

#[cfg(test)]
impl Drop for CaptionRow {
    fn drop(&mut self) {
        CAPTION_ROW_HERE.with(|c| c.set(None));
    }
}

pub fn chrome() -> WindowChrome {
    CHROME.with(Cell::get)
}

impl WindowChrome {
    /// Where the sidebar and panel start: under the titlebar row, or the shell's inset.
    pub fn top(&self) -> f32 {
        if self.row_h > 0.0 { self.row_h + TOP_INSET_UNDER_ROW } else { TOP_INSET }
    }

    /// Whether the sidebar has its own header line (no titlebar row).
    pub fn sidebar_header(&self) -> bool {
        self.row_h == 0.0
    }
}

/// The caption buttons' symbols in `p` (`Cx::caption_color`): a system contrast theme draws
/// them in its text colour, as Desktop's `window-text`; any other theme in [`caption_color`].
pub fn caption_ink(p: &Pal) -> Color {
    if p.forced { p.text } else { caption_color(p.bg_deep) }
}

/// Caption button symbols: white over a dark titlebar, black over a light one.
pub fn caption_color(bg: Color) -> Color {
    if bg.luminance() < 0.179 { Color::WHITE } else { Color::BLACK }
}
