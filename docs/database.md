# Database

Bitrade stores all state in PostgreSQL through [Diesel](https://diesel.rs).
The `database` crate owns the schema, the migrations and all queries.

## Tables

| Table | Contents |
| --- | --- |
| `markets` | Trading pairs, default fees, precision and status |
| `orders` | Every order with its filled and remaining amounts and status |
| `trades` | Executed trades with both sides and their fees |
| `wallets` | Per-user, per-asset available and locked balances |
| `market_stats` | 24-hour high, low, volume and last price |
| `fee_treasury` | Collected fees per market and asset |

The full definition is in
[`crates/database/migrations`](../crates/database/migrations).

## Layout

| Path | Role |
| --- | --- |
| `crates/database/diesel.toml` | Diesel CLI configuration |
| `crates/database/migrations/` | One directory per migration with `up.sql` and `down.sql` |
| `crates/database/src/schema.rs` | Generated table definitions |
| `crates/database/src/models.rs` | Row structs and enums |
| `crates/database/src/repository/` | Query implementations |

## Migrations

Diesel CLI commands run from `crates/database`, with `DATABASE_URL` set:

```bash
cd crates/database
diesel migration run            # apply pending migrations
diesel migration revert         # undo the latest one
diesel migration list           # show status
diesel migration generate name  # create a new migration
```

Running a migration regenerates `src/schema.rs`. Commit that file together
with the migration.

For the Docker stacks, use the wrapper script from anywhere in the
repository:

```bash
scripts/migrate.sh dev      # inside the development container
scripts/migrate.sh prod     # from the host against the production-style stack
scripts/migrate.sh status
scripts/migrate.sh reset    # drops all data, asks for confirmation
```

## Adding a table or column

1. `diesel migration generate <name>` and write `up.sql` and `down.sql`.
2. `diesel migration run`, then check that `revert` followed by `run` works.
3. Add or update the structs in `src/models.rs`.
4. Add the queries in `src/repository/` and expose them through a trait in
   `src/provider.rs`.
