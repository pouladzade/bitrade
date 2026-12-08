# How to contribute

Thank you for considering to help out with the source code!
Please read this document before you start working on the project.

## Before you start

- [Getting started](docs/getting-started.md) explains how to build and run
  the project.
- [Project structure](docs/project-structure.md) explains where code,
  documentation and scripts belong.

## Code style

We use rustfmt with its default settings to format the code. Run `cargo fmt --all` before committing.

## Checks

The toolchain is pinned in `rust-toolchain.toml`; run `rustup toolchain install` once in the checkout so that local checks use the same compiler as CI. Run these before opening a pull request:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

Engine tests run against `database::memory::InMemoryDb`, an in-memory
`DatabaseProvider` enabled by the `test-support` feature, so they need no
PostgreSQL. A test that describes the correct behaviour of a known audit
finding is marked `#[ignore = "COR-xx: ..."]`; run those with
`cargo test -- --ignored` and remove the `ignore` in the pull request that
fixes the bug.

The Git hooks in `.githooks` run them for you:

```bash
git config core.hooksPath .githooks
```

## Documentation

Documentation lives in `docs/`. Update it in the same pull request when you
change behaviour, configuration, the API or the repository layout.
