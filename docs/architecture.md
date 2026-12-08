# Architecture

This document describes how Bitrade is structured, where the process
boundaries are, and how a request flows through the system. For the file
layout see [Project structure](project-structure.md).

## Overview

| Aspect | Choice |
| --- | --- |
| Language | Rust, one Cargo workspace with four crates |
| RPC | gRPC with `tonic` |
| Persistence | PostgreSQL with `diesel` and an `r2d2` connection pool |
| Deployment | Docker and Docker Compose |
| Domain | Spot markets, orders, trades, wallets, fee treasury, market statistics |

```
            gRPC :50020                      gRPC :50021
                │                                 │
        ┌───────▼────────┐               ┌────────▼───────┐
        │     engine     │               │     query      │
        │ (bin: bitrade) │               │(bin: spot-query)│
        └───────┬────────┘               └────────┬───────┘
                │        ┌──────────────┐         │
                └───────►│   database   │◄────────┘
                         │   (library)  │
                         └──────┬───────┘
                                │
                         ┌──────▼───────┐
                         │  PostgreSQL  │
                         └──────────────┘

        common (library) is used by all three crates
```

## Crates

### `common`

Helpers with no domain knowledge: `pagination` (`Pagination`,
`Paginated<T>`) and `utils` (timestamps, UUIDs, decimal helpers).

### `database`

Owns the schema, the migrations and every SQL query.

- `schema` and `models`: Diesel table definitions and row types.
- `provider`: reader and writer traits per table, combined into
  `ReadDatabaseProvider`, `WriteDatabaseProvider` and `DatabaseProvider`.
- `repository`: the `Repository` struct, which implements those traits on
  top of the connection pool.

The other crates depend on the traits, not on `Repository`, so the engine
can be tested against an in-memory implementation.

### `engine`

The write side: order book, matching, market lifecycle, wallet operations
and the trading gRPC API.

- `grpc`: tonic server, the `SpotService` implementation, and conversions
  between proto messages and domain types.
- `validation`: request checks at the gRPC boundary.
- `market`: `Market` owns one order book on a dedicated thread;
  `MarketManager` holds all markets by id.
- `order_book`: `OrderBook` with bid and ask heaps, matching, depth
  tracking and a console logger.
- `models`: `TradeOrder` and `MatchedTrade`.
- `wallet`: `WalletService` for deposits, withdrawals and balance reads.

### `query`

The read side: a gRPC service that maps requests to repository reads and
rows to proto messages (`adapter`). It never writes.

## Process boundaries

`engine` and `query` are separate binaries. They share the database and
nothing else, so they can be deployed and scaled independently. Only one
engine instance may run per database, because the order book lives in the
engine's memory.

## Write path: placing an order

1. A client calls `AddOrder` on the engine.
2. `validation` checks the request; `grpc::helper` converts it to a
   `TradeOrder` with a new UUID.
3. `MarketManager` finds the `Market` and submits a task to its channel.
   The gRPC handler waits for the result.
4. The market's worker thread runs the task against its `OrderBook`:
   1. The order is inserted and the user's funds are locked.
   2. The order is matched against the opposite heap in price-time order.
   3. Each match is settled in one database transaction: both orders, both
      wallets, the fee treasury and a new trade row.
   4. Any unfilled remainder of a limit order rests in the book; the
      remainder of a market order is cancelled.
5. The resulting trades are returned to the client.

The database is written synchronously inside the matching loop. The book in
memory is a cache of the open orders in the database and is rebuilt from the
`orders` table when a market is created in the process.

## Threading model

- The gRPC layer runs on the Tokio runtime.
- Each market has one OS thread that owns its `OrderBook` exclusively.
  Work reaches it as boxed closures over a `crossbeam` channel, so the book
  needs no locks.
- A market processes tasks only while it is started (`StartMarket`).

## Read path

1. A client calls a method on the query service, for example `ListOrders`.
2. The service builds a filter and a `Pagination` from the request.
3. The repository runs the Diesel query and returns rows.
4. `adapter` converts the rows to proto messages.

## Error handling

Internal errors use `anyhow` and are mapped to `Status::internal` at the
gRPC boundary; invalid input maps to `Status::invalid_argument` and missing
rows to `Status::not_found`.

## Extending the system

**New read endpoint**

1. Add the RPC and messages to `crates/query/proto/spot_query.proto`.
2. Add the repository method and its trait in `crates/database`.
3. Implement the RPC in `crates/query/src/service.rs`.

**New engine feature**

1. Add the RPC and messages to `crates/engine/proto/spot.proto`.
2. Implement the logic in `order_book` or `market`.
3. Persist through a `database` provider trait.

## Limitations

The current implementation is a prototype with known correctness,
concurrency and security gaps. It is not ready for real funds.
