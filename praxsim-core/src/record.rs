//! Per-tick observable snapshots.

use crate::good::{Gold, GoodId};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub tick: u64,
    pub food: u32,
    pub wood: u32,
    pub nets: u32,
    pub labor_used: u32,
    pub leisure_taken: u32,
    pub food_consumed: u32,
    pub hunger_deficit: u32,
    pub active_projects: u32,
    pub completed_projects: u32,
    pub abandoned_projects: u32,
    pub capital_labor_consumed: u32,
    pub capital_goods_consumed: u32,
    pub gather_actions: u32,
    pub cut_wood_actions: u32,
    pub fish_actions: u32,
    pub project_actions: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarketRecord {
    pub tick: u64,
    pub total_gold: Gold,
    pub trades: u32,
    pub food_volume: u32,
    pub wood_volume: u32,
    pub net_volume: u32,
    pub last_food_price: Option<Gold>,
    pub last_wood_price: Option<Gold>,
    pub last_net_price: Option<Gold>,
    pub bid_count: u32,
    pub ask_count: u32,
    pub expired_orders: u32,
    pub good_volumes: Vec<(GoodId, u32)>,
    pub last_prices: Vec<(GoodId, Gold)>,
}
