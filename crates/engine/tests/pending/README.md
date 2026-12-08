# Pending tests

Files in this directory are **not compiled**: Cargo only builds test crates
that sit directly in `tests/`.

`market_manager.rs` was written against an in-memory `DatabaseProvider` mock
(`database::mock::mock_thread_safe_persistence`) that does not exist in the
`database` crate. To revive it:

1. Add an in-memory implementation of `database::provider::DatabaseProvider`.
2. Update the imports (`bitrade::market::manager::MarketManager`,
   `common::create_order`) and stop reading the private `markets` field.
3. Call `start_market` before submitting orders.
4. Move the file up one level to `tests/market_manager.rs`.
