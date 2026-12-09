//! A flow's files (S6): `.scratch/<slug>/FLOW.md` and what lies next to it (`research.md`, the
//! spec, `issues/NN-*.md`). They live in the target repo, so a flow resumes in devflow or in a
//! plain session.
//!
//! - [`doc`]: `FLOW.md` as lines, read and edited without touching any other line;
//! - [`store`]: reading it, and a write that keeps what someone else wrote in between;
//! - [`watch`]: the poll that sees a change by a hash of the bytes (D21).

pub mod doc;
pub mod store;
pub mod watch;
