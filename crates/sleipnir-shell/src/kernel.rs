//! Assembles the kernel: declared tick stages, then the shell's features and the app's own, in
//! registration order.

use rune::Tx;
use sleipnir_i18n::key;
use sleipnir_kernel::{CommandEntry, Feature, Kernel, KernelBuilder, KeyBand, OverlayLayer, OverlayRegistration};

use crate::shell::{palette, sequence, toast};
use crate::tick::stage;
use crate::{App, AppDef};

/// Key-dispatch bands, first runs first.
pub mod band {
    use super::KeyBand;
    pub const DIALOGS: KeyBand = KeyBand::new("dialogs");
    pub const ALL: &[KeyBand] = &[DIALOGS];
}

/// Overlay layers, drawn bottom to top.
pub mod layer {
    use super::{OverlayLayer, band};
    pub const DIALOGS: OverlayLayer = OverlayLayer::new("dialogs", band::DIALOGS);
    pub const TOASTS: OverlayLayer = OverlayLayer::new("toasts", band::DIALOGS);
    pub const ALL: &[OverlayLayer] = &[DIALOGS, TOASTS];
}

/// The shell's features, then `def`'s.
///
/// # Panics
///
/// When two features share an id: the kernel would skip the second without a word.
pub fn build(def: &AppDef) -> Kernel<App> {
    let mut b = Kernel::builder();
    b.add_stages(stage::ALL).add_overlay_key_bands(band::ALL).add_overlay_layers(layer::ALL);
    let mut ids = Vec::new();
    let app = def.features.iter().map(|f| *f as &dyn Feature<App>);
    for feature in features().into_iter().chain(app) {
        assert!(!ids.contains(&feature.id()), "feature id {:?} is taken: give {}'s feature another", feature.id(), def.name());
        ids.push(feature.id());
        b.with_feature(feature);
    }
    b.build()
}

fn features() -> [&'static dyn Feature<App>; 5] {
    [&Shell, &crate::prefs::Prefs, &crate::placement::Placement, &crate::settings::Settings, &crate::plugins::PluginsFeature]
}

/// The shell: sidebar, zoom and quit commands, the command palette, toasts, keys pressed in turn.
struct Shell;

impl Feature<App> for Shell {
    fn id(&self) -> &'static str {
        "shell"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&palette::PALETTE)
            .register_slot(&toast::TOASTS)
            .register_slot(&sequence::HELD)
            .register_overlay(
                OverlayRegistration::new(palette::ID)
                    .with_render(layer::DIALOGS, palette::render)
                    .with_dismiss(|s: &mut App, _: &mut Tx| palette::close(s)),
            )
            .register_overlay(OverlayRegistration::new(toast::ID).with_render(layer::TOASTS, toast::render))
            .register_overlay(OverlayRegistration::new(sequence::ID).with_render(layer::TOASTS, sequence::render));
        b.schedule(stage::REACT, "toasts", toast::poll);
        b.add_command(
            CommandEntry::from_key("palette.open", key!("palette.title"), 0, palette::open).keybind("mod+shift+p, mod+k, leader p").hidden(),
        )
        .add_command(
            CommandEntry::from_key("sidebar.toggle", key!("command.sidebar.toggle"), 10, |s: &mut App, _: &mut Tx| s.toggle_sidebar())
                .keybind("mod+b, leader b")
                .section("view")
                // An app whose only window is its settings has no sidebar.
                .when(crate::shell::has_sidebar),
        )
        .add_command(
            CommandEntry::from_key("zoom.in", key!("command.zoom.in"), 20, |s: &mut App, _: &mut Tx| s.zoom_step(1))
                .keybind("mod+=, mod+plus, mod+shift+=, leader =")
                .section("view"),
        )
        .add_command(
            CommandEntry::from_key("zoom.out", key!("command.zoom.out"), 21, |s: &mut App, _: &mut Tx| s.zoom_step(-1))
                .keybind("mod+-, mod+shift+-, leader -")
                .section("view"),
        )
        .add_command(
            CommandEntry::from_key("zoom.reset", key!("command.zoom.reset"), 22, |s: &mut App, _: &mut Tx| s.zoom_step(0))
                .keybind("mod+0, leader 0")
                .section("view"),
        )
        .add_command(crate::quit::command());
    }
}
