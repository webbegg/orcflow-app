//! The theme catalog and the palette built from it: what the Appearance settings rely on.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use orcflow_ui::{palette, themes};

#[test]
fn the_catalog_ships_many_themes_with_the_default_first() {
    let all = themes::all();
    assert!(all.len() > 40, "themes.json bundles the reference's themes: {}", all.len());
    assert_eq!(all[0].id, themes::DEFAULT);
    assert!(all.iter().all(|t| !t.id.is_empty() && !t.name.is_empty()));
}

#[test]
fn an_unknown_theme_id_falls_back_to_the_default() {
    assert_eq!(themes::index("no-such-theme"), 0);
}

#[test]
fn switching_theme_changes_the_painted_palette() {
    let all = themes::all();
    let other = all.iter().position(|t| t.id != themes::DEFAULT).unwrap();
    themes::set_active(themes::DEFAULT);
    let base = palette::pal(true).bg_base;
    themes::set_active(&all[other].id);
    assert_eq!(themes::active(), other);
    let p = palette::pal(true);
    assert_eq!(p.theme, other);
    themes::set_active(themes::DEFAULT);
    assert_eq!(palette::pal(true).bg_base, base, "switching back restores the default palette");
}

#[test]
fn light_and_dark_palettes_differ() {
    themes::set_active(themes::DEFAULT);
    assert_ne!(palette::pal(true).bg_base, palette::pal(false).bg_base);
    assert!(palette::pal(true).dark && !palette::pal(false).dark);
}
