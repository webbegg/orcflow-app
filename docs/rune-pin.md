# Bumping Rune

Orcflow pins Rune (`https://github.com/anomalyco/rune`) to one commit, the same `rev` on every
entry in the root `Cargo.toml`: the dependencies and the `[patch.crates-io]` forks Rune ships.
`scripts/check-rune-pin.py` (run by `scripts/check`) fails when they disagree, or when
`Cargo.lock` is locked to another commit.

A bump is its own PR, with nothing else in it.

1. Pick the new commit (full SHA) on Rune's `main`.
2. Replace the old `rev` on **every** `anomalyco/rune` line of `Cargo.toml`.
3. `cargo update -p rune` (the other Rune packages follow the same source), then confirm
   `python3 scripts/check-rune-pin.py` passes.
4. Read Rune's `CHANGELOG.md` between the two revs (`git log -p <old>..<new> -- CHANGELOG.md`
   in a Rune checkout, or the copy under `~/.cargo/git/checkouts/rune-*/<short-rev>/`), and
   note in the PR body what changes for Orcflow.
5. Run `scripts/check` and fix what breaks. When Rune is wrong rather than Orcflow, report it
   upstream with a minimal repro.
6. Update the golden images if rendering changed on purpose (once goldens exist): look at
   every changed image before committing them.

## Re-check on each bump

Things Orcflow uses that Rune doesn't promise to keep:

- (none yet)
