//! Devflow's feature: its state slot, its command, and the systems that carry the opencode
//! connection (the live start, the INGEST drain, the settings fields and their save) and the
//! close hook that ends the server.

use rune::Tx;
use sleipnir_kernel::{CommandEntry, CommandTitle, Feature, KernelBuilder};
use sleipnir_shell::tick::stage;
use sleipnir_shell::{App, views};

use crate::state::STATE;
use crate::t;

/// Devflow's feature: its state, its command and its systems.
pub struct Devflow;

impl Feature<App> for Devflow {
    fn id(&self) -> &'static str {
        "devflow"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&STATE);
        b.add_command(
            CommandEntry::new("devflow.home", CommandTitle::Fn(|| t!("command.home")), 30, |s: &mut App, _| views::open(s, "home"))
                .keybind("mod+1")
                .section("view"),
        );
        // What the fields hold becomes the settings as it is typed, and is saved after the frame.
        b.schedule(stage::DERIVE, "devflow.settings", |s: &mut App, _: f64, _: &mut Tx| s.kernel.slots.get_mut(&STATE).sync_from_edits());
        b.schedule(stage::PERSIST, "devflow.save", |s: &mut App, _: f64, _: &mut Tx| {
            s.kernel.slots.get_mut(&STATE).save_if_dirty();
            false
        });
        #[cfg(unix)]
        {
            b.add_setup("devflow.waker", |s: &mut App, waker| s.kernel.slots.get_mut(&STATE).waker = Some(waker));
            b.schedule(stage::INGEST, "devflow.ingest", ingest);
            b.add_close("devflow.close", |s: &mut App| crate::live::close(s.kernel.slots.get_mut(&STATE)));
        }
    }
}

/// The INGEST system: the first tick that passes the live gate starts the sidecar, once; every
/// tick drains what its workers sent.
#[cfg(unix)]
fn ingest(s: &mut App, _now: f64, tx: &mut Tx) -> bool {
    use crate::live::{self, StartInputs, is_live};
    use crate::state::Conn;

    let live_run = is_live(s.handle.is_some(), rune::is_headless());
    let st = s.kernel.slots.get_mut(&STATE);
    let mut changed = false;
    if live_run && !st.started {
        // The data folder is computed here, after the gate, and nowhere before.
        match (st.waker.clone(), sleipnir_settings::app_dir("devflow")) {
            (Some(waker), Some(dir)) => {
                live::start(st, waker, StartInputs::from_process(dir));
                changed = true;
            }
            // The setup hook has not run yet: the next tick tries again.
            (None, _) => {}
            (Some(_), None) => {
                st.started = true;
                st.conn = Some(Conn::Stopped { tail: t!("state.no_data_dir").to_owned() });
                changed = true;
            }
        }
    }
    changed |= live::drain(st, std::time::Instant::now());
    // The policy's deadline needs a tick even when nothing arrives.
    if st.live.as_ref().is_some_and(live::Live::is_starting) {
        tx.wake_after(std::time::Duration::from_millis(500));
    }
    changed
}
