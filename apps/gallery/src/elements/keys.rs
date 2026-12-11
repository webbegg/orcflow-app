//! Keys: flat keycap chips for menus and hints, rune-kit's keybind, and physical keycaps in a tray.

use rune::{Cx, El};
use sleipnir_shell::App;
use sleipnir_ui::elements::kbd::{Kbd, KeySize, KeyTray, Keycap};
use sleipnir_ui::elements::{Keybind, KeybindVariant};
use sleipnir_ui::foundations::Theme;
use sleipnir_ui::palette::Pal;

use super::{specimen, specimens};
use crate::page::{page, section};

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let kbd = specimens(
        "kbd-rows",
        vec![
            specimen(
                t,
                "kbd-single",
                "Single keys",
                vec![
                    Kbd::new(&["⌘"]).build(t).key("kbd-cmd"),
                    Kbd::new(&["K"]).build(t).key("kbd-k"),
                    Kbd::new(&["Esc"]).build(t).key("kbd-esc"),
                    Kbd::new(&["Enter"]).build(t).key("kbd-enter"),
                ],
            ),
            specimen(
                t,
                "kbd-chords",
                "Chords",
                vec![
                    Kbd::new(&["⌘", "K"]).build(t).key("kbd-cmd-k"),
                    Kbd::new(&["Ctrl", "Shift", "P"]).build(t).key("kbd-ctrl-shift-p"),
                    Kbd::new(&["⌥", "⇧", "←"]).build(t).key("kbd-opt-shift-left"),
                ],
            ),
            specimen(t, "kbd-accelerator", "Accelerator", vec![Kbd::accelerator("cmd+shift+p").build(t).key("kbd-accel")]),
            specimen(
                t,
                "kbd-outlined",
                "Outlined",
                vec![Kbd::new(&["Esc"]).outlined().build(t).key("kbd-out-esc"), Kbd::new(&["⌘", "K"]).outlined().build(t).key("kbd-out-cmd-k")],
            ),
        ],
    );
    let keybind = specimens(
        "keybind-rows",
        vec![specimen(
            t,
            "keybind-variants",
            "Variants",
            vec![
                Keybind::new(&["⌘", "K"]).build(t.k).key("keybind-neutral"),
                Keybind::new(&["⌘", "K"]).variant(KeybindVariant::Ghost).build(t.k).key("keybind-ghost"),
            ],
        )],
    );
    let keycap = specimens(
        "keycap-rows",
        vec![
            specimen(
                t,
                "keycap-small",
                "Small",
                vec![
                    Keycap::new("⌘").build(t).key("keycap-small-up"),
                    Keycap::new("⌘").down(true).build(t).key("keycap-small-down"),
                    Keycap::new("Shift").build(t).key("keycap-small-wide"),
                ],
            ),
            specimen(
                t,
                "keycap-large",
                "Large",
                vec![
                    Keycap::new("⌘").size(KeySize::Large).build(t).key("keycap-large-up"),
                    Keycap::new("⌘").size(KeySize::Large).down(true).build(t).key("keycap-large-down"),
                    Keycap::new("Shift").size(KeySize::Large).build(t).key("keycap-large-wide"),
                ],
            ),
        ],
    );
    let tray = specimens(
        "tray-rows",
        vec![
            specimen(t, "tray-small", "Small", vec![KeyTray::new(&["⌘", "⇧", "K"]).build(t).key("tray-small-chord")]),
            specimen(t, "tray-large", "Large", vec![KeyTray::new(&["⌘", "⇧", "K"]).size(KeySize::Large).build(t).key("tray-large-chord")]),
            specimen(t, "tray-held", "Modifiers held", vec![KeyTray::new(&["⌘", "⇧", "K"]).down([0, 1]).build(t).key("tray-held-chord")]),
        ],
    );
    page(
        t,
        "keys",
        "Keys",
        "Flat keycap chips for menus and hints, physical keycaps in a tray for onboarding and recorders.",
        vec![
            section(t, "kbd", "Kbd", kbd),
            section(t, "keybind", "Keybind (kit)", keybind),
            section(t, "keycap", "Keycap", keycap),
            section(t, "keytray", "KeyTray", tray),
        ],
    )
}
