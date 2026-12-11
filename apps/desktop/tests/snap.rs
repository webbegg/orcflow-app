//! A `--snap` run of Sleipnir, every scene, writes nothing of the user's: its data folder stays
//! empty (`sleipnir_shell::testing::golden::snap_writes_nothing`).

#[test]
fn snap_writes_nothing_desktop() {
    sleipnir_shell::testing::golden::snap_writes_nothing(&sleipnir_desktop::DEF, env!("CARGO_BIN_EXE_sleipnir"));
}
