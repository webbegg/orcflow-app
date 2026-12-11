//! The `terminal` scene (S12): a session view with a terminal over its transcript, on canned
//! bytes, so `--snap` and the golden show it with no server and no process (`Terminal::canned`
//! parses on the spot, so the picture is the same every time).

use sleipnir_shell::App;
use sleipnir_terminal::Terminal;

use super::hub::{Kind, Term};
use crate::session;
use crate::state::STATE;

/// What the shell in the scene printed: a prompt, a git status, a test run, a prompt waiting.
pub const BYTES: &str = "\x1b[1;32mada@devflow\x1b[0m \x1b[1;34m~/worktrees/export-csv/t01\x1b[0m $ git status -sb\r\n\
## devflow/export-csv/t01\r\n\
\x1b[31m M\x1b[0m src/export.rs\r\n\
\x1b[32mA \x1b[0m tests/export.rs\r\n\
\x1b[1;32mada@devflow\x1b[0m \x1b[1;34m~/worktrees/export-csv/t01\x1b[0m $ cargo test export\r\n\
\x1b[1;32m   Compiling\x1b[0m export v0.1.0\r\n\
\x1b[1;32m    Finished\x1b[0m `test` profile [unoptimized + debuginfo] target(s) in 0.84s\r\n\
\x1b[1;32m     Running\x1b[0m unittests src/lib.rs\r\n\
\r\n\
running 3 tests\r\n\
test export::tests::empty_file ... \x1b[32mok\x1b[0m\r\n\
test export::tests::quotes_commas ... \x1b[32mok\x1b[0m\r\n\
test export::tests::utf8_header ... \x1b[32mok\x1b[0m\r\n\
\r\n\
test result: \x1b[32mok\x1b[0m. 3 passed; 0 failed; 0 ignored\r\n\
\x1b[1;32mada@devflow\x1b[0m \x1b[1;34m~/worktrees/export-csv/t01\x1b[0m $ ";

/// The session view of the `session` scene, with a shell showing [`BYTES`] over its transcript.
pub fn shell(s: &mut App) {
    session::scenes::done(s);
    let terms = &mut s.kernel.slots.get_mut(&STATE).terminals;
    terms.add(Term::new(Kind::Shell, "scene", None, Terminal::canned(BYTES.as_bytes(), 80, 24)));
}
