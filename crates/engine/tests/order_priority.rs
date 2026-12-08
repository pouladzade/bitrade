//! Price-time priority of `TradeOrder` inside the order book heaps.
//!
//! These tests need no database: they only exercise the `Ord` implementation
//! that the bid and ask `BinaryHeap`s rely on.

mod common;

use bitrade::models::trade_order::{OrderSide, OrderType, TradeOrder};
use common::create_order;
use std::collections::BinaryHeap;

fn limit(side: OrderSide, price: &str, create_time: i64) -> TradeOrder {
    let mut order = create_order(side, price, "1", price, OrderType::Limit, "BTC-USD");
    order.create_time = create_time;
    order
}

fn drain_prices(mut heap: BinaryHeap<TradeOrder>) -> Vec<String> {
    let mut prices = Vec::new();
    while let Some(order) = heap.pop() {
        prices.push(order.price.to_string());
    }
    prices
}

#[test]
fn bids_pop_highest_price_first() {
    let heap: BinaryHeap<TradeOrder> = ["100", "102", "101"]
        .iter()
        .map(|price| limit(OrderSide::Buy, price, 1))
        .collect();

    assert_eq!(drain_prices(heap), ["102", "101", "100"]);
}

#[test]
fn asks_pop_lowest_price_first() {
    let heap: BinaryHeap<TradeOrder> = ["101", "100", "102"]
        .iter()
        .map(|price| limit(OrderSide::Sell, price, 1))
        .collect();

    assert_eq!(drain_prices(heap), ["100", "101", "102"]);
}

#[test]
fn equal_prices_pop_oldest_order_first() {
    for side in [OrderSide::Buy, OrderSide::Sell] {
        let newer = limit(side, "100", 2_000);
        let older = limit(side, "100", 1_000);
        let older_id = older.id.clone();

        let mut heap = BinaryHeap::from(vec![newer, older]);

        assert_eq!(heap.pop().map(|order| order.id), Some(older_id));
    }
}
