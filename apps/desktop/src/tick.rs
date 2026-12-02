//! The per-frame tick: the kernel scheduler's four phases (Ingest, Derive, React, Persist),
//! ordered by the stages declared here and each system's `after` edges.

use rune::{Tx, Waker};

use crate::App;

/// Declared execution stages, in execution order.
pub mod stage {
    use orcflow_kernel::{Phase, Stage};

    /// Pull in worker results, file watches and timers.
    pub const INGEST: Stage = Stage::new(Phase::Ingest, "ingest");
    /// Recompute derived views and indices.
    pub const DERIVE: Stage = Stage::new(Phase::Derive, "derive");
    /// Follow-up actions: toasts, focus, animations.
    pub const REACT: Stage = Stage::new(Phase::React, "react");
    /// Flush dirty state to disk.
    pub const PERSIST: Stage = Stage::new(Phase::Persist, "persist");

    pub const ALL: &[Stage] = &[INGEST, DERIVE, REACT, PERSIST];
}

/// `AppSpec::setup`: once, with the waker other threads use to request a frame.
pub fn setup(s: &mut App, waker: Waker) {
    let scheduler = s.kernel.scheduler.clone();
    scheduler.run_setup(s, waker);
}

/// `AppSpec::poll`: every frame, before input routes. Returns whether state changed.
pub fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    s.clock = now;
    // The scheduler is shared (`Arc`), so cloning it is cheap and frees `s` for the systems.
    let scheduler = s.kernel.scheduler.clone();
    scheduler.run_all(s, now, tx)
}
