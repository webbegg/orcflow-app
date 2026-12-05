//! The tray icon drawn white on a dark panel or taskbar, black on a light one, outside macOS.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::testing::*;
use crate::tray::{Changes, changes, display};
use crate::tray_icon::{Panel, linux_panel, pixels, recolour, windows_panel};
use crate::{App, AppDef, Config};

static TEMPLATE: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka", "name": "Quokka", "windows": [{"label": "main", "layout": "shell", "title": "Q", "width": 1280, "height": 800}],
            "tray": {"tooltip": "Quokka", "menu": [{"title": "Quit", "quit": true}]}}"#,
    ),
    tray_icon: Some(include_bytes!("test-tray.png")),
    ..BASE
};

/// Its icon in colour: drawn as it is.
static COLOURED: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka", "name": "Quokka", "windows": [{"label": "main", "layout": "shell", "title": "Q", "width": 1280, "height": 800}],
            "tray": {"tooltip": "Quokka", "iconIsTemplate": false, "menu": [{"title": "Quit", "quit": true}]}}"#,
    ),
    ..TEMPLATE
};

#[test]
fn tray_icon_colour_every_pixel_gets_the_panels_colour_and_keeps_its_alpha() {
    let mut px = vec![10, 20, 30, 128, 200, 200, 200, 0, 0, 0, 0, 255];
    recolour(&mut px, Panel::Dark);
    assert_eq!(px, [255, 255, 255, 128, 255, 255, 255, 0, 255, 255, 255, 255], "white on a dark panel");
    recolour(&mut px, Panel::Light);
    assert_eq!(px, [0, 0, 0, 128, 0, 0, 0, 0, 0, 0, 0, 255], "black on a light one");
}

#[test]
fn tray_icon_colour_linux_is_light_only_when_the_desktop_prefers_light() {
    assert_eq!(linux_panel(Some(2)), Panel::Light);
    // GNOME says 0 (no preference) under its dark top bar.
    for dark in [Some(0), Some(1), Some(7), None] {
        assert_eq!(linux_panel(dark), Panel::Dark, "{dark:?}");
    }
}

#[test]
fn tray_icon_colour_windows_follows_the_taskbars_light_theme() {
    assert_eq!(windows_panel(Some(1)), Panel::Light);
    for dark in [Some(0), None] {
        assert_eq!(windows_panel(dark), Panel::Dark, "{dark:?}");
    }
}

#[test]
fn tray_icon_colour_a_template_icon_is_recoloured_where_the_platform_doesnt_tint_it() {
    let png = TEMPLATE.tray_icon.unwrap();
    let (w, h, decoded) = rune::image::png_rgba_bytes(png).unwrap();
    let (_, _, light) = pixels(&TEMPLATE, png, Panel::Light, true).unwrap();
    let rgb = |px: &[u8], v: u8| px.as_chunks::<4>().0.iter().all(|p| p[..3] == [v; 3]);
    assert!(rgb(&light, 0), "black on a light panel");
    let alpha = |px: &[u8]| px.as_chunks::<4>().0.iter().map(|p| p[3]).collect::<Vec<_>>();
    assert_eq!(alpha(&light), alpha(&decoded), "the shape and its anti-aliasing stay");
    let (_, _, dark) = pixels(&TEMPLATE, png, Panel::Dark, true).unwrap();
    assert!(rgb(&dark, 255), "white on a dark one");
    assert_eq!(pixels(&TEMPLATE, png, Panel::Light, false), Some((w, h, decoded.clone())), "macOS tints a template itself");
    assert_eq!(pixels(&COLOURED, png, Panel::Light, true), Some((w, h, decoded)), "an icon in colour is drawn as it is");
    assert_eq!(pixels(&TEMPLATE, b"\x89PNG not really", Panel::Dark, true), None);
}

#[test]
fn tray_icon_colour_a_theme_change_resends_the_icon_only_when_it_differs() {
    let mut s = App::new(&TEMPLATE);
    assert_eq!(s.panel, Panel::Dark, "dark until the desktop says otherwise");
    let was = display(&s);
    assert_eq!(changes(&was, &display(&s)), Changes::default());
    s.panel = Panel::Light;
    let now = display(&s);
    assert_eq!(changes(&was, &now), Changes { icon: true, ..Changes::default() });
    assert_eq!(changes(&now, &display(&s)), Changes::default(), "the same panel again sends nothing");
}

#[test]
fn tray_icon_colour_an_icon_in_colour_isnt_resent_on_a_theme_change() {
    let mut s = App::new(&COLOURED);
    let was = display(&s);
    s.panel = Panel::Light;
    assert_eq!(changes(&was, &display(&s)), Changes::default(), "drawn as it is on any panel");
}
