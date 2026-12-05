use super::motion::{CONTROL, OVERLAY, PANEL, TOKENS};
use super::radius::{concentric, inner};
use super::space::COMPACT;
use super::text::SIZES;
use super::*;
use crate::palette::pal;

fn both() -> [Theme<'static>; 2] {
    [Theme::new(pal(false), 2.0), Theme::new(pal(true), 2.0)]
}

#[test]
fn foundations_radii_are_the_kits() {
    for t in both() {
        let r = t.k.radius;
        assert_eq!([r.xs, r.sm, r.md, r.lg, r.xl], [RADIUS.xs, RADIUS.sm, RADIUS.md, RADIUS.lg, RADIUS.xl]);
    }
}

#[test]
fn foundations_concentric_nests_inside_the_curve_and_frees_past_it() {
    assert_eq!(concentric(RADIUS.capsule, 4.0), Some(RADIUS.xl));
    assert_eq!(concentric(RADIUS.lg, 16.0), None, "a card 16 inside the panel is free");
    assert_eq!(concentric(RADIUS.lg, RADIUS.lg), None);
    assert_eq!(inner(RADIUS.xl, 2.0), RADIUS.lg);
}

#[test]
fn foundations_motion_springs_are_the_kits_and_listed() {
    for t in both() {
        let m = t.k.motion;
        assert_eq!((m.control, m.overlay, m.disclosure), (CONTROL, OVERLAY, PANEL));
    }
    for (name, spring) in [("CONTROL", CONTROL), ("OVERLAY", OVERLAY), ("PANEL", PANEL)] {
        let (_, _, secs) = TOKENS.iter().find(|(n, _, _)| *n == name).copied().unwrap_or_else(|| panic!("{name} not listed"));
        assert_eq!(rune::Spring::new(secs, 0.0), spring, "{name} lists its duration");
    }
}

#[test]
fn foundations_text_roles_keep_to_six_sizes_and_use_them_all() {
    for t in both() {
        let sizes: Vec<f32> = TextRole::ALL.iter().map(|&r| t.font(r).size).collect();
        for (role, size) in TextRole::ALL.iter().zip(&sizes) {
            assert!(SIZES.contains(size), "{} is {size}, off the scale", role.name());
        }
        for size in SIZES {
            assert!(sizes.contains(&size), "no role uses {size}");
        }
    }
}

#[test]
fn foundations_clocks_are_tabular_and_only_code_is_mono() {
    for t in both() {
        assert!(t.font(TextRole::Clock).features.contains("tnum"));
        for role in TextRole::ALL {
            let mono = t.font(role).family == rune::Family::Mono;
            assert_eq!(mono, role == TextRole::Code, "{}", role.name());
        }
    }
}

#[test]
fn foundations_hairline_is_one_device_pixel() {
    let p = pal(true);
    assert_eq!(Theme::new(p, 2.0).hair, 0.5);
    assert_eq!(Theme::new(p, 1.0).hair, 1.0);
    assert_eq!(Theme::new(p, 0.0).hair, 1.0, "an unknown scale draws one point");
    assert_eq!(Theme::new(p, f32::NAN).hair, 1.0);
}

#[test]
fn foundations_density_changes_row_heights_only() {
    let (c, m) = (COMPACT, METRICS);
    assert_eq!(Density::default(), Density::Comfortable);
    assert_eq!(Theme::new(pal(true), 1.0).metrics(), m);
    assert_eq!(Theme::new(pal(true), 1.0).density(Density::Compact).metrics(), c);
    assert_eq!(Metrics { header_h: m.header_h, row_h: m.row_h, row_h_described: m.row_h_described, item_h: m.item_h, ..c }, m);
    assert!(c.row_h < m.row_h && c.row_h_described < m.row_h_described && c.item_h < m.item_h);
    for x in [c, m] {
        for h in [x.header_h, x.row_h, x.row_h_described, x.item_h, x.control_h] {
            assert_eq!(h % 4.0, 0.0, "{h} is off the 4 pt grid");
        }
    }
}

#[test]
fn foundations_spacing_is_on_the_4pt_grid_but_its_smallest_step() {
    let steps = SPACE.steps();
    assert!(steps.windows(2).all(|w| w[0] < w[1]), "smallest first");
    assert_eq!(steps[0], 2.0);
    for s in &steps[1..] {
        assert_eq!(s % 4.0, 0.0, "{s}");
    }
}

#[test]
fn foundations_tones_say_different_things() {
    for t in both() {
        let fg: Vec<_> = [Tone::Accent, Tone::Success, Tone::Warning, Tone::Danger].map(|x| t.tone(x).fg).into();
        for (i, a) in fg.iter().enumerate() {
            assert!(fg[i + 1..].iter().all(|b| b != a), "two tones share an ink in {}", if t.dark() { "dark" } else { "light" });
        }
        assert_eq!(t.tone(Tone::Neutral).fg, t.muted());
    }
}
