use crate::models::matched_trade::MatchedTrade;
use crate::models::trade_order::{OrderSide, OrderType, TradeOrder};
use anyhow::Result;
use bigdecimal::BigDecimal;
use database::models::NewOrder;
use database::provider::DatabaseProvider;
use std::collections::{BinaryHeap, HashMap};
use std::sync::Arc;

use super::OrderBook;

impl<P: DatabaseProvider> OrderBook<P> {
    /// Add a new order asynchronously
    pub fn new(
        persister: Arc<P>,
        base_asset: String,
        market_id: String,
        quote_asset: String,
    ) -> Self {
        let mut order_book = OrderBook {
            bids: BinaryHeap::new(),
            asks: BinaryHeap::new(),
            bid_depth: HashMap::new(),
            ask_depth: HashMap::new(),
            base_asset,
            quote_asset,
            market_id,
            persister,
            market_price: None,
        };

        order_book.recover_orders_from_db().unwrap();
        order_book
    }

    pub fn recover_orders_from_db(&mut self) -> Result<()> {
        let orders = self.persister.get_active_orders(&self.market_id)?;
        let orders_len = orders.len();

        // Clear existing depth data
        self.bid_depth.clear();
        self.ask_depth.clear();

        for order in orders {
            let trade_order: TradeOrder = order.try_into()?;
            if trade_order.order_type == OrderType::Limit {
                self.match_limit_order(trade_order)?;
            } else {
                self.cancel_order(trade_order.id)?;
            }
        }
        println!("Loaded {} orders from database", orders_len);
        Ok(())
    }

    pub fn add_order(&mut self, order: TradeOrder) -> anyhow::Result<Vec<MatchedTrade>> {
        // Validate order based on price, amount and quote_amount
        if order.order_type == OrderType::Limit && order.price <= BigDecimal::from(0) {
            return Err(anyhow::anyhow!(
                "Price must be greater than 0 for limit orders"
            ));
        }

        match order.side {
            OrderSide::Buy => {
                if order.quote_amount <= BigDecimal::from(0) {
                    return Err(anyhow::anyhow!("Quote amount must be greater than 0"));
                }
            }
            OrderSide::Sell => {
                if order.base_amount <= BigDecimal::from(0) {
                    return Err(anyhow::anyhow!("Amount must be greater than 0"));
                }
            }
        }

        Self::print_order(&order);
        println!("persist_create_order");
        self.persist_create_order(&order)?;
        println!("match_order: {:?}", order);
        if order.order_type == OrderType::Limit {
            self.match_limit_order(order)
        } else {
            self.match_market_order(order)
        }
    }

    pub fn cancel_order(&mut self, order_id: String) -> anyhow::Result<bool> {
        self.persister.cancel_order(&order_id)?;

        // Remove the order from the heap itself, not only from the database;
        // otherwise the next crossing order would match a cancelled order.
        // `BinaryHeap` has no remove, so rebuild the side that holds it.
        if let Some(order) = self.bids.iter().find(|o| o.id == order_id).cloned() {
            self.bids = std::mem::take(&mut self.bids)
                .into_iter()
                .filter(|o| o.id != order_id)
                .collect();
            self.handle_market_depth(&order);
            return Ok(true);
        }

        if let Some(order) = self.asks.iter().find(|o| o.id == order_id).cloned() {
            self.asks = std::mem::take(&mut self.asks)
                .into_iter()
                .filter(|o| o.id != order_id)
                .collect();
            self.handle_market_depth(&order);
            return Ok(true);
        }

        Ok(false)
    }

    pub fn get_order_by_id(&self, order_id: String) -> anyhow::Result<TradeOrder> {
        if let Some(order) = self.bids.iter().find(|o| o.id == order_id) {
            return Ok(order.clone());
        } else if let Some(order) = self.asks.iter().find(|o| o.id == order_id) {
            return Ok(order.clone());
        }
        Err(anyhow::anyhow!("can not find the order!"))
    }

    pub fn cancel_all_orders(&mut self) -> anyhow::Result<bool> {
        self.persister.cancel_all_orders(&self.market_id)?;
        self.bids.clear();
        self.asks.clear();
        self.bid_depth.clear();
        self.ask_depth.clear();
        Ok(true)
    }
    pub fn persist_create_order(&self, order: &TradeOrder) -> anyhow::Result<()> {
        let new_order: NewOrder = order.clone().into(); // Convert TradeOrder to NewOrder

        self.persister.create_order(new_order)?;

        Ok(())
    }
}
