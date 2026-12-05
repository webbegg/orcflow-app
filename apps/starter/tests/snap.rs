//! A `--snap` run of Starter, every scene, writes nothing of the user's: its data folder stays
//! empty (`orcflow_shell::testing::golden::snap_writes_nothing`).

#[test]
fn snap_writes_nothing_starter() {
    orcflow_shell::testing::golden::snap_writes_nothing(&orcflow_starter::DEF, env!("CARGO_BIN_EXE_starter"));
}
