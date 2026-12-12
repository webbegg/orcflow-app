# Contributing to Sleipnir

Sleipnir is a personal project. Issues are welcome; pull requests from outside are not accepted
(the repository only lets collaborators open them). If you have a fix in mind, describe it in an
issue, with the code if it helps, and it can land from there. Issues and discussion here follow
the [Code of Conduct](CODE_OF_CONDUCT.md).

## Filing an issue

- **A bug?** Use the bug report form. Include the smallest steps or code that show it, the
  commit (`git rev-parse --short HEAD`) and your platform. For anything visual, a scene drawn
  with `cargo run -p <app> -- --snap out.png --scene <name>` says more than a description.
- **A component, block, shell feature or plugin API you need?** Use the feature request form,
  and say what you are building and where Sleipnir gets in the way.
- **A bug in Rune itself?** If it reproduces in [Rune](https://github.com/anomalyco/rune)
  without Sleipnir, report it there with a minimal repro.
- **A security problem?** Never in a public issue: see [SECURITY.md](SECURITY.md).

## Building it locally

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

`scripts/check` stops at the first failing stage:

| Exit | Stage | Fix |
| --- | --- | --- |
| 10 | format | `cargo fmt --all` |
| 13 | file size | split the file: source files stay under 1,500 counted lines (code, not tests, blanks or comments) |
| 14 | Rune pin | every Rune entry uses the one `rev` (see `docs/rune-pin.md`) |
| 11 | clippy (`-D warnings`) | no `unwrap`/`expect` outside tests, no `unsafe` |
| 15 | rustdoc (`-D warnings`) | fix the broken intra-doc link |
| 12 | tests | |

Golden images are drawn on a Mac with a GPU (CI skips them);
`SLEIPNIR_UPDATE_GOLDENS=1 scripts/check goldens` redraws them.

## Conventions

The full list is in [AGENTS.md](AGENTS.md); it is written for coding agents but explains how the
code is laid out for anyone reading it. The design system's rules (tokens only, six type sizes,
the spacing scale, one accent per screen) are in [docs/ui-library.md](docs/ui-library.md).

## License

Sleipnir is [MIT](LICENSE) licensed.
