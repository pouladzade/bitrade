# CI

This project uses GitHub Actions for continuous integration. The workflows
live in [`.github/workflows`](../.github/workflows).

## Workflows

### 1. CI (`ci.yml`)

Main continuous integration workflow that runs on every push and pull request.

**Jobs:**

- **Build and Test**: Compiles the project, runs tests, and performs code quality checks
- **Security Audit**: Runs `cargo audit`. It fails on any vulnerability, so a new advisory turns the check red. Three unmaintained-crate warnings (`chrono`, `humantime`, `pin-utils`) have no fix and do not fail it
- **Dependency Updates**: Prints the `cargo outdated` report. Informational: the job is marked `continue-on-error`, so newer releases never fail a pull request

**Features:**

- PostgreSQL service container for database tests
- Rust toolchain caching for faster builds
- Code formatting and linting checks (Clippy with `-D warnings`). The only `#[allow]`s are `clippy::result_large_err` on the two tonic-generated modules and `clippy::too_many_arguments` on `execute_limit_trade` (until it takes a request struct)
- Release build verification

### 2. Database (`database.yml`)

Handles database migrations and schema validation.

**Triggers:**

- Changes under `crates/database/migrations/`
- Changes under `crates/database/src/`
- Changes to `Cargo.toml` or `Cargo.lock`

**Jobs:**

- **Database Migrations**: Runs migrations, validates schema, and tests rollback

### 3. Code Quality (`code-quality.yml`)

Performs code quality checks. Installs `protobuf-compiler`, `libpq-dev` and `pkg-config` first, because the build scripts need them.

**Checks:**

- Code formatting with `rustfmt`
- Linting with `clippy`
- Dead code detection
- Workspace structure validation (`crates/*`, `docs/`, `scripts/`)
- TODO/FIXME comment detection

## Local Development

To run the same checks locally (rustup picks up the toolchain pinned in `rust-toolchain.toml`; run `rustup toolchain install` once to fetch it):

```bash
# Install required tools
cargo install cargo-audit cargo-outdated

# Format code
cargo fmt --all

# Run linter
cargo clippy --all-targets --all-features -- -D warnings

# Run tests
cargo test

# Check for security vulnerabilities
cargo audit

# Check for outdated dependencies
cargo outdated
```

## Environment Variables

The CI workflows use the following environment variables:

- `DATABASE_URL`: PostgreSQL connection string for tests
- `CARGO_TERM_COLOR`: Enables colored output for Cargo

## Dependencies

The CI system automatically installs:

- The Rust toolchain pinned in `rust-toolchain.toml` (1.100.1), installed with `rustup show active-toolchain || rustup toolchain install`
- `protobuf-compiler`
- `libpq-dev`
- `pkg-config`
- PostgreSQL 16 (as service container)

## Caching

The CI uses GitHub Actions caching to speed up builds:

- Rust dependencies (`~/.cargo/registry`, `~/.cargo/git`)
- Build artifacts (`target/`)

## Branch Protection

Branch protection is not enabled yet; the repository owner decides when. Consider rules for the `main` branch (there is no `develop` branch):

Recommended settings:

- Require status checks to pass before merging
- Require branches to be up to date before merging
- Require pull request reviews
- Restrict pushes to matching branches

## Troubleshooting

### Common Issues

1. **Build failures due to missing dependencies**

   - Ensure all system dependencies are installed
   - Check that PostgreSQL service is running

2. **Test failures**

   - Verify database connection string
   - Check that migrations have been run

3. **Formatting issues**

   - Run `cargo fmt --all` locally
   - Check for trailing whitespace

4. **Clippy warnings**
   - Address all warnings before pushing
   - Use `cargo clippy --fix` for auto-fixable issues

### Debugging

To debug CI issues:

1. Check the workflow logs in GitHub Actions
2. Reproduce the issue locally
3. Test with the same environment (Ubuntu latest)
4. Verify all dependencies are correctly specified
