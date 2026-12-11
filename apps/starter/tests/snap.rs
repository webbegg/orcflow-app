//! A `--snap` run of Starter, every scene, writes nothing of the user's: its data folder stays
//! empty (`sleipnir_shell::testing::golden::snap_writes_nothing`).

#[test]
fn snap_writes_nothing_starter() {
    sleipnir_shell::testing::golden::snap_writes_nothing(&sleipnir_starter::DEF, env!("CARGO_BIN_EXE_starter"));
}
