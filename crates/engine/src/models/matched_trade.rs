use bigdecimal::BigDecimal;
use database::models::NewTrade;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MatchedTrade {
    pub id: String,
    pub timestamp: i64, // Unix timestamp
    pub market_id: String,
    pub price: BigDecimal,
    pub base_amount: BigDecimal,
    pub quote_amount: BigDecimal,

    pub seller_user_id: String,
    pub seller_order_id: String,
    pub seller_fee: BigDecimal,

    pub buyer_user_id: String,
    pub buyer_order_id: String,
    pub buyer_fee: BigDecimal,

    pub is_liquidation: bool,
    pub taker_side: String,
}

impl From<MatchedTrade> for NewTrade {
    fn from(trade: MatchedTrade) -> Self {
        Self {
            id: trade.id,
            timestamp: trade.timestamp,
            market_id: trade.market_id,
            price: trade.price,
            base_amount: trade.base_amount,
            quote_amount: trade.quote_amount,
            seller_user_id: trade.seller_user_id,
            seller_order_id: trade.seller_order_id,
            seller_fee: trade.seller_fee,
            buyer_user_id: trade.buyer_user_id,
            buyer_order_id: trade.buyer_order_id,
            buyer_fee: trade.buyer_fee,
            is_liquidation: Some(trade.is_liquidation),
            taker_side: trade.taker_side,
        }
    }
}
