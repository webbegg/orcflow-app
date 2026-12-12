# Contributing to Sleipnir

Thanks for wanting to help. Bug reports, small fixes, docs, gallery pages and tests on
platforms other than macOS are all welcome. Everyone taking part follows the
[Code of Conduct](CODE_OF_CONDUCT.md).

## Before you start

- **Small fix?** Open a pull request.
- **New component, API change or anything large?** Open an issue first, so we agree on the
  shape before you spend time on it.
- **A bug in Rune itself?** Report it to [Rune](https://github.com/anomalyco/rune) with a
  minimal repro. We don't work around Rune here unless it can't wait, and then the workaround
  names the upstream issue.

## Setup

You need macOS, [rustup](https://rustup.rs) and Python 3. The toolchain is pinned in
`rust-toolchain.toml` and installs itself. [cargo-nextest](https://nexte.st) is optional and
gives tests per-test timeouts:

```sh
cargo install cargo-nextest --locked
```

Then:

```sh
cargo run -p sleipnir-gallery   # see every component
scripts/check                  # what CI runs (CI skips goldens and also runs the scripts' own tests)
```

## Making a change

1. Branch from `main` as `type/short-desc`, such as `fix/settings-store` or `feat/tabs-overflow`.
2. Write a test that fails without your change, where one can. Name it so `scripts/check <filter>`
   picks it out.
3. Run `scripts/check` before every commit. It stops at the first failing stage:

   | Exit | Stage | Fix |
   | --- | --- | --- |
   | 10 | format | `cargo fmt --all` |
   | 13 | file size | split the file: source files stay under 1,500 counted lines (code, not tests, blanks or comments) |
   | 14 | Rune pin | every Rune entry uses the one `rev` (see `docs/rune-pin.md`) |
   | 11 | clippy (`-D warnings`) | no `unwrap`/`expect` outside tests, no `unsafe` |
   | 15 | rustdoc (`-D warnings`) | fix the broken intra-doc link |
   | 12 | tests | |

4. If your change alters what a window draws, update its goldens in the same PR and look at
   every changed image:

   ```sh
   SLEIPNIR_UPDATE_GOLDENS=1 scripts/check goldens
   ```

   Goldens are drawn on a Mac with a GPU; CI skips them.

5. One finished unit per commit, with a message that says why. Open a pull request against
   `main` and fill in the template.

## Conventions

The full list is in [AGENTS.md](AGENTS.md); it is written for coding agents but applies to
everyone. The design system's rules (tokens only, six type sizes, the spacing scale, one accent
per screen) are in [docs/ui-library.md](docs/ui-library.md). A new component also gets a gallery
page, so its goldens show every change to it.

## License

By contributing you agree that your contributions are licensed under the [MIT License](LICENSE).
