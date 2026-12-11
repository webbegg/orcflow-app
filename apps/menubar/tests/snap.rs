//! A `--snap` run of Menubar, every scene, writes nothing of the user's: its data folder stays
//! empty (`sleipnir_shell::testing::golden::snap_writes_nothing`).

#[test]
fn snap_writes_nothing_menubar() {
    sleipnir_shell::testing::golden::snap_writes_nothing(&sleipnir_menubar::DEF, env!("CARGO_BIN_EXE_menubar"));
}
