//! An in-memory [`DatabaseProvider`] for tests (feature `test-support`).
//!
//! It models the accounting the PostgreSQL repository is meant to perform:
//! placing an order locks the funds it needs, a trade moves locked funds to
//! the counterparty and credits fees, and cancelling unlocks what is left.
//! It uses exact `BigDecimal` arithmetic, so it does not reproduce the
//! rounding of the SQL implementation. Queries that no engine path needs
//! (`list_orders`, `list_trades`, market statistics) return an error instead
//! of guessing.

use crate::filters::{OrderFilter, TradeFilter, WalletFilter};
use crate::models::*;
use crate::provider::*;
use anyhow::{Result, anyhow, bail};
use bigdecimal::BigDecimal;
use common::pagination::{Paginated, Pagination};
use common::utils::{get_utc_now_millis, get_uuid_string};
use std::collections::HashMap;
use std::str::FromStr;
use std::sync::Mutex;

#[derive(Debug, Default)]
struct State {
    markets: HashMap<String, Market>,
    orders: HashMap<String, Order>,
    /// Insertion order, so that recovery returns orders oldest first.
    order_ids: Vec<String>,
    wallets: HashMap<(String, String), Wallet>,
    trades: Vec<Trade>,
    fees_collected: HashMap<(String, String), BigDecimal>,
}

/// Thread-safe in-memory database. Cheap to create; share it in an `Arc`.
#[derive(Debug, Default)]
pub struct InMemoryDb {
    state: Mutex<State>,
}

fn zero() -> BigDecimal {
    BigDecimal::from(0)
}

fn dec(value: &str) -> BigDecimal {
    BigDecimal::from_str(value).expect("valid decimal in test")
}

impl InMemoryDb {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().expect("in-memory database lock poisoned")
    }

    /// Register a market with zero default fees.
    pub fn add_market(&self, market_id: &str, base_asset: &str, quote_asset: &str) {
        let now = get_utc_now_millis();
        self.state().markets.insert(
            market_id.to_string(),
            Market {
                id: market_id.to_string(),
                base_asset: base_asset.to_string(),
                quote_asset: quote_asset.to_string(),
                default_maker_fee: zero(),
                default_taker_fee: zero(),
                create_time: now,
                update_time: now,
                status: MarketStatus::Active.as_str().to_string(),
                min_base_amount: zero(),
                min_quote_amount: zero(),
                price_precision: 8,
                amount_precision: 8,
            },
        );
    }

    /// Credit `amount` (a decimal string) of `asset` to the user's available balance.
    pub fn fund(&self, user_id: &str, asset: &str, amount: &str) {
        self.deposit_balance(user_id, asset, dec(amount))
            .expect("fund in-memory wallet");
    }

    /// The user's wallet for an asset, if it exists.
    pub fn wallet(&self, user_id: &str, asset: &str) -> Option<Wallet> {
        self.state()
            .wallets
            .get(&(user_id.to_string(), asset.to_string()))
            .cloned()
    }

    /// An order by id, in whatever state it is now.
    pub fn order(&self, order_id: &str) -> Option<Order> {
        self.state().orders.get(order_id).cloned()
    }

    /// Every stored trade, oldest first.
    pub fn trades(&self) -> Vec<Trade> {
        self.state().trades.clone()
    }

    /// Fees collected so far for an asset of a market.
    pub fn fees_collected(&self, market_id: &str, asset: &str) -> BigDecimal {
        self.state()
            .fees_collected
            .get(&(market_id.to_string(), asset.to_string()))
            .cloned()
            .unwrap_or_else(zero)
    }

    /// Sum of available and locked balances of an asset across all users, to
    /// check that trading conserves funds (fees included).
    pub fn total_of(&self, asset: &str) -> BigDecimal {
        self.state()
            .wallets
            .values()
            .filter(|w| w.asset == asset)
            .fold(zero(), |acc, w| acc + &w.available + &w.locked)
    }
}

fn wallet_mut<'a>(state: &'a mut State, user_id: &str, asset: &str) -> &'a mut Wallet {
    state
        .wallets
        .entry((user_id.to_string(), asset.to_string()))
        .or_insert_with(|| Wallet {
            user_id: user_id.to_string(),
            asset: asset.to_string(),
            available: zero(),
            locked: zero(),
            update_time: get_utc_now_millis(),
            reserved: zero(),
            total_deposited: zero(),
            total_withdrawn: zero(),
        })
}

fn existing_wallet<'a>(state: &'a mut State, user_id: &str, asset: &str) -> Result<&'a mut Wallet> {
    state
        .wallets
        .get_mut(&(user_id.to_string(), asset.to_string()))
        .ok_or_else(|| anyhow!("wallet {user_id}/{asset} not found"))
}

fn lock(state: &mut State, user_id: &str, asset: &str, amount: &BigDecimal) -> Result<Wallet> {
    let wallet = existing_wallet(state, user_id, asset)?;
    if &wallet.available < amount {
        bail!(
            "insufficient available balance: {user_id} has {} {asset}, needs {amount}",
            wallet.available
        );
    }
    wallet.available = &wallet.available - amount;
    wallet.locked = &wallet.locked + amount;
    Ok(wallet.clone())
}

fn unlock(state: &mut State, user_id: &str, asset: &str, amount: &BigDecimal) -> Result<Wallet> {
    let wallet = existing_wallet(state, user_id, asset)?;
    if &wallet.locked < amount {
        bail!(
            "insufficient locked balance: {user_id} has {} {asset}, needs {amount}",
            wallet.locked
        );
    }
    wallet.locked = &wallet.locked - amount;
    wallet.available = &wallet.available + amount;
    Ok(wallet.clone())
}

fn is_active(order: &Order) -> bool {
    matches!(
        order.get_status(),
        Ok(OrderStatus::Open) | Ok(OrderStatus::PartiallyFilled)
    )
}

impl OrderDatabaseReader for InMemoryDb {
    fn get_order(&self, order_id: &str) -> Result<Option<Order>> {
        Ok(self.order(order_id))
    }

    fn get_active_orders(&self, market_id: &str) -> Result<Vec<Order>> {
        let state = self.state();
        Ok(state
            .order_ids
            .iter()
            .filter_map(|id| state.orders.get(id))
            .filter(|o| o.market_id == market_id && is_active(o))
            .cloned()
            .collect())
    }

    fn list_orders(&self, _: OrderFilter, _: Option<Pagination>) -> Result<Paginated<Order>> {
        bail!("list_orders is not supported by InMemoryDb")
    }
}

impl OrderDatabaseWriter for InMemoryDb {
    fn create_order(&self, order_data: NewOrder) -> Result<Order> {
        let mut state = self.state();
        let market = state
            .markets
            .get(&order_data.market_id)
            .cloned()
            .ok_or_else(|| anyhow!("market {} not found", order_data.market_id))?;
        match OrderSide::from_str(&order_data.side).map_err(|e| anyhow!(e))? {
            OrderSide::Buy => lock(
                &mut state,
                &order_data.user_id,
                &market.quote_asset,
                &order_data.quote_amount,
            )?,
            OrderSide::Sell => lock(
                &mut state,
                &order_data.user_id,
                &market.base_asset,
                &order_data.base_amount,
            )?,
        };
        let order = Order {
            id: order_data.id,
            market_id: order_data.market_id,
            user_id: order_data.user_id,
            order_type: order_data.order_type,
            side: order_data.side,
            price: order_data.price,
            base_amount: order_data.base_amount,
            quote_amount: order_data.quote_amount,
            maker_fee: order_data.maker_fee,
            taker_fee: order_data.taker_fee,
            create_time: order_data.create_time,
            remained_base: order_data.remained_base,
            remained_quote: order_data.remained_quote,
            filled_base: order_data.filled_base,
            filled_quote: order_data.filled_quote,
            filled_fee: order_data.filled_fee,
            update_time: order_data.update_time,
            status: order_data.status,
            client_order_id: order_data.client_order_id,
            post_only: order_data.post_only,
            time_in_force: order_data.time_in_force,
            expires_at: order_data.expires_at,
        };
        state.order_ids.push(order.id.clone());
        state.orders.insert(order.id.clone(), order.clone());
        Ok(order)
    }

    fn cancel_order(&self, order_id: &str) -> Result<Order> {
        let mut state = self.state();
        let order = state
            .orders
            .get(order_id)
            .cloned()
            .ok_or_else(|| anyhow!("Order not found"))?;
        if !is_active(&order) {
            bail!("Order already in final state");
        }
        let market = state
            .markets
            .get(&order.market_id)
            .cloned()
            .ok_or_else(|| anyhow!("Market not found"))?;
        let (asset, amount) = match order.get_side().map_err(|e| anyhow!(e))? {
            OrderSide::Buy => (market.quote_asset, order.remained_quote.clone()),
            OrderSide::Sell => (market.base_asset, order.remained_base.clone()),
        };
        unlock(&mut state, &order.user_id, &asset, &amount)?;
        let stored = state.orders.get_mut(order_id).expect("order exists");
        stored.status = OrderStatus::Canceled.as_str().to_string();
        stored.update_time = get_utc_now_millis();
        Ok(stored.clone())
    }

    fn cancel_all_orders(&self, market_id: &str) -> Result<Vec<Order>> {
        let ids: Vec<String> = self
            .get_active_orders(market_id)?
            .into_iter()
            .map(|o| o.id)
            .collect();
        ids.iter().map(|id| self.cancel_order(id)).collect()
    }
}

impl WalletDatabaseReader for InMemoryDb {
    fn get_wallet(&self, user_id: &str, asset: &str) -> Result<Option<Wallet>> {
        Ok(self.wallet(user_id, asset))
    }

    fn list_wallets(
        &self,
        filter: WalletFilter,
        _: Option<Pagination>,
    ) -> Result<Paginated<Wallet>> {
        let state = self.state();
        let mut items: Vec<Wallet> = state
            .wallets
            .values()
            .filter(|w| filter.user_id.as_ref().is_none_or(|u| &w.user_id == u))
            .filter(|w| filter.asset.as_ref().is_none_or(|a| &w.asset == a))
            .cloned()
            .collect();
        items.sort_by(|a, b| (&a.user_id, &a.asset).cmp(&(&b.user_id, &b.asset)));
        Ok(Paginated {
            total_count: items.len() as i64,
            items,
            next_offset: None,
            has_more: false,
        })
    }
}

impl WalletDatabaseWriter for InMemoryDb {
    fn deposit_balance(&self, user_id: &str, asset: &str, amount: BigDecimal) -> Result<Wallet> {
        let mut state = self.state();
        let wallet = wallet_mut(&mut state, user_id, asset);
        wallet.available = &wallet.available + &amount;
        wallet.total_deposited = &wallet.total_deposited + &amount;
        Ok(wallet.clone())
    }

    fn withdraw_balance(&self, user_id: &str, asset: &str, amount: BigDecimal) -> Result<Wallet> {
        let mut state = self.state();
        let wallet = existing_wallet(&mut state, user_id, asset)?;
        if wallet.available < amount {
            bail!("insufficient available balance for withdrawal");
        }
        wallet.available = &wallet.available - &amount;
        wallet.total_withdrawn = &wallet.total_withdrawn + &amount;
        Ok(wallet.clone())
    }

    fn lock_balance(&self, user_id: &str, asset: &str, amount: BigDecimal) -> Result<Wallet> {
        lock(&mut self.state(), user_id, asset, &amount)
    }

    fn unlock_balance(&self, user_id: &str, asset: &str, amount: BigDecimal) -> Result<Wallet> {
        unlock(&mut self.state(), user_id, asset, &amount)
    }
}

impl TradeDatabaseReader for InMemoryDb {
    fn list_trades(&self, _: TradeFilter, _: Option<Pagination>) -> Result<Paginated<Trade>> {
        bail!("list_trades is not supported by InMemoryDb")
    }
}

impl TradeDatabaseWriter for InMemoryDb {
    fn execute_limit_trade(
        &self,
        is_buyer_taker: bool,
        market_id: String,
        base_asset: String,
        quote_asset: String,
        buyer_user_id: String,
        seller_user_id: String,
        buyer_order_id: String,
        seller_order_id: String,
        price: BigDecimal,
        base_amount: BigDecimal,
        quote_amount: BigDecimal,
        buyer_fee_rate: BigDecimal,
        seller_fee_rate: BigDecimal,
    ) -> Result<NewTrade> {
        if buyer_user_id == seller_user_id {
            bail!("Buyer and seller cannot be the same user");
        }
        let mut state = self.state();
        let mut buyer = state
            .orders
            .get(&buyer_order_id)
            .filter(|o| is_active(o))
            .cloned()
            .ok_or_else(|| anyhow!("Failed to fetch buyer order"))?;
        let mut seller = state
            .orders
            .get(&seller_order_id)
            .filter(|o| is_active(o))
            .cloned()
            .ok_or_else(|| anyhow!("Failed to fetch seller order"))?;

        let buyer_fee = &buyer_fee_rate * &base_amount; // paid in the base asset
        let seller_fee = &seller_fee_rate * &quote_amount; // paid in the quote asset

        // Check everything before changing anything, so a failure leaves no trace.
        let locked = |state: &State, user: &str, asset: &str| {
            state
                .wallets
                .get(&(user.to_string(), asset.to_string()))
                .map(|w| w.locked.clone())
                .unwrap_or_else(zero)
        };
        if locked(&state, &seller_user_id, &base_asset) < base_amount {
            bail!("Insufficient frozen balance: seller {seller_user_id}");
        }
        if locked(&state, &buyer_user_id, &quote_asset) < quote_amount {
            bail!("Insufficient frozen balance: buyer {buyer_user_id}");
        }

        buyer.filled_base = &buyer.filled_base + &base_amount;
        buyer.filled_quote = &buyer.filled_quote + &quote_amount;
        buyer.filled_fee = &buyer.filled_fee + &buyer_fee;
        buyer.remained_base = &buyer.remained_base - &base_amount;
        buyer.remained_quote = &buyer.remained_quote - &quote_amount;
        let buyer_done = buyer.remained_base <= zero();
        buyer.status = if buyer_done {
            OrderStatus::Filled
        } else {
            OrderStatus::PartiallyFilled
        }
        .as_str()
        .to_string();
        buyer.update_time = get_utc_now_millis();

        seller.filled_base = &seller.filled_base + &base_amount;
        seller.filled_quote = &seller.filled_quote + &quote_amount;
        seller.filled_fee = &seller.filled_fee + &seller_fee;
        seller.remained_base = &seller.remained_base - &base_amount;
        seller.status = if seller.remained_base <= zero() {
            OrderStatus::Filled
        } else {
            OrderStatus::PartiallyFilled
        }
        .as_str()
        .to_string();
        seller.update_time = get_utc_now_millis();

        // A filled buyer gets back the quote funds its price improvement left over.
        let residue = if buyer_done {
            buyer.remained_quote.clone()
        } else {
            zero()
        };

        {
            let w = wallet_mut(&mut state, &seller_user_id, &base_asset);
            w.locked = &w.locked - &base_amount;
        }
        {
            let w = wallet_mut(&mut state, &buyer_user_id, &quote_asset);
            w.locked = &w.locked - &quote_amount - &residue;
            w.available = &w.available + &residue;
        }
        {
            let w = wallet_mut(&mut state, &seller_user_id, &quote_asset);
            w.available = &w.available + &quote_amount - &seller_fee;
        }
        {
            let w = wallet_mut(&mut state, &buyer_user_id, &base_asset);
            w.available = &w.available + &base_amount - &buyer_fee;
        }
        *state
            .fees_collected
            .entry((market_id.clone(), quote_asset.clone()))
            .or_insert_with(zero) += &seller_fee;
        *state
            .fees_collected
            .entry((market_id.clone(), base_asset.clone()))
            .or_insert_with(zero) += &buyer_fee;

        state.orders.insert(buyer.id.clone(), buyer);
        state.orders.insert(seller.id.clone(), seller);

        let trade = NewTrade {
            id: get_uuid_string(),
            timestamp: get_utc_now_millis(),
            market_id,
            price,
            base_amount,
            quote_amount,
            buyer_user_id,
            buyer_order_id,
            buyer_fee,
            seller_user_id,
            seller_order_id,
            seller_fee,
            taker_side: if is_buyer_taker { "BUY" } else { "SELL" }.to_string(),
            is_liquidation: Some(false),
        };
        state.trades.push(Trade {
            id: trade.id.clone(),
            timestamp: trade.timestamp,
            market_id: trade.market_id.clone(),
            price: trade.price.clone(),
            base_amount: trade.base_amount.clone(),
            quote_amount: trade.quote_amount.clone(),
            buyer_user_id: trade.buyer_user_id.clone(),
            buyer_order_id: trade.buyer_order_id.clone(),
            buyer_fee: trade.buyer_fee.clone(),
            seller_user_id: trade.seller_user_id.clone(),
            seller_order_id: trade.seller_order_id.clone(),
            seller_fee: trade.seller_fee.clone(),
            taker_side: trade.taker_side.clone(),
            is_liquidation: trade.is_liquidation,
        });
        Ok(trade)
    }
}

impl MarketDatabaseReader for InMemoryDb {
    fn get_market(&self, market_id: &str) -> Result<Option<Market>> {
        Ok(self.state().markets.get(market_id).cloned())
    }

    fn list_markets(&self) -> Result<Vec<Market>> {
        let mut markets: Vec<Market> = self.state().markets.values().cloned().collect();
        markets.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(markets)
    }
}

impl MarketDatabaseWriter for InMemoryDb {
    fn create_market(&self, market_data: NewMarket) -> Result<Market> {
        let mut state = self.state();
        if state.markets.contains_key(&market_data.id) {
            bail!("market {} already exists", market_data.id);
        }
        let market = Market {
            id: market_data.id,
            base_asset: market_data.base_asset,
            quote_asset: market_data.quote_asset,
            default_maker_fee: market_data.default_maker_fee,
            default_taker_fee: market_data.default_taker_fee,
            create_time: market_data.create_time,
            update_time: market_data.update_time,
            status: market_data.status,
            min_base_amount: market_data.min_base_amount,
            min_quote_amount: market_data.min_quote_amount,
            price_precision: market_data.price_precision,
            amount_precision: market_data.amount_precision,
        };
        state.markets.insert(market.id.clone(), market.clone());
        Ok(market)
    }
}

impl MarketStatDatabaseReader for InMemoryDb {
    fn get_market_stats(&self, _: &str) -> Result<Option<MarketStat>> {
        Ok(None)
    }
}

impl MarketStatDatabaseWriter for InMemoryDb {
    fn upsert_market_stats(
        &self,
        _: &str,
        _: BigDecimal,
        _: BigDecimal,
        _: BigDecimal,
        _: BigDecimal,
        _: BigDecimal,
    ) -> Result<MarketStat> {
        bail!("market statistics are not supported by InMemoryDb")
    }
}

impl FeeTreasuryDatabaseReader for InMemoryDb {
    fn get_fee_treasury(&self, _: &str) -> Result<Option<FeeTreasury>> {
        Ok(None)
    }

    fn list_fee_treasuries(&self) -> Result<Vec<FeeTreasury>> {
        Ok(Vec::new())
    }
}

impl FeeTreasuryDatabaseWriter for InMemoryDb {
    fn create_fee_treasury(&self, _: NewFeeTreasury) -> Result<FeeTreasury> {
        bail!("fee treasuries are not supported by InMemoryDb")
    }

    fn transfer_to_fee_treasury(&self, _: BigDecimal) -> Result<FeeTreasury> {
        bail!("fee treasuries are not supported by InMemoryDb")
    }
}
