//! Per-tick observable snapshots.

use crate::good::{Gold, GoodId};
use crate::money::Regime;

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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct M2Record {
    pub tick: u64,
    pub total_gold: Gold,
    pub spot_trades: u32,
    pub labor_trades: u32,
    pub loan_trades: u32,
    pub project_loan_trades: u32,
    pub project_borrowed_gold: Gold,
    pub debts_open: u32,
    pub debts_settled: u32,
    pub debts_defaulted: u32,
    pub project_debts_open: u32,
    pub project_debts_settled: u32,
    pub project_debts_defaulted: u32,
    pub project_funding_reserved_gold: Gold,
    pub active_projects: u32,
    pub waiting_projects: u32,
    pub mature_projects: u32,
    pub sold_projects: u32,
    pub abandoned_projects: u32,
    pub labor_advanced: u32,
    pub wages_paid: Gold,
    pub project_revenue: Gold,
    pub project_profit: i64,
    pub capital_labor_consumed: u32,
    pub capital_goods_consumed: u32,
    pub capital_gold_loss: Gold,
    pub market_rate_bps: Option<i64>,
    pub natural_rate_proxy_bps: Option<i64>,
    pub rate_gap_bps: Option<i64>,
    pub structure_length_ticks_x100: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct M3Record {
    pub m2: M2Record,
    pub regime: Regime,
    pub public_specie: Gold,
    pub public_fiat: Gold,
    pub demand_claims: Gold,
    pub bank_reserves: Gold,
    pub fiduciary: Gold,
    pub time_deposits: Gold,
    pub tms: Gold,
    pub bank_credit_issued: Gold,
    pub fiat_credit_issued: Gold,
    pub fiat_fiscal_issued: Gold,
    pub credit_retired: Gold,
    pub bank_loan_trades: u32,
    pub fiat_loan_trades: u32,
    pub shadow_natural_rate_bps: Option<i64>,
    pub shadow_rate_gap_bps: Option<i64>,
    pub boom_projects_started: u32,
    pub bust_abandoned_projects: u32,
    pub early_receiver_wealth_delta: i64,
    pub late_receiver_wealth_delta: i64,
}
