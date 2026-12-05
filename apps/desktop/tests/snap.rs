//! A `--snap` run of Orcflow, every scene, writes nothing of the user's: its data folder stays
//! empty (`orcflow_shell::testing::golden::snap_writes_nothing`).

#[test]
fn snap_writes_nothing_desktop() {
    orcflow_shell::testing::golden::snap_writes_nothing(&orcflow_desktop::DEF, env!("CARGO_BIN_EXE_orcflow"));
}
