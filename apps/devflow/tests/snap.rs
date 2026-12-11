//! A `--snap` run of Devflow, every scene, writes nothing of the user's: its data folder stays
//! empty (`sleipnir_shell::testing::golden::snap_writes_nothing`).

#[test]
fn snap_writes_nothing_devflow() {
    sleipnir_shell::testing::golden::snap_writes_nothing(&sleipnir_devflow::DEF, env!("CARGO_BIN_EXE_devflow"));
}
