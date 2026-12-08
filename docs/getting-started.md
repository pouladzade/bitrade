# Getting started

## Prerequisites

| Tool | Version | Needed for |
| --- | --- | --- |
| Rust | 1.100.1 (pinned in `rust-toolchain.toml`; `rust-version` is 1.100) | Building from source. `rustup toolchain install` in the checkout fetches the pinned version with `rustfmt` and `clippy` |
| `protoc` (protobuf compiler) | any recent | Building from source (the gRPC code is generated at build time) |
| `libpq` development package | any recent | Building from source (Diesel's PostgreSQL driver) |
| PostgreSQL | 15 or newer | Running from source |
| Diesel CLI | 2.x | Running migrations (the `diesel` library is 2.3) |
| Docker with Compose | any recent | The Docker workflow |

Installing the system packages:

| OS | Command |
| --- | --- |
| Ubuntu / Debian | `sudo apt install protobuf-compiler libpq-dev pkg-config` |
| Fedora | `sudo dnf install protobuf-compiler postgresql-devel` |
| Arch Linux | `sudo pacman -S protobuf postgresql-libs` |
| macOS (Homebrew) | `brew install protobuf postgresql` |

Installing the Diesel CLI:

```bash
cargo install diesel_cli --no-default-features --features postgres
```

## Option 1: Docker Compose

Development stack, with hot reloading through `cargo-watch`:

```bash
scripts/dev.sh dev
```

Production-style stack, with release binaries:

```bash
scripts/dev.sh prod
```

Both start PostgreSQL on port 5432, the engine on 50020 and the query service
on 50021, then run the migrations. `scripts/dev.sh prod` runs the migrations
from the host, so it needs the Diesel CLI installed locally.

Check that everything is up:

```bash
scripts/test_services.sh
```

## Option 2: from source

1. Create your environment file, adjust `DATABASE_URL` if needed, and export
   it. The binaries do not load `.env` themselves:

   ```bash
   cp .env.example .env
   set -a; source .env; set +a
   ```

2. Run the migrations against a running PostgreSQL:

   ```bash
   cd crates/database
   diesel migration run
   ```

3. Start the services, each in its own terminal:

   ```bash
   cargo run --bin bitrade      # engine, port 50020
   cargo run --bin spot-query   # query service, port 50021
   ```

## First trade

All calls below go to the engine (`spot.SpotService`); see the
[API reference](api.md) for the fields.

1. `CreateMarket` — for example `BTC-USD` with base `BTC` and quote `USD`.
2. `StartMarket` — a market accepts orders only after it has been started.
   This is also required again after every engine restart.
3. `Deposit` — fund the buyer with the quote asset and the seller with the
   base asset.
4. `AddOrder` — place a `SELL` and a crossing `BUY` from two different users.

## Day-to-day commands

```bash
cargo build --workspace
cargo test --workspace
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

To enable the Git hooks that run these checks:

```bash
git config core.hooksPath .githooks
```
