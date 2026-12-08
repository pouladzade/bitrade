//! `MarketManager`: creating, starting and stopping markets and routing
//! orders to them, against an in-memory database.

mod common;

use bitrade::market::manager::MarketManager;
use bitrade::models::trade_order::{OrderSide, OrderType, TradeOrder};
use common::create_order;
use database::memory::InMemoryDb;
use database::provider::MarketDatabaseReader;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MARKET: &str = "BTC-USD";

fn db() -> Arc<InMemoryDb> {
    let db = Arc::new(InMemoryDb::new());
    for user in ["1", "2"] {
        db.fund(user, "BTC", "100");
        db.fund(user, "USD", "10000000");
    }
    db
}

fn create(manager: &MarketManager<InMemoryDb>) {
    manager
        .create_market(
            MARKET.to_string(),
            "BTC".to_string(),
            "USD".to_string(),
            "0.001".to_string(),
            "0.002".to_string(),
        )
        .unwrap();
}

/// `start_market` flips the flag on another thread, so wait until the market
/// accepts tasks.
fn wait_until_started(manager: &MarketManager<InMemoryDb>) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while manager.cancel_all_orders(MARKET).is_err() {
        assert!(Instant::now() < deadline, "market did not start in time");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn running_manager() -> (Arc<InMemoryDb>, MarketManager<InMemoryDb>) {
    let db = db();
    let manager = MarketManager::new(db.clone());
    create(&manager);
    manager.start_market(MARKET).unwrap();
    wait_until_started(&manager);
    (db, manager)
}

fn order(user: &str, side: OrderSide, price: &str) -> TradeOrder {
    let mut order = create_order(side, price, "1", price, OrderType::Limit, MARKET);
    order.user_id = user.to_string();
    order
}

#[test]
fn a_new_manager_knows_no_markets() {
    let manager = MarketManager::new(db());

    assert!(manager.cancel_all_orders(MARKET).is_err());
}

#[test]
fn creating_a_market_stores_it() {
    let db = db();
    let manager = MarketManager::new(db.clone());

    create(&manager);

    let stored = db.get_market(MARKET).unwrap();
    assert_eq!(stored.map(|m| m.base_asset), Some("BTC".to_string()));
}

#[test]
fn markets_stored_in_the_database_are_loaded_at_start() {
    let db = db();
    db.add_market(MARKET, "BTC", "USD");

    let manager = MarketManager::new(db);
    manager.start_market(MARKET).unwrap();
    wait_until_started(&manager);

    assert!(manager.cancel_all_orders(MARKET).is_ok());
}

#[test]
fn an_order_for_an_unknown_market_is_rejected() {
    let manager = MarketManager::new(db());

    assert!(manager
        .add_order(order("1", OrderSide::Buy, "50000"))
        .is_err());
}

#[test]
fn a_market_that_was_never_started_rejects_orders() {
    let manager = MarketManager::new(db());
    create(&manager);

    assert!(manager
        .add_order(order("1", OrderSide::Buy, "50000"))
        .is_err());
}

#[test]
fn a_started_market_accepts_an_order_and_reports_its_id() {
    let (_db, manager) = running_manager();

    let (trades, market_id) = manager
        .add_order(order("1", OrderSide::Buy, "50000"))
        .unwrap();

    assert!(trades.is_empty());
    assert_eq!(market_id, MARKET);
}

#[test]
fn crossing_orders_through_the_manager_trade() {
    let (db, manager) = running_manager();
    manager
        .add_order(order("1", OrderSide::Sell, "50000"))
        .unwrap();

    let (trades, _) = manager
        .add_order(order("2", OrderSide::Buy, "50000"))
        .unwrap();

    assert_eq!(trades.len(), 1);
    assert_eq!(db.trades().len(), 1);
}

#[test]
fn a_stopped_market_rejects_orders() {
    let (_db, manager) = running_manager();
    manager.stop_market(MARKET).unwrap();

    assert!(manager
        .add_order(order("1", OrderSide::Buy, "50000"))
        .is_err());
}

#[test]
fn cancelling_an_order_cancels_it_in_the_database() {
    let (db, manager) = running_manager();
    let buy = order("1", OrderSide::Buy, "50000");
    let id = buy.id.clone();
    manager.add_order(buy).unwrap();

    assert!(manager.cancel_order(MARKET, id.clone()).unwrap());

    assert_eq!(
        db.order(&id).map(|o| o.status),
        Some("CANCELED".to_string())
    );
}

#[test]
fn cancel_all_orders_cancels_every_resting_order() {
    let (db, manager) = running_manager();
    let buy = order("1", OrderSide::Buy, "50000");
    let sell = order("2", OrderSide::Sell, "51000");
    let (buy_id, sell_id) = (buy.id.clone(), sell.id.clone());
    manager.add_order(buy).unwrap();
    manager.add_order(sell).unwrap();

    assert!(manager.cancel_all_orders(MARKET).unwrap());

    assert_eq!(db.order(&buy_id).unwrap().status, "CANCELED");
    assert_eq!(db.order(&sell_id).unwrap().status, "CANCELED");
}

#[test]
#[ignore = "COR-13: a market whose database insert fails stays in memory"]
fn a_market_that_cannot_be_stored_does_not_exist() {
    let db = db();
    let manager = MarketManager::new(db.clone());
    // The row appears after the manager loaded its markets, so the insert in
    // `create_market` fails with a duplicate.
    db.add_market(MARKET, "BTC", "USD");

    assert!(manager
        .create_market(
            MARKET.to_string(),
            "BTC".to_string(),
            "USD".to_string(),
            "0".to_string(),
            "0".to_string(),
        )
        .is_err());

    assert!(manager.start_market(MARKET).is_err());
}
