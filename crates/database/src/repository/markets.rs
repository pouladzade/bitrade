use super::Repository;
use crate::models::*;
use crate::provider::{MarketDatabaseReader, MarketDatabaseWriter};
use crate::schema::*;
use anyhow::Result;
use diesel::prelude::*;

impl MarketDatabaseReader for Repository {
    fn get_market(&self, market_id: &str) -> Result<Option<Market>> {
        let conn = &mut self.get_conn()?;

        let result = markets::table.find(market_id).first(conn).optional()?;

        Ok(result)
    }

    fn list_markets(&self) -> Result<Vec<Market>> {
        let conn = &mut self.get_conn()?;

        let result = markets::table.load(conn)?;

        Ok(result)
    }
}

impl MarketDatabaseWriter for Repository {
    fn create_market(&self, market_data: NewMarket) -> Result<Market> {
        let conn = &mut self.get_conn()?;
        let result = diesel::insert_into(markets::table)
            .values(market_data)
            .get_result(conn)?;

        Ok(result)
    }
}
