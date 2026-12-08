# Bitrade

Bitrade is a spot-trading matching engine written in Rust. It matches limit
and market orders with price-time priority, settles trades in PostgreSQL,
and exposes trading and query APIs over gRPC.

> **Status: prototype.** Not ready for real funds.

## Features

- Limit and market order matching, one order book per market
- Trade settlement with maker and taker fees in a single database transaction
- Wallets with available and locked balances; deposit and withdraw
- Order cancellation, per order and per market
- Separate read-only query service for markets, orders, trades and wallets

## Quick start

With Docker and Docker Compose installed:

```bash
git clone https://github.com/pouladzade/bitrade.git bitrade
cd bitrade
scripts/dev.sh dev
```

This starts PostgreSQL (5432), the engine (50020) and the query service
(50021) with hot reloading, and runs the database migrations.

To build and run from source, see [Getting started](docs/getting-started.md).

## Repository layout

```
bitrade/
├── crates/
│   ├── engine/     # Matching engine and trading gRPC API (binary: bitrade)
│   ├── query/      # Read-only gRPC API (binary: spot-query)
│   ├── database/   # Diesel schema, migrations, models and repository
│   └── common/     # Shared helpers
├── docker/         # Dockerfiles
├── docs/           # Documentation
└── scripts/        # Development, migration and smoke-test scripts
```

Details are in [Project structure](docs/project-structure.md).

## Documentation

| Document | What it covers |
| --- | --- |
| [Getting started](docs/getting-started.md) | Prerequisites, Docker, running from source |
| [Project structure](docs/project-structure.md) | Where everything lives |
| [Architecture](docs/architecture.md) | Crates, request flow, threading model |
| [API reference](docs/api.md) | gRPC services and methods |
| [Configuration](docs/configuration.md) | Environment variables |
| [Database](docs/database.md) | Schema and migrations |
| [Deployment](docs/deployment.md) | Docker images and Compose stacks |
| [CI](docs/ci.md) | GitHub Actions workflows |

## Development

```bash
cargo build --workspace
cargo test --workspace
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Licensed under the [Apache License 2.0](LICENSE).
