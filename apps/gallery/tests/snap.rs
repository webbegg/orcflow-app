//! A `--snap` run of Gallery, every scene, writes nothing of the user's: its data folder stays
//! empty (`orcflow_shell::testing::golden::snap_writes_nothing`).

#[test]
fn snap_writes_nothing_gallery() {
    orcflow_shell::testing::golden::snap_writes_nothing(&orcflow_gallery::DEF, env!("CARGO_BIN_EXE_gallery"));
}
