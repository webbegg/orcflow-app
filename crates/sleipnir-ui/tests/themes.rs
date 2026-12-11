//! The theme catalog and the palette built from it: what the Appearance settings rely on.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use sleipnir_ui::{palette, themes};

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

/// WCAG contrast of two colours (their luminance is linear).
fn contrast(a: rune::Color, b: rune::Color) -> f32 {
    let (la, lb) = (a.luminance(), b.luminance());
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[test]
fn warning_text_reads_on_every_theme_in_both_modes() {
    let mut low = Vec::new();
    for t in themes::all().iter() {
        themes::set_active(&t.id);
        for dark in [true, false] {
            let p = palette::pal(dark);
            for (on, bg) in [("bg_base", p.bg_base), ("layer1", p.layer1)] {
                let r = contrast(p.warning_text, bg);
                if r < 4.5 {
                    low.push(format!("{} {} on {on}: {r:.2}", t.id, if dark { "dark" } else { "light" }));
                }
            }
        }
    }
    themes::set_active(themes::DEFAULT);
    assert!(low.is_empty(), "under 4.5:1 — {low:#?}");
}

#[test]
fn light_and_dark_palettes_differ() {
    themes::set_active(themes::DEFAULT);
    assert_ne!(palette::pal(true).bg_base, palette::pal(false).bg_base);
    assert!(palette::pal(true).dark && !palette::pal(false).dark);
}
