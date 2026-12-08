# API reference

Both services speak gRPC. The `.proto` files are the source of truth:

| Service | Default address | Proto file | gRPC service |
| --- | --- | --- | --- |
| Engine | `[::]:50020` | [`crates/engine/proto/spot.proto`](../crates/engine/proto/spot.proto) | `spot.SpotService` |
| Query | `[::]:50021` | [`crates/query/proto/spot_query.proto`](../crates/query/proto/spot_query.proto) | `spot_query.SpotQueryService` |

Decimal values (prices, amounts, fees) are sent as strings.

Neither service authenticates callers.

## Engine: `spot.SpotService`

### Markets

| Method | Purpose |
| --- | --- |
| `CreateMarket` | Create a trading pair from `market_id`, `base_asset`, `quote_asset` and default fees |
| `StartMarket` | Start accepting orders for a market |
| `StopMarket` | Stop accepting orders for a market |

### Orders

| Method | Purpose |
| --- | --- |
| `AddOrder` | Place a `LIMIT` or `MARKET` order on the `BUY` or `SELL` side; returns the trades it produced |
| `CancelOrder` | Cancel one order by `market_id` and `order_id` |
| `CancelAllOrders` | Cancel every open order in a market |

`AddOrder` validation: `price` and `base_amount` must be positive, and
`quote_amount`, when given, must equal `price × base_amount`.

### Wallets

| Method | Purpose |
| --- | --- |
| `Deposit` | Credit a user's available balance |
| `Withdraw` | Debit a user's available balance |
| `GetBalance` | Read a user's available balance for one asset |

## Query: `spot_query.SpotQueryService`

Read-only access to the same database.

| Area | Methods |
| --- | --- |
| Markets | `GetMarket`, `ListMarkets`, `GetMarketStats` |
| Orders | `GetOrder`, `ListOrders` |
| Trades | `ListTrades`, `GetUserTrades` |
| Wallets | `GetWallet`, `ListWallets` |
| Fees | `GetFeeTreasury` |

The `List*` methods take a filter and a pagination message (`limit`,
`offset`, optional ordering) and return the items with `total_count`,
`has_more` and `next_offset`.

## Calling the services

With [`grpcurl`](https://github.com/fullstorydev/grpcurl), using the proto
file because server reflection is not enabled:

```bash
grpcurl -plaintext \
  -import-path crates/engine/proto -proto spot.proto \
  -d '{"market_id":"BTC-USD","base_asset":"BTC","quote_asset":"USD","default_maker_fee":"0.001","default_taker_fee":"0.002"}' \
  localhost:50020 spot.SpotService/CreateMarket
```
