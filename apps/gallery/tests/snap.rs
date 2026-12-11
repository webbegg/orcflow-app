//! A `--snap` run of Gallery, every scene, writes nothing of the user's: its data folder stays
//! empty (`sleipnir_shell::testing::golden::snap_writes_nothing`).

#[test]
fn snap_writes_nothing_gallery() {
    sleipnir_shell::testing::golden::snap_writes_nothing(&sleipnir_gallery::DEF, env!("CARGO_BIN_EXE_gallery"));
}
