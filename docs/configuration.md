# Configuration

Both services are configured through environment variables. For local work,
copy `.env.example` to `.env` and export it (`set -a; source .env; set +a`);
the binaries do not read the file themselves. The Compose files set the same
variables for the containers.

## Variables read by the code

| Variable | Used by | Default | Description |
| --- | --- | --- | --- |
| `DATABASE_URL` | engine, query | engine: `postgres://postgres:mysecretpassword@localhost/postgres`; query: `postgres://postgres:mysecretpassword@postgres:5432/postgres` | PostgreSQL connection string |
| `SERVER_HOST` | engine | `[::]` | Listen address |
| `SERVER_PORT` | engine | `50020` | Listen port |
| `RUST_LOG` | engine | unset (errors only) | Log level for `env_logger`, for example `info` or `debug` |

## Present in `.env.example` but not read yet

| Variable | Status |
| --- | --- |
| `QUERY_SERVER_PORT` | The query service always listens on `[::]:50021` (`crates/query/src/main.rs`) |
| `BITRADE_DATABASE_POOL_SIZE` | The pool size is fixed at 10 in both services |

`crates/engine/src/config.rs` also defines an `AppConfig` loader
(`config/default`, `config/local`, `BITRADE_*` variables). Nothing calls it
yet; the services use the plain environment variables above.

## Secrets

The default database password in the code, `.env.example` and the Compose
files is for local development only. Set a real `DATABASE_URL` in any shared
or production environment, and keep `.env` out of version control (it is
git-ignored).
