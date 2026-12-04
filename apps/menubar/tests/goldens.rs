//! Menubar's golden images: its start and every scene, dark and light
//! (`orcflow_shell::testing::golden`). `ORCFLOW_UPDATE_GOLDENS=1 scripts/check goldens` rewrites
//! them after a change to what it draws.

use std::path::Path;

use orcflow_menubar::DEF;
use orcflow_shell::testing::golden::goldens;

#[test]
fn goldens_menubar() {
    goldens(&DEF, Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden")));
}
