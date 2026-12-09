//! The opencode sidecar (S4), Unix only (D13): devflow's own `opencode serve` on loopback with a
//! random password, started through the shell's `Supervisor`.
//!
//! This module is the logic; the app owns the effects and the UI. It decides nothing about
//! time or threads: blocking functions ([`env::probe_env`], [`checks::run`], [`stale::end_stale`])
//! run on the app's `Worker`, and the [`policy::Policy`] is pure. The app's start function
//! (called once by the INGEST tick when the live gate passes) goes:
//!
//! 1. `config::load(data_dir)`, `env::live_env(env::probe_env(&ProbeCmd::login_shell(shell),
//!    PROBE_TIMEOUT), env::process_env())`;
//! 2. `checks::run(..)`: a [`checks::Problem`] is a `StatePage`, and nothing starts;
//! 3. `stale::end_stale(data_dir)`;
//! 4. `policy::Policy::start(now)` and each [`policy::Action::Spawn`]: `serve::free_port()`,
//!    `serve::spec(..)` into `Supervisor::spawn`, then `stale::write_pid(..)` with the child's
//!    pid (its group id) and the port;
//! 5. feed the policy `answered` / `exited` / `tick` and run its actions, keeping stderr lines
//!    in a [`policy::StderrTail`];
//! 6. at close, `Supervisor::stop_all` (the `add_close` hook) and `stale::clear_pid`.

pub mod checks;
pub mod env;
mod exec;
pub mod group;
pub mod policy;
pub mod serve;
pub mod stale;
pub mod version;

#[cfg(test)]
mod tests_env;
#[cfg(test)]
mod tests_policy;
#[cfg(test)]
mod tests_serve;
#[cfg(test)]
mod tests_stale;
#[cfg(test)]
mod testutil;
