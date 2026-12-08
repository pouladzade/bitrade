# Deployment

Bitrade ships as one Docker image that contains both binaries. The Compose
files at the repository root run it together with PostgreSQL.

> The default credentials and the unauthenticated gRPC endpoints make these
> stacks suitable for development and testing only. Do not expose them.

## Images

| File | Purpose |
| --- | --- |
| `docker/Dockerfile` | Multi-stage release build; final image is `debian:bookworm-slim`, runs as the non-root user `bitrade`, contains `/app/bitrade` and `/app/query` |
| `docker/Dockerfile.dev` | Development image with `cargo-watch` and the Diesel CLI; the source tree is mounted as a volume |

Both are built with the repository root as the build context.

## Stacks

| Compose file | Services | Ports |
| --- | --- | --- |
| `docker-compose.yml` | `postgres`, `bitrade-engine`, `bitrade-query` | 5432, 50020, 50021 |
| `docker-compose.dev.yml` | `postgres`, `bitrade-engine-dev`, `bitrade-query-dev` | 5432, 50020, 50021 |

## Operating the production-style stack

```bash
docker compose up --build -d     # start
scripts/migrate.sh prod          # apply migrations (needs the Diesel CLI on the host)
scripts/test_services.sh         # smoke test
docker compose logs -f           # follow logs
docker compose down              # stop; add -v to delete the database volume
```

`scripts/dev.sh prod` does the first two steps in one go.

## After the engine starts

Markets are loaded from the database in a stopped state. Call `StartMarket`
for each market after every engine start before sending orders.

## Troubleshooting

| Symptom | Check |
| --- | --- |
| A service keeps restarting | `docker compose logs <service>`; usually the database is unreachable or migrations have not been run |
| `diesel: command not found` | Install the Diesel CLI, or use `scripts/migrate.sh dev` with the development stack |
| Orders fail with `Cannot submit task while market is stopped` | Call `StartMarket` |
| Code changes are not picked up in the development stack | `docker compose -f docker-compose.dev.yml logs -f bitrade-engine-dev` to see the `cargo-watch` output |
