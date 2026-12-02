//! Assembles the kernel: declared tick stages, then every feature in registration order.

use orcflow_i18n::key;
use orcflow_kernel::{CommandEntry, Feature, Kernel, KernelBuilder};
use rune::Tx;

use crate::App;
use crate::tick::stage;

pub fn build() -> Kernel<App> {
    let mut b = Kernel::builder();
    b.add_stages(stage::ALL);
    for feature in features() {
        b.with_feature(feature);
    }
    b.build()
}

fn features() -> [&'static dyn Feature<App>; 1] {
    [&Shell]
}

/// The shell's own commands: sidebar and zoom.
struct Shell;

impl Feature<App> for Shell {
    fn id(&self) -> &'static str {
        "shell"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.add_command(
            CommandEntry::from_key("sidebar.toggle", key!("command.sidebar.toggle"), 10, |s: &mut App, _: &mut Tx| {
                s.toggle_sidebar()
            })
            .keybind("mod+b")
            .section("view"),
        )
        .add_command(
            CommandEntry::from_key("zoom.in", key!("command.zoom.in"), 20, |s: &mut App, _: &mut Tx| s.zoom_step(1))
                .keybind("mod+=, mod+plus, mod+shift+=")
                .section("view"),
        )
        .add_command(
            CommandEntry::from_key("zoom.out", key!("command.zoom.out"), 21, |s: &mut App, _: &mut Tx| s.zoom_step(-1))
                .keybind("mod+-, mod+shift+-")
                .section("view"),
        )
        .add_command(
            CommandEntry::from_key("zoom.reset", key!("command.zoom.reset"), 22, |s: &mut App, _: &mut Tx| s.zoom_step(0))
                .keybind("mod+0")
                .section("view"),
        );
    }
}
