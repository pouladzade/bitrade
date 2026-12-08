//! Scenario tests of the order book against an in-memory database.
//!
//! Each test builds a market, funds some users, submits orders through
//! `OrderBook::add_order` and checks the returned trades, the stored orders
//! and the wallets. Tests marked `#[ignore]` describe the correct behaviour
//! of a known bug from the project audit; they fail today and are run with
//! `cargo test -- --ignored`. Remove the `ignore` when the bug is fixed.

use bigdecimal::BigDecimal;
use bitrade::models::trade_order::{OrderSide, OrderType, TradeOrder};
use bitrade::order_book::OrderBook;
use database::memory::InMemoryDb;
use database::models::{OrderStatus, TimeInForce};
use std::str::FromStr;
use std::sync::Arc;

const MARKET: &str = "BTC-USDT";

fn dec(value: &str) -> BigDecimal {
    BigDecimal::from_str(value).unwrap()
}

/// A market with the book on top of it. Users are funded with 1000 BTC and
/// 1,000,000 USDT unless a test says otherwise.
fn setup(users: &[&str]) -> (Arc<InMemoryDb>, OrderBook<InMemoryDb>) {
    let db = Arc::new(InMemoryDb::new());
    db.add_market(MARKET, "BTC", "USDT");
    for user in users {
        db.fund(user, "BTC", "1000");
        db.fund(user, "USDT", "1000000");
    }
    let book = OrderBook::new(
        db.clone(),
        "BTC".to_string(),
        MARKET.to_string(),
        "USDT".to_string(),
    );
    (db, book)
}

struct Spec {
    user: &'static str,
    side: OrderSide,
    order_type: OrderType,
    price: &'static str,
    base: &'static str,
    time: i64,
    maker_fee: &'static str,
    taker_fee: &'static str,
}

fn limit(user: &'static str, side: OrderSide, price: &'static str, base: &'static str) -> Spec {
    Spec {
        user,
        side,
        order_type: OrderType::Limit,
        price,
        base,
        time: 1_000,
        maker_fee: "0",
        taker_fee: "0",
    }
}

impl Spec {
    fn at(mut self, time: i64) -> Self {
        self.time = time;
        self
    }

    fn fees(mut self, maker: &'static str, taker: &'static str) -> Self {
        self.maker_fee = maker;
        self.taker_fee = taker;
        self
    }

    fn market(mut self) -> Self {
        self.order_type = OrderType::Market;
        self
    }

    fn build(self) -> TradeOrder {
        let base = dec(self.base);
        let quote = dec(self.price) * &base;
        TradeOrder {
            id: common::utils::get_uuid_string(),
            market_id: MARKET.to_string(),
            order_type: self.order_type,
            side: self.side,
            user_id: self.user.to_string(),
            price: dec(self.price),
            base_amount: base.clone(),
            quote_amount: quote.clone(),
            maker_fee: dec(self.maker_fee),
            taker_fee: dec(self.taker_fee),
            create_time: self.time,
            remained_base: base,
            remained_quote: quote,
            filled_base: dec("0"),
            filled_quote: dec("0"),
            filled_fee: dec("0"),
            update_time: self.time,
            client_order_id: None,
            expires_at: None,
            post_only: Some(false),
            time_in_force: Some(TimeInForce::GTC),
            status: OrderStatus::Open,
        }
    }
}

fn status(db: &InMemoryDb, order_id: &str) -> String {
    db.order(order_id).expect("order is stored").status
}

fn available(db: &InMemoryDb, user: &str, asset: &str) -> BigDecimal {
    db.wallet(user, asset).expect("wallet exists").available
}

fn locked(db: &InMemoryDb, user: &str, asset: &str) -> BigDecimal {
    db.wallet(user, asset).expect("wallet exists").locked
}

#[test]
fn resting_limit_buy_locks_its_quote_funds() {
    let (db, mut book) = setup(&["alice"]);
    let order = limit("alice", OrderSide::Buy, "100", "2").build();
    let id = order.id.clone();

    let trades = book.add_order(order).unwrap();

    assert!(trades.is_empty());
    assert_eq!(status(&db, &id), "OPEN");
    assert_eq!(locked(&db, "alice", "USDT"), dec("200"));
    assert_eq!(available(&db, "alice", "USDT"), dec("999800"));
    assert_eq!(book.get_order_by_id(id).unwrap().remained_base, dec("2"));
}

#[test]
fn resting_limit_sell_locks_its_base_funds() {
    let (db, mut book) = setup(&["bob"]);

    let trades = book
        .add_order(limit("bob", OrderSide::Sell, "100", "3").build())
        .unwrap();

    assert!(trades.is_empty());
    assert_eq!(locked(&db, "bob", "BTC"), dec("3"));
    assert_eq!(available(&db, "bob", "BTC"), dec("997"));
}

#[test]
fn crossing_orders_at_the_same_price_fill_both_sides() {
    let (db, mut book) = setup(&["alice", "bob"]);
    let sell = limit("bob", OrderSide::Sell, "100", "1").build();
    let buy = limit("alice", OrderSide::Buy, "100", "1").at(2_000).build();
    let (sell_id, buy_id) = (sell.id.clone(), buy.id.clone());

    book.add_order(sell).unwrap();
    let trades = book.add_order(buy).unwrap();

    assert_eq!(trades.len(), 1);
    assert_eq!(trades[0].price, dec("100"));
    assert_eq!(trades[0].base_amount, dec("1"));
    assert_eq!(trades[0].quote_amount, dec("100"));
    assert_eq!(trades[0].buyer_user_id, "alice");
    assert_eq!(trades[0].seller_user_id, "bob");
    assert_eq!(trades[0].taker_side, "BUY");
    assert_eq!(status(&db, &sell_id), "FILLED");
    assert_eq!(status(&db, &buy_id), "FILLED");

    assert_eq!(available(&db, "alice", "BTC"), dec("1001"));
    assert_eq!(available(&db, "alice", "USDT"), dec("999900"));
    assert_eq!(available(&db, "bob", "BTC"), dec("999"));
    assert_eq!(available(&db, "bob", "USDT"), dec("1000100"));
    assert_eq!(locked(&db, "alice", "USDT"), dec("0"));
    assert_eq!(locked(&db, "bob", "BTC"), dec("0"));
}

#[test]
fn trading_conserves_the_total_of_each_asset() {
    let (db, mut book) = setup(&["alice", "bob", "carol"]);
    let (btc, usdt) = (db.total_of("BTC"), db.total_of("USDT"));

    book.add_order(limit("bob", OrderSide::Sell, "100", "2").build())
        .unwrap();
    book.add_order(
        limit("carol", OrderSide::Sell, "101", "1")
            .at(2_000)
            .build(),
    )
    .unwrap();
    book.add_order(limit("alice", OrderSide::Buy, "101", "3").at(3_000).build())
        .unwrap();

    assert_eq!(db.total_of("BTC"), btc);
    assert_eq!(db.total_of("USDT"), usdt);
}

#[test]
fn orders_that_do_not_cross_both_rest() {
    let (db, mut book) = setup(&["alice", "bob"]);

    book.add_order(limit("bob", OrderSide::Sell, "101", "1").build())
        .unwrap();
    let trades = book
        .add_order(limit("alice", OrderSide::Buy, "100", "1").at(2_000).build())
        .unwrap();

    assert!(trades.is_empty());
    assert!(db.trades().is_empty());
}

#[test]
fn partial_fill_leaves_the_remainder_resting_until_it_fills() {
    let (db, mut book) = setup(&["alice", "bob", "carol"]);
    let sell = limit("bob", OrderSide::Sell, "100", "2").build();
    let sell_id = sell.id.clone();
    book.add_order(sell).unwrap();

    let first = book
        .add_order(limit("alice", OrderSide::Buy, "100", "1").at(2_000).build())
        .unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(status(&db, &sell_id), "PARTIALLY_FILLED");
    assert_eq!(db.order(&sell_id).unwrap().remained_base, dec("1"));

    let second = book
        .add_order(limit("carol", OrderSide::Buy, "100", "1").at(3_000).build())
        .unwrap();
    assert_eq!(second.len(), 1);
    assert_eq!(status(&db, &sell_id), "FILLED");
    assert_eq!(db.trades().len(), 2);
}

#[test]
fn a_large_order_sweeps_several_price_levels_best_first() {
    let (db, mut book) = setup(&["alice", "bob", "carol"]);
    book.add_order(limit("bob", OrderSide::Sell, "102", "1").build())
        .unwrap();
    book.add_order(
        limit("carol", OrderSide::Sell, "100", "1")
            .at(2_000)
            .build(),
    )
    .unwrap();

    let trades = book
        .add_order(limit("alice", OrderSide::Buy, "102", "2").at(3_000).build())
        .unwrap();

    assert_eq!(trades.len(), 2);
    assert_eq!(
        trades[0].seller_user_id, "carol",
        "the lowest ask goes first"
    );
    assert_eq!(trades[1].seller_user_id, "bob");
    assert_eq!(db.trades().len(), 2);
}

#[test]
fn at_equal_prices_the_older_resting_order_matches_first() {
    let (_db, mut book) = setup(&["alice", "bob", "carol"]);
    book.add_order(
        limit("carol", OrderSide::Sell, "100", "1")
            .at(5_000)
            .build(),
    )
    .unwrap();
    book.add_order(limit("bob", OrderSide::Sell, "100", "1").at(1_000).build())
        .unwrap();

    let trades = book
        .add_order(limit("alice", OrderSide::Buy, "100", "1").at(9_000).build())
        .unwrap();

    assert_eq!(trades.len(), 1);
    assert_eq!(trades[0].seller_user_id, "bob");
}

#[test]
fn the_taker_pays_the_fee_rate_of_its_role() {
    let (db, mut book) = setup(&["alice", "bob"]);
    // Bob rests as the maker, alice takes.
    book.add_order(
        limit("bob", OrderSide::Sell, "100", "1")
            .fees("0.001", "0.003")
            .build(),
    )
    .unwrap();
    let trades = book
        .add_order(
            limit("alice", OrderSide::Buy, "100", "1")
                .at(2_000)
                .fees("0.001", "0.002")
                .build(),
        )
        .unwrap();

    // The buyer is the taker: 0.2 % of the base amount. The seller is the
    // maker: 0.1 % of the quote amount.
    assert_eq!(trades[0].buyer_fee, dec("0.002"));
    assert_eq!(trades[0].seller_fee, dec("0.1"));
    assert_eq!(available(&db, "alice", "BTC"), dec("1000.998"));
    assert_eq!(available(&db, "bob", "USDT"), dec("1000099.9"));
}

#[test]
fn a_market_sell_fills_against_the_best_bid_at_its_price() {
    let (db, mut book) = setup(&["alice", "bob"]);
    book.add_order(limit("alice", OrderSide::Buy, "100", "1").build())
        .unwrap();

    let trades = book
        .add_order(
            limit("bob", OrderSide::Sell, "1", "1")
                .at(2_000)
                .market()
                .build(),
        )
        .unwrap();

    assert_eq!(trades.len(), 1);
    assert_eq!(trades[0].price, dec("100"));
    assert_eq!(available(&db, "bob", "USDT"), dec("1000100"));
}

#[test]
fn an_unfilled_market_remainder_is_canceled_and_its_funds_released() {
    let (db, mut book) = setup(&["alice", "bob"]);
    book.add_order(limit("alice", OrderSide::Buy, "100", "1").build())
        .unwrap();
    let market_sell = limit("bob", OrderSide::Sell, "1", "2")
        .at(2_000)
        .market()
        .build();
    let id = market_sell.id.clone();

    let trades = book.add_order(market_sell).unwrap();

    assert_eq!(trades.len(), 1);
    assert_eq!(status(&db, &id), "CANCELED");
    assert_eq!(locked(&db, "bob", "BTC"), dec("0"));
    assert_eq!(available(&db, "bob", "BTC"), dec("999"));
}

#[test]
fn cancelling_a_resting_order_releases_its_funds() {
    let (db, mut book) = setup(&["alice"]);
    let order = limit("alice", OrderSide::Buy, "100", "2").build();
    let id = order.id.clone();
    book.add_order(order).unwrap();

    book.cancel_order(id.clone()).unwrap();

    assert_eq!(status(&db, &id), "CANCELED");
    assert_eq!(locked(&db, "alice", "USDT"), dec("0"));
    assert_eq!(available(&db, "alice", "USDT"), dec("1000000"));
}

#[test]
fn cancelling_a_finished_order_is_an_error() {
    let (_db, mut book) = setup(&["alice", "bob"]);
    let sell = limit("bob", OrderSide::Sell, "100", "1").build();
    let sell_id = sell.id.clone();
    book.add_order(sell).unwrap();
    book.add_order(limit("alice", OrderSide::Buy, "100", "1").at(2_000).build())
        .unwrap();

    assert!(book.cancel_order(sell_id).is_err());
}

#[test]
fn cancel_all_orders_cancels_every_resting_order_of_the_market() {
    let (db, mut book) = setup(&["alice", "bob"]);
    let buy = limit("alice", OrderSide::Buy, "99", "1").build();
    let sell = limit("bob", OrderSide::Sell, "101", "1").at(2_000).build();
    let (buy_id, sell_id) = (buy.id.clone(), sell.id.clone());
    book.add_order(buy).unwrap();
    book.add_order(sell).unwrap();

    book.cancel_all_orders().unwrap();

    assert_eq!(status(&db, &buy_id), "CANCELED");
    assert_eq!(status(&db, &sell_id), "CANCELED");
    assert_eq!(locked(&db, "alice", "USDT"), dec("0"));
    assert_eq!(locked(&db, "bob", "BTC"), dec("0"));
}

#[test]
fn a_limit_order_without_a_positive_price_is_rejected_and_not_stored() {
    let (db, mut book) = setup(&["alice"]);
    let order = limit("alice", OrderSide::Buy, "0", "1").build();
    let id = order.id.clone();

    assert!(book.add_order(order).is_err());

    assert!(db.order(&id).is_none());
}

#[test]
fn an_order_the_user_cannot_afford_is_rejected_and_not_stored() {
    let (db, mut book) = setup(&["alice"]);
    // 2,000,000 USDT needed, 1,000,000 available.
    let order = limit("alice", OrderSide::Buy, "2000000", "1").build();
    let id = order.id.clone();

    assert!(book.add_order(order).is_err());

    assert!(db.order(&id).is_none());
    assert_eq!(available(&db, "alice", "USDT"), dec("1000000"));
}

#[test]
fn a_new_book_resumes_the_orders_that_are_still_open_in_the_database() {
    let (db, mut book) = setup(&["alice", "bob"]);
    let sell = limit("bob", OrderSide::Sell, "100", "1").build();
    let sell_id = sell.id.clone();
    book.add_order(sell).unwrap();
    drop(book); // the process restarts

    let mut restarted = OrderBook::new(
        db.clone(),
        "BTC".to_string(),
        MARKET.to_string(),
        "USDT".to_string(),
    );
    let trades = restarted
        .add_order(limit("alice", OrderSide::Buy, "100", "1").at(2_000).build())
        .unwrap();

    assert_eq!(trades.len(), 1);
    assert_eq!(status(&db, &sell_id), "FILLED");
}

// --- Known bugs from docs/audit/01-correctness.md -------------------------

#[test]
fn a_taker_buy_trades_at_the_resting_asks_better_price() {
    let (db, mut book) = setup(&["alice", "bob"]);
    book.add_order(limit("bob", OrderSide::Sell, "90", "1").build())
        .unwrap();

    let trades = book
        .add_order(limit("alice", OrderSide::Buy, "100", "1").at(2_000).build())
        .unwrap();

    assert_eq!(trades[0].price, dec("90"));
    assert_eq!(available(&db, "alice", "USDT"), dec("999910"));
}

#[test]
fn a_taker_sell_trades_at_the_resting_bids_better_price() {
    let (db, mut book) = setup(&["alice", "bob"]);
    book.add_order(limit("alice", OrderSide::Buy, "100", "1").build())
        .unwrap();

    let trades = book
        .add_order(limit("bob", OrderSide::Sell, "90", "1").at(2_000).build())
        .unwrap();

    assert_eq!(trades[0].price, dec("100"));
    assert_eq!(available(&db, "bob", "USDT"), dec("1000100"));
}

#[test]
fn a_cancelled_resting_order_no_longer_matches() {
    let (db, mut book) = setup(&["alice", "bob"]);
    let sell = limit("bob", OrderSide::Sell, "100", "1").build();
    let sell_id = sell.id.clone();
    book.add_order(sell).unwrap();
    book.cancel_order(sell_id).unwrap();

    let trades = book
        .add_order(limit("alice", OrderSide::Buy, "100", "1").at(2_000).build())
        .unwrap();

    assert!(trades.is_empty());
    assert!(db.trades().is_empty());
}
