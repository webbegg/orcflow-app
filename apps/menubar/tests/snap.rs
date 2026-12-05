//! A `--snap` run of Menubar, every scene, writes nothing of the user's: its data folder stays
//! empty (`orcflow_shell::testing::golden::snap_writes_nothing`).

#[test]
fn snap_writes_nothing_menubar() {
    orcflow_shell::testing::golden::snap_writes_nothing(&orcflow_menubar::DEF, env!("CARGO_BIN_EXE_menubar"));
}
