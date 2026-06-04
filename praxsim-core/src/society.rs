//! M1 multi-agent market society.

use std::collections::{BTreeMap, BTreeSet};

use crate::agent::{Agent, AgentId, Role, TickProvisions, WantKind};
use crate::agio::AgioSchedule;
use crate::bank::{Bank, BankPolicy};
use crate::bundle::{appraise_project_bundle, ProjectBundleCandidate, ProjectBundleEndowment};
use crate::cantillon::{CantillonReceipt, CantillonRouter};
use crate::capital::{
    abandon_project, aggregate_input_goods, borrow_to_build_line, builtin_project_lines,
    committed_input_goods, credit_boom_long_line, find_line, mature_project, record_project_sale,
    start_project, M2Project, M2ProjectId, M2ProjectState, ProjectFundingPlan, ProjectLine,
    ProjectLineId, ProjectOutputLot,
};
use crate::expect::PriceBelief;
use crate::factor::{
    FactorSide, LaborBook, LaborMarketView, LaborOrder, LaborReservations, LaborTrade,
};
use crate::good::{Gold, GoodId, Stock, FOOD, NET, WOOD};
use crate::issuer::{Issuer, IssuerPolicy};
use crate::ledger::{BankId, MoneySystem};
use crate::market::{Order, OrderBook, OrderSide, Reservations, Trade};
use crate::metrics::{
    cumulative_project_profit, proxy_trades_from_schedules, structure_length_ticks_x100,
    weighted_loan_bps, MetricObservationAccumulator, MetricObservationInput,
};
use crate::money::{DesignatedMoney, MoneyRegime, Regime};
use crate::project::{Recipe, RecipeId, Tick};
use crate::purpose::{CreditLender, CreditSource, DebtPurpose, LoanPurpose, ProjectPlanId};
use crate::record::{
    BankAuditRecord, M2Record, M3Record, MarketRecord, MetricObservation, MoneyAuditRecord,
};
use crate::rng::Rng;
use crate::scenario::{Event, EventKind, MarketScenario, ScenarioKind, ScenarioName};
use crate::shadow::ShadowSeries;
use crate::sim::{direct_recipe_candidates, execute_direct_recipe_for_agent, DirectRecipeAction};
use crate::timemarket::{
    settle_due_debts, settle_due_debts_m3, DebtContract, DebtId, DebtState, LoanM3Context,
    LoanOrder, LoanOrderBook, LoanReservations, LoanSide, LoanTrade,
};

const ORDER_TTL: u64 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LiveQuote {
    agent: AgentId,
    side: OrderSide,
    good: GoodId,
    reservation: Gold,
    limit: Gold,
    qty: u32,
    seq: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FillKey {
    agent: AgentId,
    side: OrderSide,
    good: GoodId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct QuotePlan {
    agent_index: usize,
    side: OrderSide,
    good: GoodId,
    reservation: Gold,
    limit: Gold,
    existing: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ReservedAssets {
    gold: Gold,
    stock: Vec<(GoodId, u32)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct DebtCounts {
    open: u32,
    settled: u32,
    defaulted: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ProjectCounts {
    active: u32,
    waiting: u32,
    mature: u32,
    sold: u32,
    abandoned: u32,
    labor_advanced: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct AgentDebtView {
    receivables: Vec<DebtContract>,
    payables: Vec<DebtContract>,
}

pub struct Society {
    pub tick: Tick,
    pub agents: Vec<Agent>,
    initial_agents: Vec<Agent>,
    pub recipes: Vec<Recipe>,
    pub books: Vec<OrderBook>,
    pub records: Vec<MarketRecord>,
    pub m2_records: Vec<M2Record>,
    pub m3_records: Vec<M3Record>,
    m3_shadow_attached: bool,
    pub metric_observations: Vec<MetricObservation>,
    pub money_audit: Vec<MoneyAuditRecord>,
    pub bank_audit: Vec<BankAuditRecord>,
    metric_observation_accumulator: Option<MetricObservationAccumulator>,
    money_audit_enabled: bool,
    bank_audit_enabled: bool,
    metric_consumed_goods: Vec<(AgentId, GoodId, u32)>,
    pub trades: Vec<Trade>,
    realized_prices: BTreeMap<GoodId, Gold>,
    pub loan_trades: Vec<LoanTrade>,
    pub labor_trades: Vec<LaborTrade>,
    pub debts: Vec<DebtContract>,
    pub banks: Vec<Bank>,
    pub issuers: Vec<Issuer>,
    pub cantillon_receipts: Vec<CantillonReceipt>,
    pub m2_projects: Vec<M2Project>,
    pub project_funding_plans: Vec<ProjectFundingPlan>,
    pub project_output_lots: Vec<ProjectOutputLot>,
    #[allow(dead_code)]
    rng: Rng,
    seq: u64,
    next_debt_id: u64,
    next_m2_project_id: u64,
    next_project_plan_id: u64,
    events: Vec<Event>,
    pub reservations: Reservations,
    pub loan_reservations: LoanReservations,
    pub labor_reservations: LaborReservations,
    pub loan_book: LoanOrderBook,
    pub labor_book: LaborBook,
    pub money_system: Option<MoneySystem>,
    tick_credit_retired: Gold,
    tick_bank_credit_issued: Gold,
    tick_fiat_credit_issued: Gold,
    tick_fiat_fiscal_issued: Gold,
    tick_fiat_fiscal_issued_by_issuer: Vec<(crate::ledger::IssuerId, Gold)>,
    tick_bank_loan_trades: u32,
    tick_fiat_loan_trades: u32,
    money: DesignatedMoney,
    market_goods: Vec<GoodId>,
    max_good_id: u16,
    live_quotes: Vec<LiveQuote>,
    agent_order: Vec<usize>,
    agent_index: Vec<(AgentId, usize)>,
    m2_enabled: bool,
    m3_enabled: bool,
    regime: Regime,
    project_lines: Vec<ProjectLine>,
    project_revenue: Gold,
    tick_labor_used: Vec<(AgentId, u32)>,
    capital_labor_consumed: u32,
    capital_goods_consumed: u32,
    capital_gold_loss: Gold,
    tick_self_funded_project_starts: Vec<(AgentId, ProjectLineId)>,
}

impl Society {
    pub fn from_scenario(scenario: MarketScenario) -> Self {
        let market_goods = market_goods_for(&scenario);
        let max_good_id = max_good_id(&market_goods, scenario.money.money_good());
        let books = market_goods.iter().copied().map(OrderBook::new).collect();
        let scenario_kind = scenario.scenario.kind();
        let regime = scenario.scenario.regime();
        let m2_enabled = matches!(
            scenario_kind,
            ScenarioKind::MarketM2 | ScenarioKind::MarketM3
        );
        let m3_enabled = scenario_kind == ScenarioKind::MarketM3;
        let agents = scenario.agents;
        let banks = banks_for_scenario(scenario.scenario);
        let issuers = issuers_for_scenario(scenario.scenario);
        let initial_agents = agents.clone();
        let money_system = if m3_enabled {
            Some(
                MoneySystem::from_agents_with_banks(&agents, &banks)
                    .expect("M3 initial bank deposits must fit agent spendable balances"),
            )
        } else {
            None
        };
        let reservations = Reservations::new(&agents, max_good_id);
        let agent_order = agent_order_for(&agents);
        let agent_index = agent_index_for(&agents);
        Self {
            tick: Tick(0),
            agents,
            initial_agents,
            recipes: scenario.recipes,
            books,
            records: Vec::new(),
            m2_records: Vec::new(),
            m3_records: Vec::new(),
            m3_shadow_attached: false,
            metric_observations: Vec::new(),
            money_audit: Vec::new(),
            bank_audit: Vec::new(),
            metric_observation_accumulator: None,
            money_audit_enabled: false,
            bank_audit_enabled: false,
            metric_consumed_goods: Vec::new(),
            trades: Vec::new(),
            realized_prices: BTreeMap::new(),
            loan_trades: Vec::new(),
            labor_trades: Vec::new(),
            debts: Vec::new(),
            banks,
            issuers,
            cantillon_receipts: Vec::new(),
            m2_projects: Vec::new(),
            project_funding_plans: Vec::new(),
            project_output_lots: Vec::new(),
            rng: Rng::new(scenario.seed),
            seq: 0,
            next_debt_id: 1,
            next_m2_project_id: 1,
            next_project_plan_id: 1,
            events: scenario.events,
            reservations,
            loan_reservations: LoanReservations::new(),
            labor_reservations: LaborReservations::new(),
            loan_book: LoanOrderBook::new(),
            labor_book: LaborBook::new(),
            money_system,
            tick_credit_retired: Gold::ZERO,
            tick_bank_credit_issued: Gold::ZERO,
            tick_fiat_credit_issued: Gold::ZERO,
            tick_fiat_fiscal_issued: Gold::ZERO,
            tick_fiat_fiscal_issued_by_issuer: Vec::new(),
            tick_bank_loan_trades: 0,
            tick_fiat_loan_trades: 0,
            money: scenario.money,
            market_goods,
            max_good_id,
            live_quotes: Vec::new(),
            agent_order,
            agent_index,
            m2_enabled,
            m3_enabled,
            regime,
            project_lines: project_lines_for_scenario(scenario.scenario),
            project_revenue: Gold::ZERO,
            tick_labor_used: Vec::new(),
            capital_labor_consumed: 0,
            capital_goods_consumed: 0,
            capital_gold_loss: Gold::ZERO,
            tick_self_funded_project_starts: Vec::new(),
        }
    }

    pub fn run(&mut self, periods: u64) {
        for _ in 0..periods {
            self.step();
        }
    }

    pub fn enable_metric_observations(&mut self) {
        self.metric_observations.clear();
        self.metric_consumed_goods.clear();
        self.metric_observation_accumulator = Some(MetricObservationAccumulator::default());
    }

    pub fn enable_money_audit(&mut self) {
        self.money_audit.clear();
        self.money_audit_enabled = true;
    }

    pub fn enable_bank_audit(&mut self) {
        self.bank_audit.clear();
        self.bank_audit_enabled = true;
    }

    pub fn attach_shadow(&mut self, shadow: &ShadowSeries) {
        assert_eq!(
            shadow.natural_rate_bps.len(),
            self.m3_records.len(),
            "shadow natural-rate series length must match live M3 records"
        );
        assert_eq!(
            shadow.structure_length_ticks_x100.len(),
            self.m3_records.len(),
            "shadow structure-length series length must match live M3 records"
        );
        for (index, record) in self.m3_records.iter_mut().enumerate() {
            let shadow_natural = shadow.natural_rate_bps[index];
            record.shadow_natural_rate_bps = shadow_natural;
            record.shadow_rate_gap_bps = match (shadow_natural, record.m2.market_rate_bps) {
                (Some(shadow), Some(market)) => Some(shadow - market),
                _ => None,
            };
        }
        self.m3_shadow_attached = true;
    }

    pub(crate) fn m3_shadow_attached(&self) -> bool {
        self.m3_shadow_attached
    }

    fn attach_sound_money_m3_view(&mut self) {
        if !self.m3_records.is_empty() {
            self.m3_shadow_attached = true;
            return;
        }
        let mut project_starts_by_tick = BTreeMap::new();
        for project in &self.m2_projects {
            let count = project_starts_by_tick
                .entry(project.started_at.0)
                .or_insert(0u32);
            *count = count.saturating_add(1);
        }

        let mut expected_tick = self.m2_records.first().map(|record| record.tick);
        let mut previous_abandoned = 0u32;
        for m2 in &self.m2_records {
            let expected = expected_tick.expect("sound-money M3 view has M2 records");
            assert_eq!(
                m2.tick, expected,
                "sound-money M3 view expects one chronological M2 record per tick"
            );
            expected_tick = m2.tick.checked_add(1);
            assert!(
                m2.abandoned_projects >= previous_abandoned,
                "sound-money M3 view expects cumulative abandoned project counts"
            );
            let boom_projects_started = project_starts_by_tick.get(&m2.tick).copied().unwrap_or(0);
            let bust_abandoned_projects = m2.abandoned_projects - previous_abandoned;
            previous_abandoned = m2.abandoned_projects;
            self.m3_records.push(M3Record {
                m2: m2.clone(),
                regime: Regime::SoundGold,
                public_specie: m2.total_gold,
                public_fiat: Gold::ZERO,
                demand_claims: Gold::ZERO,
                bank_reserves: Gold::ZERO,
                fiduciary: Gold::ZERO,
                time_deposits: Gold::ZERO,
                tms: m2.total_gold,
                bank_credit_issued: Gold::ZERO,
                fiat_credit_issued: Gold::ZERO,
                fiat_fiscal_issued: Gold::ZERO,
                credit_retired: Gold::ZERO,
                bank_loan_trades: 0,
                fiat_loan_trades: 0,
                shadow_natural_rate_bps: m2.natural_rate_proxy_bps,
                shadow_rate_gap_bps: m2.rate_gap_bps,
                boom_projects_started,
                bust_abandoned_projects,
                early_receiver_wealth_delta: 0,
                late_receiver_wealth_delta: 0,
            });
        }
        self.m3_shadow_attached = true;
    }

    pub fn step(&mut self) {
        if self.m3_enabled {
            self.step_m3();
            return;
        }
        if self.m2_enabled {
            self.step_m2();
            return;
        }
        self.step_m1();
    }

    fn step_m1(&mut self) {
        self.tick_labor_used.clear();
        self.apply_events();
        let expired_orders = self.purge_expired_orders();

        for order_pos in 0..self.agent_order.len() {
            let index = self.agent_order[order_pos];
            let reserved_assets = self.take_reserved_assets(index);
            self.agents[index].clear_satisfaction();
            self.agents[index].recompute_satisfaction();
            let (_, mut provisions) = self.agents[index].consume_now_wants_with_provisions();
            self.allocate_direct_labor(index, &mut provisions);
            self.agents[index].recompute_satisfaction_with_provisions(&provisions);
            self.restore_reserved_assets(index, reserved_assets);
        }

        self.cancel_changed_live_quotes();
        let trade_start = self.trades.len();
        let mut filled = Vec::new();
        for order_pos in 0..self.agent_order.len() {
            let agent_index = self.agent_order[order_pos];
            for good_pos in 0..self.market_goods.len() {
                let good = self.market_goods[good_pos];
                self.ensure_bid(agent_index, good, &mut filled);
                self.ensure_ask(agent_index, good, &mut filled);
            }
        }
        self.sync_live_quotes();

        let tick_trades = self.trades[trade_start..].to_vec();
        self.observe_tick_trades(&tick_trades);

        self.nudge_unfilled_quotes(&filled);
        self.records
            .push(self.build_record(expired_orders, &tick_trades));
        self.tick.0 += 1;
    }

    fn step_m2(&mut self) {
        let record = self.run_m2_tick();
        self.m2_records.push(record);
        debug_assert!(self.project_funding_invariants_hold());
        self.tick.0 += 1;
    }

    fn step_m3(&mut self) {
        let m2 = self.run_m3_tick();
        let record = self.build_m3_record(m2);
        self.m3_records.push(record);
        debug_assert!(self.project_funding_invariants_hold());
        assert!(
            self.money_ledgers_reconcile(),
            "M3 money ledgers must reconcile every tick"
        );
        self.tick.0 += 1;
    }

    fn run_m3_tick(&mut self) -> M2Record {
        self.tick_labor_used.clear();
        self.tick_self_funded_project_starts.clear();
        self.tick_credit_retired = Gold::ZERO;
        self.tick_bank_credit_issued = Gold::ZERO;
        self.tick_fiat_credit_issued = Gold::ZERO;
        self.tick_fiat_fiscal_issued = Gold::ZERO;
        self.tick_fiat_fiscal_issued_by_issuer.clear();
        self.tick_bank_loan_trades = 0;
        self.tick_fiat_loan_trades = 0;
        self.loan_reservations.reset_tick_lender_capacity();
        self.apply_events();
        let settlement = {
            let money_system = self
                .money_system
                .as_mut()
                .expect("M3 society has a money system");
            settle_due_debts_m3(
                &mut self.agents,
                &mut self.debts,
                self.tick,
                money_system,
                &mut self.banks,
                &mut self.issuers,
            )
        };
        self.tick_credit_retired = settlement.credit_retired;
        self.expire_project_funding_plans();
        let expired_orders = self.purge_expired_orders();
        let _expired_labor = self
            .labor_book
            .purge_expired(self.tick.0, &mut self.labor_reservations);
        let _expired_loans = self
            .loan_book
            .purge_expired(self.tick.0, &mut self.loan_reservations);

        for order_pos in 0..self.agent_order.len() {
            let index = self.agent_order[order_pos];
            let reserved_assets = self.take_reserved_assets(index);
            self.agents[index].clear_satisfaction();
            self.agents[index].recompute_satisfaction();
            let (_, mut provisions) = self.agents[index].consume_now_wants_with_provisions();
            let consumed_provisions = provisions.clone();
            self.allocate_direct_labor(index, &mut provisions);
            self.record_metric_consumption(index, &consumed_provisions);
            self.agents[index].recompute_satisfaction_with_provisions(&provisions);
            self.restore_reserved_assets(index, reserved_assets);
        }

        self.mature_waiting_projects();
        let schedules = self.agent_schedules();
        self.abandon_unviable_projects(&schedules);
        self.labor_book.purge_invalid_hires(
            &mut self.labor_reservations,
            &self.m2_projects,
            &self.project_lines,
        );
        let labor_trade_start = self.labor_trades.len();
        self.plan_projects_and_hire(&schedules);
        self.post_labor_asks();
        let tick_labor_trades = self.labor_trades[labor_trade_start..].to_vec();

        self.cancel_changed_live_quotes();
        let trade_start = self.trades.len();
        let mut filled = Vec::new();
        for order_pos in 0..self.agent_order.len() {
            let agent_index = self.agent_order[order_pos];
            for good_pos in 0..self.market_goods.len() {
                let good = self.market_goods[good_pos];
                self.ensure_bid(agent_index, good, &mut filled);
                self.ensure_ask(agent_index, good, &mut filled);
            }
        }
        self.sync_live_quotes();

        let tick_trades = self.trades[trade_start..].to_vec();
        self.observe_tick_trades(&tick_trades);
        self.nudge_unfilled_quotes(&filled);

        let loan_schedules = self.agent_schedules();
        let proxy_trades = proxy_trades_from_schedules(self.tick.0, &loan_schedules);
        let natural_rate_proxy_bps = weighted_loan_bps(&proxy_trades);
        let loan_trade_start = self.loan_trades.len();
        self.post_loan_orders_m3(&loan_schedules);
        let tick_loan_trades = self.loan_trades[loan_trade_start..].to_vec();
        self.record_credit_cantillon_receipts(&tick_loan_trades);
        let (bank_credit_issued, bank_loan_trades) = bank_credit_stats(&tick_loan_trades);
        let (fiat_credit_issued, fiat_loan_trades) = fiat_credit_stats(&tick_loan_trades);
        self.tick_bank_credit_issued = bank_credit_issued;
        self.tick_bank_loan_trades = bank_loan_trades;
        self.tick_fiat_credit_issued = fiat_credit_issued;
        self.tick_fiat_loan_trades = fiat_loan_trades;
        let market_rate_bps = weighted_loan_bps(&tick_loan_trades);
        let rate_gap_bps = match (natural_rate_proxy_bps, market_rate_bps) {
            (Some(proxy), Some(market)) => Some(proxy - market),
            _ => None,
        };

        self.records
            .push(self.build_record(expired_orders, &tick_trades));
        let m2 = self.build_m2_record(
            &tick_trades,
            &tick_labor_trades,
            &tick_loan_trades,
            market_rate_bps,
            natural_rate_proxy_bps,
            rate_gap_bps,
        );
        self.capture_metric_observation(&tick_trades);
        self.capture_money_audit();
        self.capture_bank_audit();
        m2
    }

    fn run_m2_tick(&mut self) -> M2Record {
        self.tick_labor_used.clear();
        self.tick_self_funded_project_starts.clear();
        self.apply_events();
        let _settlement = settle_due_debts(&mut self.agents, &mut self.debts, self.tick);
        self.expire_project_funding_plans();
        let expired_orders = self.purge_expired_orders();
        let _expired_labor = self
            .labor_book
            .purge_expired(self.tick.0, &mut self.labor_reservations);
        let _expired_loans = self
            .loan_book
            .purge_expired(self.tick.0, &mut self.loan_reservations);

        for order_pos in 0..self.agent_order.len() {
            let index = self.agent_order[order_pos];
            let reserved_assets = self.take_reserved_assets(index);
            self.agents[index].clear_satisfaction();
            self.agents[index].recompute_satisfaction();
            let (_, mut provisions) = self.agents[index].consume_now_wants_with_provisions();
            self.allocate_direct_labor(index, &mut provisions);
            self.agents[index].recompute_satisfaction_with_provisions(&provisions);
            self.restore_reserved_assets(index, reserved_assets);
        }

        self.mature_waiting_projects();
        let schedules = self.agent_schedules();
        self.abandon_unviable_projects(&schedules);
        self.labor_book.purge_invalid_hires(
            &mut self.labor_reservations,
            &self.m2_projects,
            &self.project_lines,
        );
        let labor_trade_start = self.labor_trades.len();
        self.plan_projects_and_hire(&schedules);
        self.post_labor_asks();
        let tick_labor_trades = self.labor_trades[labor_trade_start..].to_vec();

        self.cancel_changed_live_quotes();
        let trade_start = self.trades.len();
        let mut filled = Vec::new();
        for order_pos in 0..self.agent_order.len() {
            let agent_index = self.agent_order[order_pos];
            for good_pos in 0..self.market_goods.len() {
                let good = self.market_goods[good_pos];
                self.ensure_bid(agent_index, good, &mut filled);
                self.ensure_ask(agent_index, good, &mut filled);
            }
        }
        self.sync_live_quotes();

        let tick_trades = self.trades[trade_start..].to_vec();
        self.observe_tick_trades(&tick_trades);
        self.nudge_unfilled_quotes(&filled);

        let loan_schedules = self.agent_schedules();
        let proxy_trades = proxy_trades_from_schedules(self.tick.0, &loan_schedules);
        let natural_rate_proxy_bps = weighted_loan_bps(&proxy_trades);
        let loan_trade_start = self.loan_trades.len();
        self.post_loan_orders(&loan_schedules);
        let tick_loan_trades = self.loan_trades[loan_trade_start..].to_vec();
        let market_rate_bps = weighted_loan_bps(&tick_loan_trades);
        let rate_gap_bps = match (natural_rate_proxy_bps, market_rate_bps) {
            (Some(proxy), Some(market)) => Some(proxy - market),
            _ => None,
        };

        self.records
            .push(self.build_record(expired_orders, &tick_trades));
        self.build_m2_record(
            &tick_trades,
            &tick_labor_trades,
            &tick_loan_trades,
            market_rate_bps,
            natural_rate_proxy_bps,
            rate_gap_bps,
        )
    }

    pub fn total_gold(&self) -> Gold {
        if let Some(money_system) = &self.money_system {
            return money_system.base.commodity_base;
        }
        self.agents
            .iter()
            .fold(Gold::ZERO, |total, agent| total.saturating_add(agent.gold))
    }

    pub fn total_stock(&self, good: GoodId) -> u32 {
        self.agents
            .iter()
            .map(|agent| agent.stock.get(good))
            .sum::<u32>()
    }

    pub fn money_ledgers_reconcile(&self) -> bool {
        match &self.money_system {
            Some(money_system) => {
                money_system.invariants_hold_with_banks(&self.agents, &self.banks)
            }
            None => true,
        }
    }

    fn apply_events(&mut self) {
        let tick = self.tick;
        let mut index = 0;
        while index < self.events.len() {
            if self.events[index].tick <= tick {
                let event = self.events.remove(index);
                self.apply_event_kind(event.kind);
            } else {
                index += 1;
            }
        }
    }

    fn apply_event_kind(&mut self, kind: EventKind) {
        match kind {
            EventKind::DisableRecipe(recipe_id) => {
                if let Some(recipe) = self
                    .recipes
                    .iter_mut()
                    .find(|recipe| recipe.id == recipe_id)
                {
                    recipe.enabled = false;
                }
            }
            EventKind::SetRegime(regime) => {
                self.regime = regime;
            }
            EventKind::SetReserveRatio { bank, ratio } => {
                if let Some(entry) = self.banks.iter_mut().find(|entry| entry.id == bank) {
                    entry.reserve_ratio_bps = ratio;
                }
            }
            EventKind::SetBankConvertibility { bank, convertible } => {
                if let Some(entry) = self.banks.iter_mut().find(|entry| entry.id == bank) {
                    entry.convertible = convertible;
                }
            }
            EventKind::SetBankCreditPolicy { bank, policy } => {
                if let Some(entry) = self.banks.iter_mut().find(|entry| entry.id == bank) {
                    entry.policy = policy;
                }
            }
            EventKind::StopBankCredit { bank } => {
                if let Some(entry) = self.banks.iter_mut().find(|entry| entry.id == bank) {
                    entry.policy.enabled = false;
                }
                self.loan_book
                    .cancel_lender(CreditLender::Bank(bank), &mut self.loan_reservations);
            }
            EventKind::FiatPrint {
                issuer,
                amount,
                route,
            } => self.apply_fiat_print(issuer, amount, &route),
            EventKind::SetIssuerPolicy { issuer, policy } => {
                if let Some(entry) = self.issuers.iter_mut().find(|entry| entry.id == issuer) {
                    entry.policy = policy;
                }
            }
            EventKind::StopIssuerCredit { issuer } => {
                if let Some(entry) = self.issuers.iter_mut().find(|entry| entry.id == issuer) {
                    entry.policy.credit_enabled = false;
                }
                self.loan_book
                    .cancel_lender(CreditLender::Issuer(issuer), &mut self.loan_reservations);
            }
        }
    }

    fn apply_fiat_print(
        &mut self,
        issuer_id: crate::ledger::IssuerId,
        amount: Gold,
        route: &crate::cantillon::CantillonRoute,
    ) {
        if amount == Gold::ZERO {
            return;
        }
        let Some(issuer_pos) = self
            .issuers
            .iter()
            .position(|issuer| issuer.id == issuer_id)
        else {
            return;
        };
        let credits = CantillonRouter::route(route, &self.agents, amount);
        if credits.is_empty() {
            return;
        }
        let source = CreditSource::FiatFiscal(issuer_id);
        let mut staged_issuer = self.issuers[issuer_pos].clone();
        let already_issued =
            fiscal_issued_this_tick(&self.tick_fiat_fiscal_issued_by_issuer, issuer_id);
        if already_issued.saturating_add(amount) > staged_issuer.policy.max_fiscal_issue_per_tick {
            return;
        }
        if staged_issuer.fiscal_issue(self.regime, amount).is_err() {
            return;
        }
        let Some(mut staged_money) = self.money_system.clone() else {
            return;
        };
        for (agent, share) in &credits {
            if staged_money.credit_fiat(*agent, *share).is_err() {
                return;
            }
        }
        self.issuers[issuer_pos] = staged_issuer;
        self.money_system = Some(staged_money);
        if let Some(money_system) = &self.money_system {
            money_system.reconcile_agent_cache(&mut self.agents);
        }
        self.tick_fiat_fiscal_issued = self.tick_fiat_fiscal_issued.saturating_add(amount);
        record_fiscal_issued_this_tick(
            &mut self.tick_fiat_fiscal_issued_by_issuer,
            issuer_id,
            amount,
        );
        self.cantillon_receipts
            .extend(CantillonRouter::receipts(self.tick, &credits, source));
    }

    fn purge_expired_orders(&mut self) -> u32 {
        let mut expired = 0;
        for book in &mut self.books {
            expired += book.purge_expired(self.tick.0, &mut self.reservations);
        }
        self.sync_live_quotes();
        expired
    }

    fn allocate_direct_labor(&mut self, index: usize, provisions: &mut TickProvisions) {
        let agent_id = self.agents[index].id;
        let mut remaining = self.agents[index]
            .labor_capacity
            .saturating_sub(self.labor_reservations.reserved_labor(agent_id))
            .saturating_sub(self.tick_labor_used(agent_id));
        let mut used = 0u32;
        while remaining > 0 {
            self.agents[index].recompute_satisfaction_with_provisions(provisions);
            let Some(candidate) = direct_recipe_candidates(
                &self.agents[index],
                &self.recipes,
                remaining,
                provisions,
                true,
            )
            .into_iter()
            .next() else {
                break;
            };
            if self.agents[index]
                .first_unsatisfied_leisure_rank()
                .map(|rest_rank| candidate.rank >= rest_rank)
                .unwrap_or(false)
            {
                break;
            }
            let recipe_id = match candidate.action {
                DirectRecipeAction::GatherFood => RecipeId::GatherFood,
                DirectRecipeAction::CutWood => RecipeId::CutWood,
                DirectRecipeAction::FishWithNet => RecipeId::FishWithNet,
            };
            let Some(labor) = execute_direct_recipe_for_agent(
                &mut self.agents[index],
                &self.recipes,
                recipe_id,
                candidate.rank,
                provisions,
            ) else {
                break;
            };
            if labor == 0 || labor > remaining {
                break;
            }
            remaining -= labor;
            used = used.saturating_add(labor);
        }
        if used > 0 {
            self.add_tick_labor_used(agent_id, used);
        }
    }

    fn ensure_bid(&mut self, agent_index: usize, good: GoodId, filled: &mut Vec<FillKey>) {
        if self.money.is_money_good(good) {
            return;
        }
        let existing = self.find_live_quote(self.agents[agent_index].id, OrderSide::Bid, good);
        let Some(agent) = self.available_agent(agent_index, existing) else {
            self.cancel_existing(existing);
            return;
        };
        let Some(reservation) = agent.reservation_bid(good, 1) else {
            self.cancel_existing(existing);
            return;
        };
        let belief = belief_for(&self.agents[agent_index], good);
        let mut limit = belief.shade_bid(reservation);
        limit = limit.min(agent.gold);
        if limit == Gold::ZERO {
            self.cancel_existing(existing);
            return;
        }
        self.ensure_order(
            QuotePlan {
                agent_index,
                side: OrderSide::Bid,
                good,
                reservation,
                limit,
                existing,
            },
            filled,
        );
    }

    fn ensure_ask(&mut self, agent_index: usize, good: GoodId, filled: &mut Vec<FillKey>) {
        if self.money.is_money_good(good) {
            return;
        }
        let existing = self.find_live_quote(self.agents[agent_index].id, OrderSide::Ask, good);
        let Some(agent) = self.available_agent(agent_index, existing) else {
            self.cancel_existing(existing);
            return;
        };
        if agent.stock.get(good) == 0 {
            self.cancel_existing(existing);
            return;
        }
        let Some(reservation) = agent.reservation_ask(good, 1) else {
            self.cancel_existing(existing);
            return;
        };
        let belief = belief_for(&self.agents[agent_index], good);
        let limit = belief.shade_ask(reservation);
        self.ensure_order(
            QuotePlan {
                agent_index,
                side: OrderSide::Ask,
                good,
                reservation,
                limit,
                existing,
            },
            filled,
        );
    }

    fn ensure_order(&mut self, plan: QuotePlan, filled: &mut Vec<FillKey>) {
        if let Some(index) = plan.existing {
            let quote = self.live_quotes[index];
            if quote.reservation == plan.reservation && quote.limit == plan.limit {
                return;
            }
            self.cancel_existing(Some(index));
        }

        self.seq += 1;
        let order = Order {
            agent: self.agents[plan.agent_index].id,
            side: plan.side,
            good: plan.good,
            limit: plan.limit,
            qty: 1,
            seq: self.seq,
            expires_tick: self.tick.0 + ORDER_TTL,
        };
        if order.side == OrderSide::Bid {
            let Some(amount) = order.limit.mul_qty(order.qty) else {
                return;
            };
            if self.free_gold_after_all_reserves(order.agent) < amount {
                return;
            }
        }
        if !self.reservations.reserve_order(&self.agents, &order) {
            return;
        }
        self.live_quotes.push(LiveQuote {
            agent: order.agent,
            side: plan.side,
            good: plan.good,
            reservation: plan.reservation,
            limit: plan.limit,
            qty: order.qty,
            seq: order.seq,
        });
        let book_index = self
            .books
            .iter()
            .position(|book| book.good == plan.good)
            .expect("market good has a book");
        let trades = if self.m3_enabled {
            let money_system = self
                .money_system
                .as_mut()
                .expect("M3 spot order requires money system");
            self.books[book_index].add_order_m3(
                order,
                self.tick.0,
                &mut self.agents,
                &mut self.reservations,
                money_system,
            )
        } else {
            self.books[book_index].add_order(
                order,
                self.tick.0,
                &mut self.agents,
                &mut self.reservations,
            )
        };
        let mut affected_agents = Vec::new();
        for trade in trades {
            affected_agents.push(trade.buyer);
            affected_agents.push(trade.seller);
            filled.push(FillKey {
                agent: trade.buyer,
                side: OrderSide::Bid,
                good: trade.good,
            });
            filled.push(FillKey {
                agent: trade.seller,
                side: OrderSide::Ask,
                good: trade.good,
            });
            if self.m2_enabled {
                self.attribute_project_sale(&trade);
            }
            self.record_realized_trade_price(&trade);
            self.trades.push(trade);
        }
        self.sync_live_quotes();
        if !affected_agents.is_empty() {
            self.cancel_changed_live_quotes_for_agents(&affected_agents);
        }
    }

    fn available_agent(&self, agent_index: usize, existing: Option<usize>) -> Option<Agent> {
        let source = &self.agents[agent_index];
        let reserved_gold = self.reserved_gold_all(source.id);
        if reserved_gold > source.gold {
            return None;
        }
        let mut stock = Stock::new(self.max_good_id);
        for good in &self.market_goods {
            let good = *good;
            let reserved = self.reservations.reserved_stock(source.id, good);
            let held = source.stock.get(good);
            if reserved > held {
                return None;
            }
            stock.add(good, held - reserved);
        }
        let mut gold = source.gold.checked_sub(reserved_gold)?;
        if let Some(quote_index) = existing {
            let quote = self.live_quotes[quote_index];
            match quote.side {
                OrderSide::Bid => {
                    let amount = quote.limit.mul_qty(quote.qty)?;
                    gold = gold.checked_add(amount)?;
                }
                OrderSide::Ask => stock.add(quote.good, quote.qty),
            }
        }
        let mut agent = source.clone();
        agent.stock = stock;
        agent.gold = gold;
        Some(agent)
    }

    fn take_reserved_assets(&mut self, agent_index: usize) -> ReservedAssets {
        let agent_id = self.agents[agent_index].id;
        let mut removed = ReservedAssets::default();
        let reserved_gold = self
            .reserved_gold_all(agent_id)
            .min(self.agents[agent_index].gold);
        if reserved_gold > Gold::ZERO {
            self.agents[agent_index].gold = self.agents[agent_index]
                .gold
                .checked_sub(reserved_gold)
                .expect("reserved gold is bounded by held gold");
            removed.gold = reserved_gold;
        }
        for good in &self.market_goods {
            let good = *good;
            let qty = self
                .reservations
                .reserved_stock(agent_id, good)
                .min(self.agents[agent_index].stock.get(good));
            if qty > 0 && self.agents[agent_index].stock.remove(good, qty) {
                removed.stock.push((good, qty));
            }
        }
        removed
    }

    fn restore_reserved_assets(&mut self, agent_index: usize, removed: ReservedAssets) {
        if removed.gold > Gold::ZERO {
            self.agents[agent_index].gold = self.agents[agent_index]
                .gold
                .checked_add(removed.gold)
                .expect("restoring reserved gold cannot overflow");
        }
        for (good, qty) in removed.stock {
            self.agents[agent_index].stock.add(good, qty);
        }
    }

    fn cancel_changed_live_quotes(&mut self) {
        let mut index = 0;
        while index < self.live_quotes.len() {
            if self.live_quote_changed(index) {
                self.cancel_existing(Some(index));
            } else {
                index += 1;
            }
        }
    }

    fn cancel_changed_live_quotes_for_agents(&mut self, agents: &[AgentId]) {
        let mut index = 0;
        while index < self.live_quotes.len() {
            if agents.contains(&self.live_quotes[index].agent) && self.live_quote_changed(index) {
                self.cancel_existing(Some(index));
            } else {
                index += 1;
            }
        }
    }

    fn live_quote_changed(&self, quote_index: usize) -> bool {
        let quote = self.live_quotes[quote_index];
        let Some(agent_index) = self.agent_index_for(quote.agent) else {
            return true;
        };
        let Some(agent) = self.available_agent(agent_index, Some(quote_index)) else {
            return true;
        };
        let belief = belief_for(&self.agents[agent_index], quote.good);
        match quote.side {
            OrderSide::Bid => {
                let Some(reservation) = agent.reservation_bid(quote.good, quote.qty) else {
                    return true;
                };
                let limit = belief.shade_bid(reservation).min(agent.gold);
                quote.reservation != reservation || quote.limit != limit || limit == Gold::ZERO
            }
            OrderSide::Ask => {
                let Some(reservation) = agent.reservation_ask(quote.good, quote.qty) else {
                    return true;
                };
                let limit = belief.shade_ask(reservation);
                quote.reservation != reservation || quote.limit != limit
            }
        }
    }

    fn cancel_existing(&mut self, existing: Option<usize>) {
        if let Some(index) = existing {
            let quote = self.live_quotes.remove(index);
            if let Some(book_index) = self.books.iter().position(|book| book.good == quote.good) {
                self.books[book_index].cancel(
                    quote.agent,
                    quote.side,
                    quote.good,
                    quote.seq,
                    &mut self.reservations,
                );
            }
        }
    }

    fn nudge_unfilled_quotes(&mut self, filled: &[FillKey]) {
        let live_quotes = self.live_quotes.clone();
        for quote in live_quotes {
            if filled.iter().any(|filled| {
                filled.agent == quote.agent
                    && filled.side == quote.side
                    && filled.good == quote.good
            }) {
                continue;
            }
            let Some(agent_index) = self.agent_index_for(quote.agent) else {
                continue;
            };
            let agent = &mut self.agents[agent_index];
            match quote.side {
                OrderSide::Bid => {
                    belief_mut(agent, quote.good).nudge_unfilled_bid(quote.reservation, self.tick.0)
                }
                OrderSide::Ask => {
                    belief_mut(agent, quote.good).nudge_unfilled_ask(quote.reservation, self.tick.0)
                }
            }
        }
    }

    fn observe_tick_trades(&mut self, tick_trades: &[Trade]) {
        if tick_trades.is_empty() {
            return;
        }

        let mut watchers: BTreeMap<GoodId, BTreeSet<AgentId>> = BTreeMap::new();
        for trade in tick_trades {
            let agents = watchers.entry(trade.good).or_default();
            agents.insert(trade.buyer);
            agents.insert(trade.seller);
        }
        for quote in &self.live_quotes {
            watchers.entry(quote.good).or_default().insert(quote.agent);
        }

        for trade in tick_trades {
            let Some(agents) = watchers.get(&trade.good) else {
                continue;
            };
            for agent in agents {
                if let Some(index) = self.agent_index_for(*agent) {
                    belief_mut(&mut self.agents[index], trade.good)
                        .observe(trade.price, self.tick.0);
                }
            }
        }
    }

    fn record_realized_trade_price(&mut self, trade: &Trade) {
        if trade.qty == 0 {
            return;
        }
        self.realized_prices.insert(trade.good, trade.price);
    }

    fn mature_waiting_projects(&mut self) {
        let mut lots = Vec::new();
        for project in &mut self.m2_projects {
            if let Some(lot) = mature_project(project, self.tick) {
                lots.push(lot);
            }
        }
        for lot in lots {
            if let Some(agent_index) = self.agent_index_for(lot.owner) {
                self.agents[agent_index]
                    .stock
                    .add(lot.good, lot.qty_remaining);
            }
            self.project_output_lots.push(lot);
        }
    }

    fn agent_schedules(&self) -> Vec<(AgentId, AgioSchedule)> {
        let debt_views = self.agent_debt_views();
        self.agent_order
            .iter()
            .map(|index| {
                let agent = &self.agents[*index];
                let view = &debt_views[*index];
                let gold = self.free_gold_after_all_reserves(agent.id);
                (
                    agent.id,
                    agent.derive_agio_schedule_from_claims_at_gold(
                        gold,
                        &view.receivables,
                        &view.payables,
                        self.tick,
                    ),
                )
            })
            .collect()
    }

    fn agent_debt_views(&self) -> Vec<AgentDebtView> {
        let mut views = vec![AgentDebtView::default(); self.agents.len()];
        for debt in self.debts.iter().filter(|debt| debt.is_open()) {
            if let CreditLender::Agent(lender) = debt.lender {
                if let Some(index) = self.agent_index_for(lender) {
                    views[index].receivables.push(debt.clone());
                }
            }
            if let Some(index) = self.agent_index_for(debt.borrower) {
                views[index].payables.push(debt.clone());
            }
        }
        for (agent, horizon, due) in self.loan_reservations.future_due_entries() {
            if let Some(index) = self.agent_index_for(*agent) {
                views[index]
                    .payables
                    .push(self.reserved_future_due_contract(*agent, *horizon, *due));
            }
        }
        views
    }

    fn debt_view_for_agent(&self, agent: AgentId) -> AgentDebtView {
        let mut view = AgentDebtView::default();
        for debt in self.debts.iter().filter(|debt| debt.is_open()) {
            if debt.lender == CreditLender::Agent(agent) {
                view.receivables.push(debt.clone());
            }
            if debt.borrower == agent {
                view.payables.push(debt.clone());
            }
        }
        for (entry, horizon, due) in self.loan_reservations.future_due_entries() {
            if *entry == agent {
                view.payables
                    .push(self.reserved_future_due_contract(agent, *horizon, *due));
            }
        }
        view
    }

    fn reserved_future_due_contract(
        &self,
        borrower: AgentId,
        horizon: u8,
        due: Gold,
    ) -> DebtContract {
        DebtContract {
            id: DebtId(0),
            lender: CreditLender::Agent(AgentId(0)),
            borrower,
            opened_tick: self.tick,
            due_tick: Tick(self.tick.0.saturating_add(u64::from(horizon))),
            principal: Gold(1),
            due,
            paid: Gold::ZERO,
            state: DebtState::Open,
            purpose: DebtPurpose::Consumption,
            funding: CreditSource::Commodity,
        }
    }

    fn schedule_for_agent(&self, agent: AgentId) -> Option<AgioSchedule> {
        let index = self.agent_index_for(agent)?;
        let view = self.debt_view_for_agent(agent);
        let gold = self.free_gold_after_all_reserves(agent);
        Some(self.agents[index].derive_agio_schedule_from_claims_at_gold(
            gold,
            &view.receivables,
            &view.payables,
            self.tick,
        ))
    }

    fn abandon_unviable_projects(&mut self, schedules: &[(AgentId, AgioSchedule)]) {
        let to_abandon = self
            .m2_projects
            .iter()
            .enumerate()
            .filter_map(|(index, project)| {
                self.project_should_abandon(project, schedules)
                    .then_some(index)
            })
            .collect::<Vec<_>>();

        for project_index in to_abandon {
            let owner = self.m2_projects[project_index].owner;
            let loss = if let Some(agent_index) = self.agent_index_for(owner) {
                let project = &mut self.m2_projects[project_index];
                let stock = &mut self.agents[agent_index].stock;
                abandon_project(project, stock)
            } else {
                let mut discarded_salvage = Stock::new(self.max_good_id);
                abandon_project(&mut self.m2_projects[project_index], &mut discarded_salvage)
            };
            self.capital_labor_consumed = self
                .capital_labor_consumed
                .saturating_add(loss.labor_consumed);
            self.capital_goods_consumed = self
                .capital_goods_consumed
                .saturating_add(loss.goods_consumed);
            self.capital_gold_loss = self.capital_gold_loss.saturating_add(loss.gold_loss);
            self.release_completed_project_reserves();
        }
    }

    fn project_should_abandon(
        &self,
        project: &M2Project,
        schedules: &[(AgentId, AgioSchedule)],
    ) -> bool {
        if !matches!(
            project.state,
            M2ProjectState::Forming | M2ProjectState::Waiting
        ) {
            return false;
        }
        let Some(line) = find_line(&self.project_lines, project.line) else {
            return true;
        };
        if project.state == M2ProjectState::Forming
            && self.tick >= project.maturity
            && project.labor_advanced < line.required_labor
        {
            return true;
        }
        let Some(schedule) = self.schedule_for_agent_from(project.owner, schedules) else {
            return true;
        };
        let horizon = remaining_project_horizon(project, self.tick);
        // No ordinal valuation at this horizon => the future product is
        // unvaluable to the owner, so the project is unviable. Never fall back
        // to face value (a hidden zero-discount path).
        let present_value = schedule
            .present_value(project.expected_revenue, horizon)
            .unwrap_or(Gold::ZERO);
        let Some(owner_index) = self.agent_index_for(project.owner) else {
            return false;
        };
        present_value < project_salvage_value(&self.agents[owner_index], project)
    }

    fn plan_projects_and_hire(&mut self, schedules: &[(AgentId, AgioSchedule)]) {
        for order_pos in 0..self.agent_order.len() {
            let agent_index = self.agent_order[order_pos];
            if !self.agent_can_own_project(agent_index) {
                continue;
            }
            self.start_funded_project_plan(agent_index);
            self.ensure_project_started(agent_index, schedules);
            self.post_hire_for_projects(agent_index, schedules);
        }
    }

    fn agent_can_own_project(&self, agent_index: usize) -> bool {
        self.agents[agent_index]
            .roles
            .iter()
            .any(|role| matches!(role, Role::Producer | Role::Capitalist))
    }

    fn ensure_project_started(
        &mut self,
        agent_index: usize,
        schedules: &[(AgentId, AgioSchedule)],
    ) {
        let owner = self.agents[agent_index].id;
        if self.owner_has_project(owner) {
            return;
        }
        let Some(schedule) = self.schedule_for_agent_from(owner, schedules) else {
            return;
        };

        struct ProjectCandidate {
            surplus: u64,
            line: ProjectLine,
            expected_revenue: Gold,
            input_cost_basis: Gold,
            input_goods: Vec<(GoodId, u32)>,
        }

        let mut best: Option<ProjectCandidate> = None;
        for line in &self.project_lines {
            if self.owner_has_active_project_plan_for_line(owner, line.id) {
                continue;
            }
            let expected_revenue = expected_revenue_for(&self.agents[agent_index], line);
            // Skip any line the owner cannot value ordinally at its horizon —
            // no face-value fallback.
            let Some(present_value) = schedule.present_value(expected_revenue, line.period_len)
            else {
                continue;
            };
            let input_cost_basis = input_cost_basis(&self.agents[agent_index], &line.input_goods);
            let expected_cost =
                Gold(u64::from(line.required_labor)).saturating_add(input_cost_basis);
            if present_value <= expected_cost {
                continue;
            }
            let input_goods = committed_input_goods(line);
            if !input_goods
                .iter()
                .all(|(good, qty)| self.project_input_stock_available(agent_index, *good) >= *qty)
            {
                continue;
            }
            if !self.has_feasible_first_project_funding_step(
                agent_index,
                line,
                input_cost_basis,
                present_value,
            ) {
                continue;
            }
            let surplus = present_value.0 - expected_cost.0;
            let replace = best
                .as_ref()
                .map(|best| {
                    surplus > best.surplus
                        || (surplus == best.surplus
                            && (line.period_len, line.id) > (best.line.period_len, best.line.id))
                })
                .unwrap_or(true);
            if replace {
                best = Some(ProjectCandidate {
                    surplus,
                    line: line.clone(),
                    expected_revenue,
                    input_cost_basis,
                    input_goods,
                });
            }
        }
        let Some(ProjectCandidate {
            line,
            expected_revenue,
            input_cost_basis,
            input_goods,
            ..
        }) = best
        else {
            return;
        };

        // Commit the line's input goods by actually removing them from the
        // owner's stock; skip the project if they are not on hand. (M2 built-in
        // lines have no inputs, so this is a no-op for them.)
        if !input_goods.is_empty() {
            let mut removed_inputs = Vec::new();
            for (good, qty) in &input_goods {
                if self.agents[agent_index].stock.remove(*good, *qty) {
                    removed_inputs.push((*good, *qty));
                } else {
                    for (removed_good, removed_qty) in removed_inputs {
                        self.agents[agent_index]
                            .stock
                            .add(removed_good, removed_qty);
                    }
                    return;
                }
            }
        }

        let project = start_project(
            owner,
            &line,
            M2ProjectId(self.next_m2_project_id),
            self.tick,
            expected_revenue,
            input_cost_basis,
        );
        self.next_m2_project_id = self.next_m2_project_id.saturating_add(1);
        self.tick_self_funded_project_starts.push((owner, line.id));
        self.m2_projects.push(project);
    }

    fn start_funded_project_plan(&mut self, agent_index: usize) -> bool {
        let owner = self.agents[agent_index].id;
        if self.owner_has_project(owner) {
            return false;
        }
        let plan_ids = self
            .project_funding_plans
            .iter()
            .filter(|plan| {
                plan.owner == owner
                    && plan.started_project.is_none()
                    && plan.reserved_gold > Gold::ZERO
                    && plan.expires_tick > self.tick
            })
            .map(|plan| plan.id)
            .collect::<Vec<_>>();
        for plan_id in plan_ids {
            if self.start_project_from_plan(agent_index, plan_id) {
                return true;
            }
        }
        false
    }

    fn start_project_from_plan(&mut self, agent_index: usize, plan_id: ProjectPlanId) -> bool {
        let Some(plan_pos) = self
            .project_funding_plans
            .iter()
            .position(|plan| plan.id == plan_id)
        else {
            return false;
        };
        let plan = self.project_funding_plans[plan_pos].clone();
        let Some(line) = find_line(&self.project_lines, plan.line).cloned() else {
            return false;
        };
        let input_goods = committed_input_goods(&line);
        if !input_goods
            .iter()
            .all(|(good, qty)| self.project_input_stock_available(agent_index, *good) >= *qty)
        {
            return false;
        }
        if line.required_labor > 0
            && self.free_gold_for_project_plan(plan.owner, plan.id) == Gold::ZERO
        {
            return false;
        }
        let input_cost_basis = input_cost_basis(&self.agents[agent_index], &line.input_goods);
        if !input_goods.is_empty() {
            let mut removed_inputs = Vec::new();
            for (good, qty) in &input_goods {
                if self.agents[agent_index].stock.remove(*good, *qty) {
                    removed_inputs.push((*good, *qty));
                } else {
                    for (removed_good, removed_qty) in removed_inputs {
                        self.agents[agent_index]
                            .stock
                            .add(removed_good, removed_qty);
                    }
                    return false;
                }
            }
        }

        let project_id = M2ProjectId(self.next_m2_project_id);
        let project = start_project(
            plan.owner,
            &line,
            project_id,
            self.tick,
            plan.expected_revenue,
            input_cost_basis,
        );
        self.next_m2_project_id = self.next_m2_project_id.saturating_add(1);
        self.m2_projects.push(project);
        if let Some(plan) = self.project_funding_plans.get_mut(plan_pos) {
            plan.started_project = Some(project_id);
            plan.input_cost_basis = input_cost_basis;
            plan.required_labor = line.required_labor;
        }
        self.link_project_funding_debts(plan_id, project_id);
        true
    }

    fn link_project_funding_debts(&mut self, plan_id: ProjectPlanId, project_id: M2ProjectId) {
        for debt in &mut self.debts {
            if let DebtPurpose::ProjectFunding { plan, project } = &mut debt.purpose {
                if *plan == plan_id {
                    *project = Some(project_id);
                }
            }
        }
        for trade in &mut self.loan_trades {
            if trade.purpose.project_plan() == Some(plan_id) {
                trade.project = Some(project_id);
            }
        }
    }

    fn schedule_for_agent_from(
        &self,
        agent: AgentId,
        schedules: &[(AgentId, AgioSchedule)],
    ) -> Option<AgioSchedule> {
        schedules
            .iter()
            .find(|(entry, _)| *entry == agent)
            .map(|(_, schedule)| schedule.clone())
            .or_else(|| self.schedule_for_agent(agent))
    }

    fn project_input_stock_available(&self, agent_index: usize, good: GoodId) -> u32 {
        let agent = &self.agents[agent_index];
        agent
            .stock
            .get(good)
            .saturating_sub(self.reservations.reserved_stock(agent.id, good))
            .saturating_sub(agent.stock_reserved_for_near_wants(good))
    }

    fn has_feasible_first_project_funding_step(
        &self,
        agent_index: usize,
        line: &ProjectLine,
        input_cost_basis: Gold,
        present_value: Gold,
    ) -> bool {
        if line.required_labor == 0 {
            return true;
        }
        let owner = self.agents[agent_index].id;
        let first_hire_bid = Gold(
            present_value
                .saturating_sub(input_cost_basis)
                .0
                .checked_div(u64::from(line.required_labor))
                .unwrap_or(0),
        );
        if first_hire_bid == Gold::ZERO {
            return false;
        }
        // The actual first hire order is bounded by free gold, so a positive
        // free balance is enough to take the next funding step. This prevents
        // input debit with no funding path while avoiding an all-labor-upfront
        // requirement.
        self.free_gold_after_all_reserves(owner) > Gold::ZERO
    }

    fn owner_has_project(&self, owner: AgentId) -> bool {
        self.m2_projects
            .iter()
            .any(|project| project.owner == owner)
    }

    fn owner_has_forming_project(&self, owner: AgentId) -> bool {
        self.m2_projects
            .iter()
            .any(|project| project.owner == owner && project.state == M2ProjectState::Forming)
    }

    fn post_hire_for_projects(
        &mut self,
        agent_index: usize,
        schedules: &[(AgentId, AgioSchedule)],
    ) {
        let owner = self.agents[agent_index].id;
        let Some(schedule) = schedules
            .iter()
            .find(|(agent, _)| *agent == owner)
            .map(|(_, schedule)| schedule.clone())
        else {
            return;
        };
        let project_ids = self
            .m2_projects
            .iter()
            .filter(|project| project.owner == owner && project.state == M2ProjectState::Forming)
            .map(|project| project.id)
            .collect::<Vec<_>>();
        for project_id in project_ids {
            if self.labor_book.has_live(owner, FactorSide::Hire) {
                continue;
            }
            let Some(max_wage) = self.project_max_wage(project_id, &schedule) else {
                continue;
            };
            if max_wage == Gold::ZERO {
                continue;
            }
            let free_gold = self
                .project_plan_for_project(project_id)
                .map(|plan| self.free_gold_for_project_plan(owner, plan))
                .unwrap_or_else(|| self.free_gold_after_all_reserves(owner));
            let wage_limit = max_wage.min(free_gold);
            if wage_limit == Gold::ZERO {
                continue;
            }
            self.seq += 1;
            let order = LaborOrder {
                agent: owner,
                side: FactorSide::Hire,
                wage_limit,
                qty: 1,
                seq: self.seq,
                expires_tick: self.tick.0 + ORDER_TTL,
            };
            let Some(amount) = order.wage_limit.mul_qty(order.qty) else {
                continue;
            };
            let available_gold = self
                .project_plan_for_project(project_id)
                .map(|plan| self.free_gold_for_project_plan(owner, plan))
                .unwrap_or_else(|| self.free_gold_after_all_reserves(owner));
            if available_gold < amount {
                continue;
            }
            if !self.labor_reservations.reserve_order(&self.agents, &order) {
                continue;
            }
            let trades = {
                let money_system = if self.m3_enabled {
                    self.money_system.as_mut()
                } else {
                    None
                };
                let mut market = LaborMarketView {
                    agents: &mut self.agents,
                    reservations: &mut self.labor_reservations,
                    projects: &mut self.m2_projects,
                    lines: &self.project_lines,
                    money_system,
                };
                self.labor_book
                    .add_order(order, Some(project_id), self.tick.0, &mut market)
            };
            self.apply_project_labor_funding(&trades);
            self.record_labor_trades_used(&trades);
            self.labor_trades.extend(trades);
        }
    }

    fn apply_project_labor_funding(&mut self, trades: &[LaborTrade]) {
        for trade in trades {
            let Some(payment) = trade.wage.mul_qty(trade.qty) else {
                continue;
            };
            let Some(plan_id) = self.project_plan_for_project(trade.project) else {
                continue;
            };
            if let Some(plan) = self
                .project_funding_plans
                .iter_mut()
                .find(|plan| plan.id == plan_id)
            {
                plan.reserved_gold = plan.reserved_gold.saturating_sub(payment);
            }
        }
    }

    fn project_max_wage(&self, project_id: M2ProjectId, schedule: &AgioSchedule) -> Option<Gold> {
        let project = self
            .m2_projects
            .iter()
            .find(|project| project.id == project_id)?;
        let line = find_line(&self.project_lines, project.line)?;
        let remaining_labor = line.required_labor.saturating_sub(project.labor_advanced);
        if remaining_labor == 0 {
            return None;
        }
        if let Some(plan_id) = self.project_plan_for_project(project_id) {
            let reserved = self.reserved_project_gold_for_plan(plan_id);
            if reserved > Gold::ZERO {
                return Some(Gold(reserved.0 / u64::from(remaining_labor)).max(Gold(1)));
            }
        }
        let horizon = remaining_project_horizon(project, self.tick);
        // No ordinal valuation => no wage bid (never bid against face value).
        let present_value = schedule.present_value(project.expected_revenue, horizon)?;
        let remaining_surplus = present_value
            .saturating_sub(project.advanced_gold)
            .saturating_sub(project.input_cost_basis);
        Some(Gold(remaining_surplus.0 / u64::from(remaining_labor)))
    }

    fn post_labor_asks(&mut self) {
        let debt_views = self.agent_debt_views();
        for order_pos in 0..self.agent_order.len() {
            let agent_index = self.agent_order[order_pos];
            let agent_id = self.agents[agent_index].id;
            let live_order = self.labor_book.live_order(agent_id, FactorSide::Work);
            if live_order.is_none()
                && self
                    .labor_reservations
                    .reserved_labor(agent_id)
                    .saturating_add(self.tick_labor_used(agent_id))
                    >= self.agents[agent_index].labor_capacity
            {
                continue;
            }
            let view = &debt_views[agent_index];
            let wage_limit = self.agents[agent_index].reservation_labor_ask_from_claims(
                1,
                &view.receivables,
                &view.payables,
                self.tick,
            );
            match (live_order, wage_limit) {
                (Some(order), Some(wage_limit)) if order.wage_limit == wage_limit => continue,
                (Some(_), wage_limit) => {
                    self.labor_book.cancel(
                        agent_id,
                        FactorSide::Work,
                        &mut self.labor_reservations,
                    );
                    if wage_limit.is_none() {
                        continue;
                    }
                }
                (None, None) => continue,
                (None, Some(_)) => {}
            }
            if self
                .labor_reservations
                .reserved_labor(agent_id)
                .saturating_add(self.tick_labor_used(agent_id))
                >= self.agents[agent_index].labor_capacity
            {
                continue;
            }
            let Some(wage_limit) = wage_limit else {
                continue;
            };
            self.seq += 1;
            let order = LaborOrder {
                agent: agent_id,
                side: FactorSide::Work,
                wage_limit,
                qty: 1,
                seq: self.seq,
                expires_tick: self.tick.0 + ORDER_TTL,
            };
            if !self.labor_reservations.reserve_order(&self.agents, &order) {
                continue;
            }
            let trades = {
                let money_system = if self.m3_enabled {
                    self.money_system.as_mut()
                } else {
                    None
                };
                let mut market = LaborMarketView {
                    agents: &mut self.agents,
                    reservations: &mut self.labor_reservations,
                    projects: &mut self.m2_projects,
                    lines: &self.project_lines,
                    money_system,
                };
                self.labor_book
                    .add_order(order, None, self.tick.0, &mut market)
            };
            self.record_labor_trades_used(&trades);
            self.labor_trades.extend(trades);
        }
    }

    fn tick_labor_used(&self, agent: AgentId) -> u32 {
        self.tick_labor_used
            .iter()
            .find(|(entry, _)| *entry == agent)
            .map(|(_, labor)| *labor)
            .unwrap_or(0)
    }

    fn capture_metric_observation(&mut self, tick_trades: &[Trade]) {
        if self.metric_observation_accumulator.is_none() {
            return;
        }

        let labor_capacity = self.agents.iter().fold(0u32, |total, agent| {
            total.saturating_add(agent.labor_capacity)
        });
        let labor_used = self
            .tick_labor_used
            .iter()
            .fold(0u32, |total, (_, used)| total.saturating_add(*used));
        #[cfg(debug_assertions)]
        {
            let labor_used_by_agent = self.agents.iter().fold(0u32, |total, agent| {
                total.saturating_add(self.tick_labor_used(agent.id))
            });
            debug_assert_eq!(labor_used, labor_used_by_agent);
        }
        debug_assert!(labor_used <= labor_capacity);

        let accumulator = self
            .metric_observation_accumulator
            .as_mut()
            .expect("metric accumulator exists after early return");
        let observation = accumulator.observe(MetricObservationInput {
            tick: self.tick.0,
            agents: &self.agents,
            initial_agents: &self.initial_agents,
            money_system: self.money_system.as_ref(),
            receipts: &self.cantillon_receipts,
            trades: &self.trades,
            tick_trades,
            consumed_goods: &self.metric_consumed_goods,
            money_good: self.money.money_good(),
            stock_goods: &self.market_goods,
            labor_capacity,
            labor_used,
        });
        self.metric_observations.push(observation);
        self.metric_consumed_goods.clear();
    }

    fn capture_money_audit(&mut self) {
        if !self.money_audit_enabled {
            return;
        }
        let Some(money_system) = &self.money_system else {
            return;
        };
        let mut rows = self
            .agents
            .iter()
            .map(|agent| {
                let balance = money_system.balance_snapshot(agent.id);
                let public_specie = balance
                    .as_ref()
                    .map(|balance| balance.public_specie)
                    .unwrap_or(Gold::ZERO);
                let public_fiat = balance
                    .as_ref()
                    .map(|balance| balance.public_fiat)
                    .unwrap_or(Gold::ZERO);
                let demand_claims = balance
                    .as_ref()
                    .map(|balance| balance.demand_claims_total())
                    .unwrap_or(Gold::ZERO);
                let spendable_money = balance
                    .as_ref()
                    .map(|balance| balance.spendable_total())
                    .unwrap_or(Gold::ZERO);
                MoneyAuditRecord {
                    tick: self.tick.0,
                    agent: agent.id,
                    public_specie,
                    public_fiat,
                    demand_claims,
                    spendable_money,
                }
            })
            .collect::<Vec<_>>();
        rows.sort_by_key(|row| row.agent);
        self.money_audit.extend(rows);
    }

    fn capture_bank_audit(&mut self) {
        if !self.bank_audit_enabled {
            return;
        }
        let mut rows = self
            .banks
            .iter()
            .map(|bank| BankAuditRecord {
                tick: self.tick.0,
                bank: bank.id,
                reserves: bank.reserves,
                demand_deposits: bank.demand_deposits,
                time_deposits: bank.time_deposits,
                loans_outstanding: bank.loans_outstanding,
                fiduciary_issued: bank.fiduciary_issued,
                reserve_ratio_bps: bank.reserve_ratio_bps,
                convertible: bank.convertible,
                policy_enabled: bank.policy.enabled,
                policy_max_new_fiduciary_per_tick: bank.policy.max_new_fiduciary_per_tick,
            })
            .collect::<Vec<_>>();
        rows.sort_by_key(|row| row.bank);
        self.bank_audit.extend(rows);
    }

    fn record_metric_consumption(&mut self, agent_index: usize, provisions: &TickProvisions) {
        if self.metric_observation_accumulator.is_none() {
            return;
        }
        let agent_id = self.agents[agent_index].id;
        let metric_consumed_goods = &mut self.metric_consumed_goods;
        for (want, qty) in self.agents[agent_index]
            .scale
            .iter()
            .zip(&provisions.allocated)
        {
            if let WantKind::Good(good) = want.kind {
                if *qty > 0 {
                    metric_consumed_goods.push((agent_id, good, *qty));
                }
            }
        }
    }

    fn add_tick_labor_used(&mut self, agent: AgentId, labor: u32) {
        if let Some((_, used)) = self
            .tick_labor_used
            .iter_mut()
            .find(|(entry, _)| *entry == agent)
        {
            *used = used.saturating_add(labor);
        } else {
            self.tick_labor_used.push((agent, labor));
            self.tick_labor_used.sort_by_key(|(entry, _)| *entry);
        }
    }

    fn record_labor_trades_used(&mut self, trades: &[LaborTrade]) {
        for trade in trades {
            self.add_tick_labor_used(trade.worker, trade.qty);
        }
    }

    fn post_loan_orders(&mut self, schedules: &[(AgentId, AgioSchedule)]) {
        for (agent, initial_schedule) in schedules {
            if self.owner_has_forming_project(*agent) {
                continue;
            }
            let mut schedule = initial_schedule.clone();
            for horizon in [1u8, 2, 4, 7] {
                if let Some(future_limit) = schedule.min_future_due_for_lending(Gold(1), horizon) {
                    if self.post_loan_order(
                        *agent,
                        LoanSide::Lend,
                        future_limit,
                        horizon,
                        LoanPurpose::Consumption,
                    ) {
                        let Some(updated) = self.schedule_for_agent(*agent) else {
                            break;
                        };
                        schedule = updated;
                    }
                }
            }
        }
        self.post_project_funding_borrows();
        for (agent, initial_schedule) in schedules {
            let mut schedule = initial_schedule.clone();
            for horizon in [1u8, 2, 4, 7] {
                if let Some(future_limit) = schedule.max_future_due_for_borrowing(Gold(1), horizon)
                {
                    if self.post_loan_order(
                        *agent,
                        LoanSide::Borrow,
                        future_limit,
                        horizon,
                        LoanPurpose::Consumption,
                    ) {
                        let Some(updated) = self.schedule_for_agent(*agent) else {
                            break;
                        };
                        schedule = updated;
                    }
                }
            }
        }
    }

    fn post_loan_orders_m3(&mut self, schedules: &[(AgentId, AgioSchedule)]) {
        for (agent, initial_schedule) in schedules {
            if self.owner_has_forming_project(*agent) {
                continue;
            }
            let mut schedule = initial_schedule.clone();
            for horizon in [1u8, 2, 4, 7] {
                if let Some(future_limit) = schedule.min_future_due_for_lending(Gold(1), horizon) {
                    if self.post_loan_order(
                        *agent,
                        LoanSide::Lend,
                        future_limit,
                        horizon,
                        LoanPurpose::Consumption,
                    ) {
                        let Some(updated) = self.schedule_for_agent(*agent) else {
                            break;
                        };
                        schedule = updated;
                    }
                }
            }
        }
        self.post_bank_lend_orders(schedules);
        self.post_issuer_lend_orders(schedules);
        self.post_project_funding_borrows();
        self.post_consumption_borrows(schedules);
    }

    fn post_consumption_borrows(&mut self, schedules: &[(AgentId, AgioSchedule)]) {
        for (agent, initial_schedule) in schedules {
            let mut schedule = initial_schedule.clone();
            for horizon in [1u8, 2, 4, 7] {
                if let Some(future_limit) = schedule.max_future_due_for_borrowing(Gold(1), horizon)
                {
                    if self.post_loan_order(
                        *agent,
                        LoanSide::Borrow,
                        future_limit,
                        horizon,
                        LoanPurpose::Consumption,
                    ) {
                        let Some(updated) = self.schedule_for_agent(*agent) else {
                            break;
                        };
                        schedule = updated;
                    }
                }
            }
        }
    }

    fn post_bank_lend_orders(&mut self, schedules: &[(AgentId, AgioSchedule)]) {
        let bank_ids = self.banks.iter().map(|bank| bank.id).collect::<Vec<_>>();
        for bank in bank_ids {
            while self.post_bank_lend_order(bank, schedules) {}
        }
    }

    fn post_bank_lend_order(
        &mut self,
        bank_id: BankId,
        schedules: &[(AgentId, AgioSchedule)],
    ) -> bool {
        let Some((bank, present, future_limit, horizon, lender, funding)) =
            self.banks.iter().find_map(|bank| {
                if bank.id != bank_id {
                    return None;
                }
                let (present, future_limit) =
                    one_unit_policy_quote(bank.policy.loan_present, bank.policy.loan_future_due)?;
                let capacity = self
                    .loan_reservations
                    .bank_fiduciary_capacity(bank, self.regime);
                let lender = CreditLender::Bank(bank.id);
                let funding = CreditSource::BankFiduciary(bank.id);
                if capacity < present {
                    return None;
                }
                let live_supply = self.loan_book.live_lender_order_count(
                    lender,
                    funding,
                    present,
                    future_limit,
                    bank.policy.loan_horizon,
                );
                let demand = self.policy_lend_order_demand(
                    present,
                    future_limit,
                    bank.policy.loan_horizon,
                    schedules,
                );
                if live_supply >= demand {
                    return None;
                }
                Some((
                    bank.id,
                    present,
                    future_limit,
                    bank.policy.loan_horizon,
                    lender,
                    funding,
                ))
            })
        else {
            return false;
        };
        self.seq += 1;
        let order = LoanOrder {
            agent: bank_order_agent(bank),
            lender,
            side: LoanSide::Lend,
            present,
            future_limit,
            horizon,
            seq: self.seq,
            expires_tick: self.tick.0 + ORDER_TTL,
            purpose: LoanPurpose::Consumption,
            funding,
        };
        if !self.loan_reservations.reserve_order_m3(
            &self.agents,
            &order,
            &self.banks,
            &self.issuers,
            self.regime,
        ) {
            return false;
        }
        let trades = {
            let money_system = self
                .money_system
                .as_mut()
                .expect("M3 bank order requires money system");
            self.loan_book.add_order_m3(
                order,
                self.tick.0,
                LoanM3Context {
                    agents: &mut self.agents,
                    reservations: &mut self.loan_reservations,
                    debts: &mut self.debts,
                    next_debt_id: &mut self.next_debt_id,
                    money_system,
                    banks: &mut self.banks,
                    issuers: &mut self.issuers,
                    regime: self.regime,
                },
            )
        };
        self.apply_project_loan_trades(&trades);
        self.loan_trades.extend(trades);
        true
    }

    fn post_issuer_lend_orders(&mut self, schedules: &[(AgentId, AgioSchedule)]) {
        let issuer_ids = self
            .issuers
            .iter()
            .map(|issuer| issuer.id)
            .collect::<Vec<_>>();
        for issuer in issuer_ids {
            while self.post_issuer_lend_order(issuer, schedules) {}
        }
    }

    fn post_issuer_lend_order(
        &mut self,
        issuer_id: crate::ledger::IssuerId,
        schedules: &[(AgentId, AgioSchedule)],
    ) -> bool {
        let Some((issuer, present, future_limit, horizon, lender, funding)) =
            self.issuers.iter().find_map(|issuer| {
                if issuer.id != issuer_id {
                    return None;
                }
                let (present, future_limit) = one_unit_policy_quote(
                    issuer.policy.loan_present,
                    issuer.policy.loan_future_due,
                )?;
                let capacity = self
                    .loan_reservations
                    .issuer_fiat_credit_capacity(issuer, self.regime);
                let lender = CreditLender::Issuer(issuer.id);
                let funding = CreditSource::FiatCredit(issuer.id);
                if capacity < present {
                    return None;
                }
                let live_supply = self.loan_book.live_lender_order_count(
                    lender,
                    funding,
                    present,
                    future_limit,
                    issuer.policy.loan_horizon,
                );
                let demand = self.policy_lend_order_demand(
                    present,
                    future_limit,
                    issuer.policy.loan_horizon,
                    schedules,
                );
                if live_supply >= demand {
                    return None;
                }
                Some((
                    issuer.id,
                    present,
                    future_limit,
                    issuer.policy.loan_horizon,
                    lender,
                    funding,
                ))
            })
        else {
            return false;
        };
        self.seq += 1;
        let order = LoanOrder {
            agent: issuer_order_agent(issuer),
            lender,
            side: LoanSide::Lend,
            present,
            future_limit,
            horizon,
            seq: self.seq,
            expires_tick: self.tick.0 + ORDER_TTL,
            purpose: LoanPurpose::Consumption,
            funding,
        };
        if !self.loan_reservations.reserve_order_m3(
            &self.agents,
            &order,
            &self.banks,
            &self.issuers,
            self.regime,
        ) {
            return false;
        }
        let trades = {
            let money_system = self
                .money_system
                .as_mut()
                .expect("M3 issuer order requires money system");
            self.loan_book.add_order_m3(
                order,
                self.tick.0,
                LoanM3Context {
                    agents: &mut self.agents,
                    reservations: &mut self.loan_reservations,
                    debts: &mut self.debts,
                    next_debt_id: &mut self.next_debt_id,
                    money_system,
                    banks: &mut self.banks,
                    issuers: &mut self.issuers,
                    regime: self.regime,
                },
            )
        };
        self.apply_project_loan_trades(&trades);
        self.loan_trades.extend(trades);
        true
    }

    fn policy_lend_order_demand(
        &self,
        present: Gold,
        future_limit: Gold,
        horizon: u8,
        schedules: &[(AgentId, AgioSchedule)],
    ) -> usize {
        self.loan_book
            .crossable_borrow_count(present, future_limit, horizon)
            .saturating_add(self.potential_project_borrow_demand(present, future_limit, horizon))
            .saturating_add(self.potential_consumption_borrow_demand(
                present,
                future_limit,
                horizon,
                schedules,
            ))
    }

    fn potential_consumption_borrow_demand(
        &self,
        present: Gold,
        future_limit: Gold,
        horizon: u8,
        schedules: &[(AgentId, AgioSchedule)],
    ) -> usize {
        schedules
            .iter()
            .filter(|(agent, schedule)| {
                if self
                    .loan_book
                    .has_live(*agent, LoanSide::Borrow, present, horizon)
                {
                    return false;
                }
                match schedule.max_future_due_for_borrowing(present, horizon) {
                    Some(limit) => limit >= future_limit,
                    None => false,
                }
            })
            .count()
    }

    fn potential_project_borrow_demand(
        &self,
        present: Gold,
        future_limit: Gold,
        horizon: u8,
    ) -> usize {
        let mut demand = 0usize;
        for order_pos in 0..self.agent_order.len() {
            let agent_index = self.agent_order[order_pos];
            if !self.agent_can_own_project(agent_index) {
                continue;
            }
            let owner = self.agents[agent_index].id;
            if self.owner_has_project(owner)
                || self.free_gold_after_all_reserves(owner) > Gold::ZERO
            {
                continue;
            }
            for line in &self.project_lines {
                if self
                    .tick_self_funded_project_starts
                    .iter()
                    .any(|(agent, started_line)| *agent == owner && *started_line == line.id)
                    || self.owner_has_active_project_plan_for_line(owner, line.id)
                {
                    continue;
                }
                let input_goods = committed_input_goods(line);
                if !input_goods.iter().all(|(good, qty)| {
                    self.project_input_stock_available(agent_index, *good) >= *qty
                }) {
                    continue;
                }
                let Some(stock) = self.project_appraisal_stock(agent_index) else {
                    continue;
                };
                let view = self.debt_view_for_agent(owner);
                let expected_revenue = expected_revenue_for(&self.agents[agent_index], line);
                let loan_horizon = u32::from(line.period_len).saturating_add(5);
                let candidate = ProjectBundleCandidate {
                    owner,
                    line: line.id,
                    present_advance: present,
                    expected_revenue,
                    input_cost_basis: input_cost_basis(
                        &self.agents[agent_index],
                        &line.input_goods,
                    ),
                    required_labor: line.required_labor,
                    project_period: u32::from(line.period_len),
                    loan_horizon,
                    input_goods,
                };
                let endowment = ProjectBundleEndowment {
                    scale: &self.agents[agent_index].scale,
                    stock: &stock,
                    gold: self.free_gold_after_all_reserves(owner),
                    receivables: &view.receivables,
                    payables: &view.payables,
                    tick: self.tick,
                };
                let Some(quote) = appraise_project_bundle(
                    &endowment,
                    &candidate,
                    ProjectPlanId(self.next_project_plan_id),
                ) else {
                    continue;
                };
                let Ok(quote_horizon) = u8::try_from(quote.loan_horizon) else {
                    continue;
                };
                if quote.present_advance == present
                    && quote_horizon == horizon
                    && quote.max_future_due >= future_limit
                {
                    demand = demand.saturating_add(1);
                    break;
                }
            }
        }
        demand
    }

    fn post_loan_order(
        &mut self,
        agent: AgentId,
        side: LoanSide,
        future_limit: Gold,
        horizon: u8,
        purpose: LoanPurpose,
    ) -> bool {
        if self.loan_book.has_live(agent, side, Gold(1), horizon) {
            return false;
        }
        if side == LoanSide::Lend && self.free_gold_after_all_reserves(agent) < Gold(1) {
            return false;
        }
        self.seq += 1;
        let order = LoanOrder {
            agent,
            lender: CreditLender::Agent(agent),
            side,
            present: Gold(1),
            future_limit,
            horizon,
            seq: self.seq,
            expires_tick: self.tick.0 + ORDER_TTL,
            purpose,
            funding: CreditSource::Commodity,
        };
        if !self.loan_reservations.reserve_order(&self.agents, &order) {
            return false;
        }
        let trades = if self.m3_enabled {
            let money_system = self
                .money_system
                .as_mut()
                .expect("M3 loan order requires money system");
            self.loan_book.add_order_m3(
                order,
                self.tick.0,
                LoanM3Context {
                    agents: &mut self.agents,
                    reservations: &mut self.loan_reservations,
                    debts: &mut self.debts,
                    next_debt_id: &mut self.next_debt_id,
                    money_system,
                    banks: &mut self.banks,
                    issuers: &mut self.issuers,
                    regime: self.regime,
                },
            )
        } else {
            self.loan_book.add_order(
                order,
                self.tick.0,
                &mut self.agents,
                &mut self.loan_reservations,
                &mut self.debts,
                &mut self.next_debt_id,
            )
        };
        self.apply_project_loan_trades(&trades);
        self.loan_trades.extend(trades);
        true
    }

    fn post_project_funding_borrows(&mut self) {
        for order_pos in 0..self.agent_order.len() {
            let agent_index = self.agent_order[order_pos];
            if !self.agent_can_own_project(agent_index) {
                continue;
            }
            let owner = self.agents[agent_index].id;
            if self.owner_has_project(owner)
                || self.free_gold_after_all_reserves(owner) > Gold::ZERO
            {
                continue;
            }
            let lines = self.project_lines.clone();
            for line in lines {
                if self
                    .tick_self_funded_project_starts
                    .iter()
                    .any(|(agent, started_line)| *agent == owner && *started_line == line.id)
                    || self.owner_has_active_project_plan_for_line(owner, line.id)
                {
                    continue;
                }
                let input_goods = committed_input_goods(&line);
                if !input_goods.iter().all(|(good, qty)| {
                    self.project_input_stock_available(agent_index, *good) >= *qty
                }) {
                    continue;
                }
                let expected_revenue = expected_revenue_for(&self.agents[agent_index], &line);
                let loan_horizon = u32::from(line.period_len).saturating_add(5);
                let candidate = ProjectBundleCandidate {
                    owner,
                    line: line.id,
                    present_advance: Gold(1),
                    expected_revenue,
                    input_cost_basis: input_cost_basis(
                        &self.agents[agent_index],
                        &line.input_goods,
                    ),
                    required_labor: line.required_labor,
                    project_period: u32::from(line.period_len),
                    loan_horizon,
                    input_goods,
                };
                let Some(stock) = self.project_appraisal_stock(agent_index) else {
                    continue;
                };
                let view = self.debt_view_for_agent(owner);
                let plan_id = ProjectPlanId(self.next_project_plan_id);
                let endowment = ProjectBundleEndowment {
                    scale: &self.agents[agent_index].scale,
                    stock: &stock,
                    gold: self.free_gold_after_all_reserves(owner),
                    receivables: &view.receivables,
                    payables: &view.payables,
                    tick: self.tick,
                };
                let Some(quote) = appraise_project_bundle(&endowment, &candidate, plan_id) else {
                    continue;
                };
                let Ok(horizon) = u8::try_from(quote.loan_horizon) else {
                    continue;
                };
                let plan_id = self.ensure_project_funding_plan(owner, &line, &candidate, horizon);
                let purpose = LoanPurpose::ProjectFunding(plan_id);
                if self.loan_book.has_live_with_purpose(
                    owner,
                    LoanSide::Borrow,
                    quote.present_advance,
                    horizon,
                    &purpose,
                ) {
                    continue;
                }
                if self.post_loan_order(
                    owner,
                    LoanSide::Borrow,
                    quote.max_future_due,
                    horizon,
                    purpose,
                ) {
                    break;
                }
            }
        }
    }

    fn project_appraisal_stock(&self, agent_index: usize) -> Option<Stock> {
        let source = &self.agents[agent_index];
        let mut stock = Stock::new(self.max_good_id);
        for good in &self.market_goods {
            let reserved = self.reservations.reserved_stock(source.id, *good);
            let near = source.stock_reserved_for_near_wants(*good);
            let held = source.stock.get(*good);
            if reserved > held {
                return None;
            }
            stock.add(*good, held.saturating_sub(reserved).saturating_sub(near));
        }
        Some(stock)
    }

    fn ensure_project_funding_plan(
        &mut self,
        owner: AgentId,
        line: &ProjectLine,
        candidate: &ProjectBundleCandidate,
        horizon: u8,
    ) -> ProjectPlanId {
        if let Some(plan) = self.project_funding_plans.iter_mut().find(|plan| {
            plan.owner == owner
                && plan.line == line.id
                && plan.started_project.is_none()
                && plan.expires_tick > self.tick
        }) {
            plan.expires_tick = Tick(self.tick.0.saturating_add(ORDER_TTL));
            plan.expected_revenue = candidate.expected_revenue;
            plan.input_cost_basis = candidate.input_cost_basis;
            plan.required_labor = candidate.required_labor;
            plan.funding_horizon = u32::from(horizon);
            return plan.id;
        }
        let id = ProjectPlanId(self.next_project_plan_id);
        self.next_project_plan_id = self
            .next_project_plan_id
            .checked_add(1)
            .expect("project plan id overflow");
        self.project_funding_plans.push(ProjectFundingPlan {
            id,
            owner,
            line: line.id,
            created_tick: self.tick,
            expires_tick: Tick(self.tick.0.saturating_add(ORDER_TTL)),
            expected_revenue: candidate.expected_revenue,
            input_cost_basis: candidate.input_cost_basis,
            required_labor: candidate.required_labor,
            funding_horizon: u32::from(horizon),
            borrowed_gold: Gold::ZERO,
            future_due_committed: Gold::ZERO,
            reserved_gold: Gold::ZERO,
            started_project: None,
        });
        id
    }

    fn apply_project_loan_trades(&mut self, trades: &[LoanTrade]) {
        for trade in trades {
            let Some(plan_id) = trade.purpose.project_plan() else {
                continue;
            };
            if let Some(plan) = self
                .project_funding_plans
                .iter_mut()
                .find(|plan| plan.id == plan_id && plan.expires_tick > self.tick)
            {
                plan.borrowed_gold = plan.borrowed_gold.saturating_add(trade.present);
                plan.reserved_gold = plan.reserved_gold.saturating_add(trade.present);
                plan.future_due_committed =
                    plan.future_due_committed.saturating_add(trade.future_due);
            }
        }
    }

    fn build_m2_record(
        &self,
        tick_spot_trades: &[Trade],
        tick_labor_trades: &[LaborTrade],
        tick_loan_trades: &[LoanTrade],
        market_rate_bps: Option<i64>,
        natural_rate_proxy_bps: Option<i64>,
        rate_gap_bps: Option<i64>,
    ) -> M2Record {
        let wages_paid = tick_labor_trades.iter().fold(Gold::ZERO, |total, trade| {
            total.saturating_add(trade.wage.mul_qty(trade.qty).unwrap_or(Gold::ZERO))
        });
        let debt_counts = self.debt_counts();
        let project_debt_counts = self.project_debt_counts();
        let project_counts = self.project_counts();
        M2Record {
            tick: self.tick.0,
            total_gold: self.total_gold(),
            spot_trades: u32::try_from(tick_spot_trades.len()).unwrap_or(u32::MAX),
            labor_trades: u32::try_from(tick_labor_trades.len()).unwrap_or(u32::MAX),
            loan_trades: u32::try_from(tick_loan_trades.len()).unwrap_or(u32::MAX),
            project_loan_trades: u32::try_from(
                tick_loan_trades
                    .iter()
                    .filter(|trade| trade.purpose.project_plan().is_some())
                    .count(),
            )
            .unwrap_or(u32::MAX),
            project_borrowed_gold: self.project_borrowed_gold(),
            debts_open: debt_counts.open,
            debts_settled: debt_counts.settled,
            debts_defaulted: debt_counts.defaulted,
            project_debts_open: project_debt_counts.open,
            project_debts_settled: project_debt_counts.settled,
            project_debts_defaulted: project_debt_counts.defaulted,
            project_funding_reserved_gold: self.project_funding_reserved_gold(),
            active_projects: project_counts.active,
            waiting_projects: project_counts.waiting,
            mature_projects: project_counts.mature,
            sold_projects: project_counts.sold,
            abandoned_projects: project_counts.abandoned,
            labor_advanced: project_counts.labor_advanced,
            wages_paid,
            project_revenue: self.project_revenue,
            project_profit: cumulative_project_profit(&self.m2_projects, &self.project_output_lots),
            capital_labor_consumed: self.capital_labor_consumed,
            capital_goods_consumed: self.capital_goods_consumed,
            capital_gold_loss: self.capital_gold_loss,
            market_rate_bps,
            natural_rate_proxy_bps,
            rate_gap_bps,
            structure_length_ticks_x100: structure_length_ticks_x100(&self.m2_projects, self.tick),
        }
    }

    fn build_m3_record(&self, m2: M2Record) -> M3Record {
        let stock = self
            .money_system
            .as_ref()
            .map(MoneySystem::snapshot)
            .unwrap_or_default();
        let (early_receiver_wealth_delta, late_receiver_wealth_delta) =
            self.cantillon_cohort_wealth_deltas();
        M3Record {
            m2,
            regime: self.regime,
            public_specie: stock.public_specie,
            public_fiat: stock.public_fiat,
            demand_claims: stock.demand_claims,
            bank_reserves: stock.bank_reserves,
            fiduciary: stock.fiduciary,
            time_deposits: stock.time_deposits,
            tms: stock.tms(),
            bank_credit_issued: self.tick_bank_credit_issued,
            fiat_credit_issued: self.tick_fiat_credit_issued,
            fiat_fiscal_issued: self.tick_fiat_fiscal_issued,
            credit_retired: self.tick_credit_retired,
            bank_loan_trades: self.tick_bank_loan_trades,
            fiat_loan_trades: self.tick_fiat_loan_trades,
            shadow_natural_rate_bps: None,
            shadow_rate_gap_bps: None,
            boom_projects_started: self.tick_project_starts(),
            bust_abandoned_projects: self.tick_project_abandonments(),
            early_receiver_wealth_delta,
            late_receiver_wealth_delta,
        }
    }

    fn tick_project_starts(&self) -> u32 {
        self.m2_projects
            .iter()
            .filter(|project| project.started_at == self.tick)
            .count()
            .try_into()
            .unwrap_or(u32::MAX)
    }

    fn tick_project_abandonments(&self) -> u32 {
        let previous = self
            .m3_records
            .last()
            .map(|record| record.m2.abandoned_projects)
            .unwrap_or(0);
        self.project_counts().abandoned.saturating_sub(previous)
    }

    /// Tag bank-fiduciary and fiat-credit first receivers — the borrowers whose loan
    /// orders crossed bank/issuer lend orders — on the Cantillon receipt tape, mirroring
    /// the fiscal-fiat tagging, so early-vs-late receiver reports cover the credit
    /// channels too (impl-05.md §5). Commodity credit transfers existing money and fiat
    /// fiscal is already tagged at issuance, so both are skipped.
    fn record_credit_cantillon_receipts(&mut self, tick_loan_trades: &[LoanTrade]) {
        let tick = self.tick;
        let receipts = tick_loan_trades
            .iter()
            .filter(|trade| {
                matches!(
                    trade.funding,
                    CreditSource::BankFiduciary(_) | CreditSource::FiatCredit(_)
                )
            })
            .map(|trade| CantillonReceipt {
                tick,
                agent: trade.borrower,
                amount: trade.present,
                source: trade.funding,
            });
        self.cantillon_receipts.extend(receipts);
    }

    fn cantillon_cohort_wealth_deltas(&self) -> (i64, i64) {
        let Some(first_tick) = self
            .cantillon_receipts
            .iter()
            .map(|receipt| receipt.tick)
            .min_by_key(|tick| tick.0)
        else {
            return (0, 0);
        };
        let mut early = self
            .cantillon_receipts
            .iter()
            .filter(|receipt| receipt.tick == first_tick)
            .map(|receipt| receipt.agent)
            .collect::<Vec<_>>();
        early.sort();
        early.dedup();
        if early.is_empty() {
            return (0, 0);
        }

        let mut late = self
            .cantillon_receipts
            .iter()
            .filter(|receipt| receipt.tick.0 > first_tick.0)
            .map(|receipt| receipt.agent)
            .filter(|agent| !early.contains(agent))
            .collect::<Vec<_>>();
        late.sort();
        late.dedup();
        (
            self.mean_realized_basket_delta(&early),
            self.mean_realized_basket_delta(&late),
        )
    }

    fn mean_realized_basket_delta(&self, cohort: &[AgentId]) -> i64 {
        if cohort.is_empty() {
            return 0;
        }
        let prices = self.realized_prices();
        let mut total = 0i64;
        let mut count = 0i64;
        for agent in cohort {
            let Some(current) = self.agents.iter().find(|entry| entry.id == *agent) else {
                continue;
            };
            let Some(initial) = self.initial_agents.iter().find(|entry| entry.id == *agent) else {
                continue;
            };
            let current_value = realized_basket_value(current, &prices);
            let initial_value = realized_basket_value(initial, &prices);
            let consumed_value =
                realized_consumed_basket_value(*agent, current, initial, &prices, &self.trades);
            total = total.saturating_add(
                current_value
                    .saturating_sub(initial_value)
                    .saturating_add(consumed_value),
            );
            count += 1;
        }
        if count == 0 {
            0
        } else {
            total / count
        }
    }

    fn realized_prices(&self) -> Vec<(GoodId, Gold)> {
        self.realized_prices
            .iter()
            .map(|(good, price)| (*good, *price))
            .collect()
    }

    fn build_record(&self, expired_orders: u32, tick_trades: &[Trade]) -> MarketRecord {
        let mut record = MarketRecord {
            tick: self.tick.0,
            total_gold: self.total_gold(),
            trades: u32::try_from(tick_trades.len()).unwrap_or(u32::MAX),
            expired_orders,
            ..MarketRecord::default()
        };

        for trade in tick_trades {
            add_good_volume(&mut record.good_volumes, trade.good, trade.qty);
            set_last_price(&mut record.last_prices, trade.good, trade.price);
            match trade.good {
                FOOD => {
                    record.food_volume += trade.qty;
                    record.last_food_price = Some(trade.price);
                }
                WOOD => {
                    record.wood_volume += trade.qty;
                    record.last_wood_price = Some(trade.price);
                }
                NET => {
                    record.net_volume += trade.qty;
                    record.last_net_price = Some(trade.price);
                }
                _ => {}
            }
        }

        for book in &self.books {
            let (bids, asks) = book.live_order_counts();
            record.bid_count += bids;
            record.ask_count += asks;
        }

        record
    }

    fn find_live_quote(&self, agent: AgentId, side: OrderSide, good: GoodId) -> Option<usize> {
        self.live_quotes
            .iter()
            .position(|quote| quote.agent == agent && quote.side == side && quote.good == good)
    }

    fn sync_live_quotes(&mut self) {
        let books = &self.books;
        self.live_quotes.retain(|quote| {
            books
                .iter()
                .find(|book| book.good == quote.good)
                .map(|book| book.contains_seq(quote.seq))
                .unwrap_or(false)
        });
    }

    fn agent_index_for(&self, agent: AgentId) -> Option<usize> {
        self.agent_index
            .binary_search_by_key(&agent, |(id, _)| *id)
            .ok()
            .map(|index| self.agent_index[index].1)
    }

    fn reserved_gold_all(&self, agent: AgentId) -> Gold {
        self.reservations
            .reserved_gold(agent)
            .saturating_add(self.loan_reservations.reserved_gold(agent))
            .saturating_add(self.labor_reservations.reserved_gold(agent))
            .saturating_add(self.reserved_project_gold(agent))
    }

    fn free_gold_after_all_reserves(&self, agent: AgentId) -> Gold {
        let Some(index) = self.agent_index_for(agent) else {
            return Gold::ZERO;
        };
        self.agents[index]
            .gold
            .saturating_sub(self.reserved_gold_all(agent))
    }

    fn reserved_project_gold(&self, owner: AgentId) -> Gold {
        self.project_funding_plans
            .iter()
            .filter(|plan| plan.owner == owner)
            .fold(Gold::ZERO, |total, plan| {
                total.saturating_add(plan.reserved_gold)
            })
    }

    fn reserved_project_gold_for_plan(&self, plan_id: ProjectPlanId) -> Gold {
        self.project_funding_plans
            .iter()
            .find(|plan| plan.id == plan_id)
            .map(|plan| plan.reserved_gold)
            .unwrap_or(Gold::ZERO)
    }

    fn free_gold_for_project_plan(&self, owner: AgentId, plan_id: ProjectPlanId) -> Gold {
        let Some(index) = self.agent_index_for(owner) else {
            return Gold::ZERO;
        };
        let non_project_reserved = self
            .reservations
            .reserved_gold(owner)
            .saturating_add(self.loan_reservations.reserved_gold(owner))
            .saturating_add(self.labor_reservations.reserved_gold(owner))
            .saturating_add(
                self.reserved_project_gold(owner)
                    .saturating_sub(self.reserved_project_gold_for_plan(plan_id)),
            );
        self.agents[index].gold.saturating_sub(non_project_reserved)
    }

    fn project_plan_for_project(&self, project_id: M2ProjectId) -> Option<ProjectPlanId> {
        self.project_funding_plans
            .iter()
            .find(|plan| plan.started_project == Some(project_id))
            .map(|plan| plan.id)
    }

    fn owner_has_active_project_plan_for_line(&self, owner: AgentId, line: ProjectLineId) -> bool {
        self.project_funding_plans.iter().any(|plan| {
            plan.owner == owner
                && plan.line == line
                && plan.started_project.is_none()
                && plan.expires_tick > self.tick
        })
    }

    fn expire_project_funding_plans(&mut self) {
        for plan in &mut self.project_funding_plans {
            if plan.started_project.is_none() && plan.expires_tick <= self.tick {
                plan.reserved_gold = Gold::ZERO;
            }
        }
    }

    fn attribute_project_sale(&mut self, trade: &Trade) {
        let Some(payment) = trade.price.mul_qty(trade.qty) else {
            return;
        };
        let attributed = record_project_sale(
            &mut self.project_output_lots,
            &mut self.m2_projects,
            trade.seller,
            trade.good,
            trade.qty,
            payment,
        );
        self.project_revenue = self.project_revenue.saturating_add(attributed);
        self.release_completed_project_reserves();
    }

    fn release_completed_project_reserves(&mut self) {
        for plan in &mut self.project_funding_plans {
            let Some(project_id) = plan.started_project else {
                continue;
            };
            let completed = self
                .m2_projects
                .iter()
                .find(|project| project.id == project_id)
                .map(|project| {
                    matches!(
                        project.state,
                        M2ProjectState::Sold | M2ProjectState::Abandoned
                    )
                })
                .unwrap_or(true);
            if completed {
                plan.reserved_gold = Gold::ZERO;
            }
        }
    }

    fn debt_counts(&self) -> DebtCounts {
        let mut counts = DebtCounts::default();
        for debt in &self.debts {
            match debt.state {
                DebtState::Open => counts.open = counts.open.saturating_add(1),
                DebtState::Settled => counts.settled = counts.settled.saturating_add(1),
                DebtState::Defaulted => counts.defaulted = counts.defaulted.saturating_add(1),
            }
        }
        counts
    }

    fn project_debt_counts(&self) -> DebtCounts {
        let mut counts = DebtCounts::default();
        for debt in &self.debts {
            if debt.purpose.project_plan().is_none() {
                continue;
            }
            match debt.state {
                DebtState::Open => counts.open = counts.open.saturating_add(1),
                DebtState::Settled => counts.settled = counts.settled.saturating_add(1),
                DebtState::Defaulted => counts.defaulted = counts.defaulted.saturating_add(1),
            }
        }
        counts
    }

    fn project_borrowed_gold(&self) -> Gold {
        self.project_funding_plans
            .iter()
            .fold(Gold::ZERO, |total, plan| {
                total.saturating_add(plan.borrowed_gold)
            })
    }

    fn project_funding_reserved_gold(&self) -> Gold {
        self.project_funding_plans
            .iter()
            .fold(Gold::ZERO, |total, plan| {
                total.saturating_add(plan.reserved_gold)
            })
    }

    fn project_counts(&self) -> ProjectCounts {
        let mut counts = ProjectCounts::default();
        for project in &self.m2_projects {
            match project.state {
                M2ProjectState::Forming => counts.active = counts.active.saturating_add(1),
                M2ProjectState::Waiting => {
                    counts.active = counts.active.saturating_add(1);
                    counts.waiting = counts.waiting.saturating_add(1);
                }
                M2ProjectState::Mature => {
                    counts.active = counts.active.saturating_add(1);
                    counts.mature = counts.mature.saturating_add(1);
                }
                M2ProjectState::Sold => counts.sold = counts.sold.saturating_add(1),
                M2ProjectState::Abandoned => {
                    counts.abandoned = counts.abandoned.saturating_add(1);
                }
            }
            counts.labor_advanced = counts.labor_advanced.saturating_add(project.labor_advanced);
        }
        counts
    }

    fn project_funding_invariants_hold(&self) -> bool {
        for plan in &self.project_funding_plans {
            let Some(owner_index) = self.agent_index_for(plan.owner) else {
                return false;
            };
            if plan.reserved_gold > self.agents[owner_index].gold {
                return false;
            }
            if let Some(project_id) = plan.started_project {
                let linked = self.m2_projects.iter().any(|project| {
                    project.id == project_id
                        && project.owner == plan.owner
                        && project.line == plan.line
                });
                if !linked {
                    return false;
                }
            }
        }
        for debt in &self.debts {
            let DebtPurpose::ProjectFunding { plan, project } = &debt.purpose else {
                continue;
            };
            let plan = *plan;
            let project = *project;
            if !self
                .project_funding_plans
                .iter()
                .any(|entry| entry.id == plan)
            {
                return false;
            }
            if let Some(project_id) = project {
                let valid_project = self
                    .project_funding_plans
                    .iter()
                    .any(|entry| entry.id == plan && entry.started_project == Some(project_id))
                    && self.m2_projects.iter().any(|entry| entry.id == project_id);
                if !valid_project {
                    return false;
                }
            }
        }
        for trade in &self.loan_trades {
            if let Some(plan) = trade.purpose.project_plan() {
                if !self
                    .project_funding_plans
                    .iter()
                    .any(|entry| entry.id == plan)
                {
                    return false;
                }
                if let Some(project_id) = trade.project {
                    let linked = self
                        .project_funding_plans
                        .iter()
                        .any(|entry| entry.id == plan && entry.started_project == Some(project_id));
                    if !linked {
                        return false;
                    }
                }
            }
        }
        true
    }
}

/// Run a scenario, attach the credit-disabled shadow series for M3 records, and
/// capture per-tick metric observations for the M4 metrics builder.
pub fn run_m3_with_shadow(scenario: MarketScenario) -> Society {
    run_m3_with_shadow_impl(scenario, true)
}

/// Run a scenario and attach the credit-disabled shadow series without capturing
/// per-tick metric observations.
pub fn run_m3_with_shadow_without_metrics(scenario: MarketScenario) -> Society {
    run_m3_with_shadow_impl(scenario, false)
}

fn run_m3_with_shadow_impl(scenario: MarketScenario, capture_metrics: bool) -> Society {
    let periods = scenario.periods;
    let sound_money_view = scenario.scenario == ScenarioName::SoundMoney100Pct;
    if scenario.scenario.kind() != ScenarioKind::MarketM3 {
        let mut society = Society::from_scenario(scenario);
        if capture_metrics {
            society.enable_metric_observations();
        }
        society.run(periods);
        if sound_money_view {
            society.attach_sound_money_m3_view();
        }
        return society;
    }

    let shadow_scenario = scenario.clone();
    let mut society = Society::from_scenario(scenario);
    if capture_metrics {
        society.enable_metric_observations();
    }
    society.run(periods);
    let shadow = crate::shadow::run_credit_disabled_shadow(&shadow_scenario);
    society.attach_shadow(&shadow);
    society
}

fn agent_order_for(agents: &[Agent]) -> Vec<usize> {
    let mut indices = (0..agents.len()).collect::<Vec<_>>();
    indices.sort_by_key(|index| agents[*index].id);
    indices
}

pub(crate) fn banks_for_scenario(scenario: crate::scenario::ScenarioName) -> Vec<Bank> {
    match scenario {
        crate::scenario::ScenarioName::FractionalReserve
        | crate::scenario::ScenarioName::SuspensionOfConvertibility => vec![Bank {
            id: BankId(1),
            name: "fractional bank",
            reserves: Gold::ZERO,
            demand_deposits: Gold::ZERO,
            time_deposits: Gold::ZERO,
            loans_outstanding: Gold::ZERO,
            fiduciary_issued: Gold::ZERO,
            reserve_ratio_bps: crate::money::ReserveRatioBps::FULL,
            convertible: true,
            policy: BankPolicy::default(),
        }],
        _ => Vec::new(),
    }
}

pub(crate) fn issuers_for_scenario(scenario: crate::scenario::ScenarioName) -> Vec<Issuer> {
    match scenario {
        crate::scenario::ScenarioName::FiatCreditExpansion
        | crate::scenario::ScenarioName::FiatFiscalCantillon
        | crate::scenario::ScenarioName::CantillonIsolation => vec![Issuer {
            id: crate::ledger::IssuerId(1),
            fiat_issued: Gold::ZERO,
            fiat_retired: Gold::ZERO,
            fiat_credit_outstanding: Gold::ZERO,
            policy: IssuerPolicy::default(),
        }],
        _ => Vec::new(),
    }
}

const BANK_ORDER_AGENT_OFFSET: u32 = 0;
const ISSUER_ORDER_AGENT_OFFSET: u32 = 1;

fn bank_order_agent(bank: BankId) -> AgentId {
    synthetic_order_agent(bank.0, BANK_ORDER_AGENT_OFFSET)
}

fn issuer_order_agent(issuer: crate::ledger::IssuerId) -> AgentId {
    synthetic_order_agent(issuer.0, ISSUER_ORDER_AGENT_OFFSET)
}

fn one_unit_policy_quote(policy_present: Gold, policy_future_due: Gold) -> Option<(Gold, Gold)> {
    if policy_present == Gold::ZERO || policy_future_due == Gold::ZERO {
        return None;
    }
    let present = Gold(1);
    let denominator = u128::from(policy_present.0);
    let due = u128::from(policy_future_due.0) / denominator;
    Some((
        present,
        Gold(u64::try_from(due).unwrap_or(u64::MAX)).max(Gold(1)),
    ))
}

fn synthetic_order_agent(id: u32, offset: u32) -> AgentId {
    let scaled = id
        .checked_mul(2)
        .and_then(|value| value.checked_add(offset))
        .unwrap_or(u32::MAX);
    AgentId(u32::MAX.saturating_sub(scaled))
}

fn fiscal_issued_this_tick(
    issued_by_issuer: &[(crate::ledger::IssuerId, Gold)],
    issuer: crate::ledger::IssuerId,
) -> Gold {
    issued_by_issuer
        .iter()
        .find(|(entry, _)| *entry == issuer)
        .map(|(_, amount)| *amount)
        .unwrap_or(Gold::ZERO)
}

fn record_fiscal_issued_this_tick(
    issued_by_issuer: &mut Vec<(crate::ledger::IssuerId, Gold)>,
    issuer: crate::ledger::IssuerId,
    amount: Gold,
) {
    if amount == Gold::ZERO {
        return;
    }
    if let Some((_, issued)) = issued_by_issuer
        .iter_mut()
        .find(|(entry, _)| *entry == issuer)
    {
        *issued = issued.saturating_add(amount);
    } else {
        issued_by_issuer.push((issuer, amount));
        issued_by_issuer.sort_by_key(|(entry, _)| *entry);
    }
}

fn bank_credit_stats(trades: &[LoanTrade]) -> (Gold, u32) {
    let mut issued = Gold::ZERO;
    let mut count = 0u32;
    for trade in trades {
        if matches!(trade.funding, CreditSource::BankFiduciary(_)) {
            issued = issued.saturating_add(trade.present);
            count = count.saturating_add(1);
        }
    }
    (issued, count)
}

fn fiat_credit_stats(trades: &[LoanTrade]) -> (Gold, u32) {
    let mut issued = Gold::ZERO;
    let mut count = 0u32;
    for trade in trades {
        if matches!(trade.funding, CreditSource::FiatCredit(_)) {
            issued = issued.saturating_add(trade.present);
            count = count.saturating_add(1);
        }
    }
    (issued, count)
}

fn expected_revenue_for(agent: &Agent, line: &ProjectLine) -> Gold {
    let belief = belief_for(agent, line.output_good);
    Gold(belief.expected.0.saturating_mul(u64::from(line.output_qty)))
}

fn input_cost_basis(agent: &Agent, input_goods: &[(GoodId, u32)]) -> Gold {
    input_goods_value(agent, input_goods, 10_000)
}

fn input_goods_value(agent: &Agent, input_goods: &[(GoodId, u32)], value_bps: u16) -> Gold {
    let value_bps = u64::from(value_bps.min(10_000));
    aggregate_input_goods(input_goods)
        .iter()
        .fold(Gold::ZERO, |total, (good, qty)| {
            let valued_qty = u64::from(*qty).saturating_mul(value_bps) / 10_000;
            let unit_value = belief_for(agent, *good).expected;
            total.saturating_add(Gold(unit_value.0.saturating_mul(valued_qty)))
        })
}

fn remaining_project_horizon(project: &M2Project, tick: Tick) -> u8 {
    let remaining = project.maturity.0.saturating_sub(tick.0).max(1);
    u8::try_from(remaining).unwrap_or(u8::MAX)
}

fn project_salvage_value(agent: &Agent, project: &M2Project) -> Gold {
    input_goods_value(agent, &project.input_goods_committed, project.salvage_bps)
}

fn agent_index_for(agents: &[Agent]) -> Vec<(AgentId, usize)> {
    let mut index = agents
        .iter()
        .enumerate()
        .map(|(index, agent)| (agent.id, index))
        .collect::<Vec<_>>();
    index.sort_by_key(|(agent, _)| *agent);
    index
}

fn add_good_volume(volumes: &mut Vec<(GoodId, u32)>, good: GoodId, qty: u32) {
    if let Some((_, volume)) = volumes.iter_mut().find(|(entry, _)| *entry == good) {
        *volume = volume.saturating_add(qty);
    } else {
        volumes.push((good, qty));
        volumes.sort_by_key(|(entry, _)| *entry);
    }
}

fn set_last_price(prices: &mut Vec<(GoodId, Gold)>, good: GoodId, price: Gold) {
    if let Some((_, last_price)) = prices.iter_mut().find(|(entry, _)| *entry == good) {
        *last_price = price;
    } else {
        prices.push((good, price));
        prices.sort_by_key(|(entry, _)| *entry);
    }
}

fn realized_basket_value(agent: &Agent, prices: &[(GoodId, Gold)]) -> i64 {
    let mut value = i64::try_from(agent.gold.0).unwrap_or(i64::MAX);
    for (good, price) in prices {
        let qty = u64::from(agent.stock.get(*good));
        let good_value = qty.saturating_mul(price.0);
        value = value.saturating_add(i64::try_from(good_value).unwrap_or(i64::MAX));
    }
    value
}

fn realized_consumed_basket_value(
    agent: AgentId,
    current: &Agent,
    initial: &Agent,
    prices: &[(GoodId, Gold)],
    trades: &[Trade],
) -> i64 {
    let mut value = 0i64;
    for (good, price) in prices {
        let acquired = u64::from(initial.stock.get(*good))
            .saturating_add(traded_qty(trades, agent, *good, true));
        let held_or_sold = u64::from(current.stock.get(*good))
            .saturating_add(traded_qty(trades, agent, *good, false));
        let consumed = acquired.saturating_sub(held_or_sold);
        let good_value = consumed.saturating_mul(price.0);
        value = value.saturating_add(i64::try_from(good_value).unwrap_or(i64::MAX));
    }
    value
}

fn traded_qty(trades: &[Trade], agent: AgentId, good: GoodId, bought: bool) -> u64 {
    trades
        .iter()
        .filter(|trade| {
            trade.good == good
                && (if bought {
                    trade.buyer == agent
                } else {
                    trade.seller == agent
                })
        })
        .fold(0u64, |total, trade| {
            total.saturating_add(u64::from(trade.qty))
        })
}

fn project_lines_for_scenario(scenario: crate::scenario::ScenarioName) -> Vec<ProjectLine> {
    if matches!(
        scenario,
        crate::scenario::ScenarioName::BorrowToBuild
            | crate::scenario::ScenarioName::FractionalReserve
            | crate::scenario::ScenarioName::SuspensionOfConvertibility
    ) {
        vec![borrow_to_build_line()]
    } else if matches!(scenario, crate::scenario::ScenarioName::FiatCreditExpansion) {
        vec![credit_boom_long_line()]
    } else {
        builtin_project_lines()
    }
}

fn market_goods_for(scenario: &MarketScenario) -> Vec<GoodId> {
    let mut goods = BTreeSet::new();
    for good in [FOOD, WOOD, NET] {
        goods.insert(good);
    }
    for agent in &scenario.agents {
        for want in &agent.scale {
            if let WantKind::Good(good) = want.kind {
                goods.insert(good);
            }
        }
    }
    for recipe in &scenario.recipes {
        goods.insert(recipe.output_good);
        if let Some((good, _)) = recipe.input_good {
            goods.insert(good);
        }
        if let Some(good) = recipe.required_tool {
            goods.insert(good);
        }
    }
    goods.remove(&scenario.money.money_good());
    goods.into_iter().collect()
}

fn max_good_id(market_goods: &[GoodId], money: GoodId) -> u16 {
    market_goods
        .iter()
        .copied()
        .chain(std::iter::once(money))
        .map(|good| good.0)
        .max()
        .unwrap_or(0)
}

fn belief_for(agent: &Agent, good: GoodId) -> PriceBelief {
    agent
        .expect
        .get(usize::from(good.0))
        .copied()
        .unwrap_or_else(|| PriceBelief::new(Gold(1), Gold(1)))
}

fn belief_mut(agent: &mut Agent, good: GoodId) -> &mut PriceBelief {
    let index = usize::from(good.0);
    if index >= agent.expect.len() {
        agent
            .expect
            .resize(index + 1, PriceBelief::new(Gold(1), Gold(1)));
    }
    &mut agent.expect[index]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::{Agent, AgentId, Role, Want};
    use crate::agio::{AgioQuote, AgioSchedule};
    use crate::capital::{borrow_to_build_line, dry_fish_short_line, ProjectLineId};
    use crate::expect::PriceBelief;
    use crate::good::{Gold, Horizon, Stock, FOOD, GOLD, WOOD};
    use crate::money::{DesignatedMoney, ReserveRatioBps};
    use crate::purpose::ProjectPlanId;
    use crate::scenario::{builtin_market_scenario, MarketScenario, ScenarioName};

    fn test_capitalist(stock: Stock) -> Agent {
        let slots = [GOLD, FOOD, WOOD]
            .into_iter()
            .map(|good| good.0)
            .max()
            .map(|good| usize::from(good) + 1)
            .unwrap_or(0);
        let mut expect = vec![PriceBelief::new(Gold::ZERO, Gold(1)); slots];
        expect[usize::from(FOOD.0)] = PriceBelief::new(Gold(1), Gold(1));
        expect[usize::from(WOOD.0)] = PriceBelief::new(Gold(1), Gold(1));

        Agent {
            id: AgentId(1),
            scale: Vec::new(),
            stock,
            gold: Gold(10),
            labor_capacity: 0,
            hunger_deficit: 0,
            roles: vec![Role::Capitalist],
            expect,
        }
    }

    fn test_society(agent: Agent) -> Society {
        Society::from_scenario(MarketScenario {
            name: "roundabout-capital",
            scenario: ScenarioName::RoundaboutCapital,
            seed: 1,
            periods: 1,
            agents: vec![agent],
            recipes: Vec::new(),
            events: Vec::new(),
            money: DesignatedMoney { good: GOLD },
        })
    }

    fn patient_capitalist() -> Agent {
        let mut agent = test_capitalist(Stock::new(3));
        agent.gold = Gold(10);
        agent.scale = [
            (WantKind::Good(GOLD), Horizon::Now, 2),
            (WantKind::Good(GOLD), Horizon::Later(4), 20),
        ]
        .into_iter()
        .flat_map(|(kind, horizon, n)| {
            (0..n).map(move |_| Want {
                kind,
                horizon,
                qty: 1,
                satisfied: false,
            })
        })
        .collect();
        agent.expect[usize::from(FOOD.0)] = PriceBelief::new(Gold(2), Gold(1));
        agent
    }

    fn cash_poor_project_capitalist(id: u32) -> Agent {
        let mut agent = test_capitalist(Stock::new(3));
        agent.id = AgentId(id);
        agent.gold = Gold::ZERO;
        agent.scale = scale_entries(&[(WantKind::Good(GOLD), Horizon::Later(7), 6)]);
        agent.roles = vec![Role::Capitalist];
        agent.expect[usize::from(FOOD.0)] = PriceBelief::new(Gold(1), Gold(1));
        agent
    }

    fn scale_entries(entries: &[(WantKind, Horizon, usize)]) -> Vec<Want> {
        entries
            .iter()
            .flat_map(|(kind, horizon, count)| {
                (0..*count).map(move |_| Want {
                    kind: *kind,
                    horizon: *horizon,
                    qty: 1,
                    satisfied: false,
                })
            })
            .collect()
    }

    fn project_schedule() -> Vec<(AgentId, AgioSchedule)> {
        vec![(
            AgentId(1),
            AgioSchedule {
                lending: vec![
                    AgioQuote {
                        present: Gold(4),
                        future: Gold(2),
                        horizon: 1,
                    },
                    AgioQuote {
                        present: Gold(10),
                        future: Gold(9),
                        horizon: 4,
                    },
                ],
                borrowing: Vec::new(),
            },
        )]
    }

    fn duplicate_input_line() -> ProjectLine {
        ProjectLine {
            id: ProjectLineId(99),
            name: "DuplicateInputs",
            input_goods: vec![(WOOD, 2), (WOOD, 2)],
            required_labor: 1,
            period_len: 4,
            output_good: FOOD,
            output_qty: 9,
            salvage_bps: 5000,
        }
    }

    fn wood_input_line(qty: u32) -> ProjectLine {
        ProjectLine {
            id: ProjectLineId(100),
            name: "WoodInputs",
            input_goods: vec![(WOOD, qty)],
            required_labor: 0,
            period_len: 4,
            output_good: FOOD,
            output_qty: 9,
            salvage_bps: 5000,
        }
    }

    fn funding_plan(
        id: u64,
        owner: AgentId,
        line: ProjectLineId,
        reserved_gold: Gold,
    ) -> ProjectFundingPlan {
        ProjectFundingPlan {
            id: ProjectPlanId(id),
            owner,
            line,
            created_tick: Tick(0),
            expires_tick: Tick(3),
            expected_revenue: Gold(4),
            input_cost_basis: Gold::ZERO,
            required_labor: 1,
            funding_horizon: 4,
            borrowed_gold: reserved_gold,
            future_due_committed: Gold(2),
            reserved_gold,
            started_project: None,
        }
    }

    #[test]
    #[should_panic(expected = "shadow natural-rate series length must match live M3 records")]
    fn attach_shadow_requires_same_length_series() {
        let mut scenario = builtin_market_scenario(ScenarioName::FractionalReserve);
        scenario.periods = 2;
        let mut society = Society::from_scenario(scenario);
        society.run(2);

        society.attach_shadow(&ShadowSeries {
            natural_rate_bps: vec![Some(1)],
            structure_length_ticks_x100: vec![0],
        });
    }

    #[test]
    fn project_start_checks_duplicate_inputs_cumulatively() {
        let mut stock = Stock::new(3);
        stock.add(WOOD, 2);
        let mut society = test_society(test_capitalist(stock));
        society.project_lines = vec![duplicate_input_line()];

        society.ensure_project_started(0, &project_schedule());

        assert!(society.m2_projects.is_empty());
        assert_eq!(society.agents[0].stock.get(WOOD), 2);
    }

    #[test]
    fn project_start_respects_stock_reserved_by_spot_asks() {
        let mut stock = Stock::new(3);
        stock.add(WOOD, 4);
        let mut society = test_society(test_capitalist(stock));
        society.project_lines = vec![duplicate_input_line()];
        let ask = Order {
            agent: AgentId(1),
            side: OrderSide::Ask,
            good: WOOD,
            limit: Gold(1),
            qty: 1,
            seq: 1,
            expires_tick: 3,
        };
        assert!(society.reservations.reserve_order(&society.agents, &ask));

        society.ensure_project_started(0, &project_schedule());

        assert!(society.m2_projects.is_empty());
        assert_eq!(society.agents[0].stock.get(WOOD), 4);
        assert_eq!(society.reservations.reserved_stock(AgentId(1), WOOD), 1);
    }

    #[test]
    fn project_start_respects_stock_provisioning_near_wants() {
        let mut stock = Stock::new(3);
        stock.add(WOOD, 4);
        let mut agent = test_capitalist(stock);
        agent.scale = vec![Want {
            kind: WantKind::Good(WOOD),
            horizon: Horizon::Next,
            qty: 1,
            satisfied: false,
        }];
        let mut society = test_society(agent);
        society.project_lines = vec![duplicate_input_line()];

        society.ensure_project_started(0, &project_schedule());

        assert!(society.m2_projects.is_empty());
        assert_eq!(society.agents[0].stock.get(WOOD), 4);
    }

    #[test]
    fn project_start_allows_stock_after_consumed_now_want() {
        let mut stock = Stock::new(3);
        stock.add(WOOD, 5);
        let mut agent = test_capitalist(stock);
        agent.scale = vec![Want {
            kind: WantKind::Good(WOOD),
            horizon: Horizon::Now,
            qty: 2,
            satisfied: false,
        }];
        let mut society = test_society(agent);
        society.agents[0].consume_now_wants_with_provisions();
        society.project_lines = vec![wood_input_line(3)];

        society.ensure_project_started(0, &project_schedule());

        assert_eq!(society.m2_projects.len(), 1);
        assert_eq!(society.agents[0].stock.get(WOOD), 0);
    }

    #[test]
    fn project_start_prices_input_cost_with_owner_belief() {
        let mut stock = Stock::new(3);
        stock.add(WOOD, 4);
        let mut agent = test_capitalist(stock);
        agent.expect[usize::from(WOOD.0)] = PriceBelief::new(Gold(3), Gold(1));
        let mut society = test_society(agent);
        society.project_lines = vec![duplicate_input_line()];

        society.ensure_project_started(0, &project_schedule());

        assert!(society.m2_projects.is_empty());
        assert_eq!(society.agents[0].stock.get(WOOD), 4);
    }

    #[test]
    fn project_start_does_not_debit_inputs_without_first_funding_step() {
        let mut stock = Stock::new(3);
        stock.add(WOOD, 4);
        let mut agent = test_capitalist(stock);
        agent.gold = Gold::ZERO;
        let mut society = test_society(agent);
        society.project_lines = vec![duplicate_input_line()];

        society.ensure_project_started(0, &project_schedule());

        assert!(society.m2_projects.is_empty());
        assert_eq!(society.agents[0].stock.get(WOOD), 4);
    }

    #[test]
    fn start_then_abandon_conserves_committed_input_goods() {
        let mut stock = Stock::new(3);
        stock.add(WOOD, 4);
        let mut society = test_society(test_capitalist(stock));
        society.project_lines = vec![duplicate_input_line()];

        society.ensure_project_started(0, &project_schedule());

        assert_eq!(society.m2_projects.len(), 1);
        assert_eq!(society.agents[0].stock.get(WOOD), 0);
        assert_eq!(
            society.m2_projects[0].input_goods_committed,
            vec![(WOOD, 4)]
        );
        assert_eq!(society.m2_projects[0].input_cost_basis, Gold(4));

        society.abandon_unviable_projects(&[]);

        assert_eq!(society.m2_projects[0].state, M2ProjectState::Abandoned);
        assert_eq!(society.agents[0].stock.get(WOOD), 2);
        assert_eq!(society.capital_goods_consumed, 2);
        assert_eq!(
            society.agents[0]
                .stock
                .get(WOOD)
                .saturating_add(society.capital_goods_consumed),
            4
        );
    }

    #[test]
    fn project_start_falls_back_to_affordable_line() {
        let mut stock = Stock::new(3);
        stock.add(WOOD, 2);
        let mut society = test_society(test_capitalist(stock));
        society.project_lines = vec![duplicate_input_line(), dry_fish_short_line()];

        society.ensure_project_started(0, &project_schedule());

        assert_eq!(society.m2_projects.len(), 1);
        assert_eq!(society.m2_projects[0].line, ProjectLineId(1));
        assert_eq!(society.agents[0].stock.get(WOOD), 2);
    }

    #[test]
    fn project_start_derives_missing_schedule_for_owner() {
        let mut society = test_society(patient_capitalist());

        society.ensure_project_started(0, &[]);

        assert_eq!(society.m2_projects.len(), 1);
        assert_eq!(society.m2_projects[0].line, ProjectLineId(2));
    }

    #[test]
    fn project_funding_reserve_blocks_non_project_spend() {
        let mut agent = test_capitalist(Stock::new(3));
        agent.gold = Gold(3);
        let mut society = test_society(agent);
        society
            .project_funding_plans
            .push(funding_plan(1, AgentId(1), ProjectLineId(1), Gold(2)));
        society.project_funding_plans.push(funding_plan(
            2,
            AgentId(1),
            ProjectLineId(2),
            Gold::ZERO,
        ));

        assert_eq!(society.reserved_project_gold(AgentId(1)), Gold(2));
        assert_eq!(society.free_gold_after_all_reserves(AgentId(1)), Gold(1));
        assert_eq!(
            society.free_gold_for_project_plan(AgentId(1), ProjectPlanId(2)),
            Gold(1)
        );
    }

    #[test]
    fn project_funding_reserve_can_pay_matching_project_labor() {
        let mut agent = test_capitalist(Stock::new(3));
        agent.gold = Gold(3);
        let mut society = test_society(agent);
        society
            .project_funding_plans
            .push(funding_plan(1, AgentId(1), ProjectLineId(1), Gold(2)));

        assert_eq!(society.free_gold_after_all_reserves(AgentId(1)), Gold(1));
        assert_eq!(
            society.free_gold_for_project_plan(AgentId(1), ProjectPlanId(1)),
            Gold(3)
        );
    }

    #[test]
    fn project_funding_borrow_scan_reaches_multiple_capitalists() {
        let mut society = Society::from_scenario(MarketScenario {
            name: "multi-project-borrowers",
            scenario: ScenarioName::BorrowToBuild,
            seed: 1,
            periods: 1,
            agents: vec![
                cash_poor_project_capitalist(1),
                cash_poor_project_capitalist(2),
            ],
            recipes: Vec::new(),
            events: Vec::new(),
            money: DesignatedMoney { good: GOLD },
        });
        society.project_lines = vec![borrow_to_build_line()];

        society.post_project_funding_borrows();

        assert_eq!(society.loan_book.borrows.len(), 2);
        assert_eq!(society.project_funding_plans.len(), 2);
    }

    #[test]
    fn abandoned_funded_project_releases_reserved_gold() {
        let stock = Stock::new(3);
        let mut society = test_society(test_capitalist(stock));
        society.m2_projects.push(M2Project {
            id: M2ProjectId(1),
            owner: AgentId(1),
            line: ProjectLineId(99),
            state: M2ProjectState::Waiting,
            started_at: Tick(0),
            maturity: Tick(4),
            labor_advanced: 1,
            input_goods_committed: Vec::new(),
            input_cost_basis: Gold::ZERO,
            advanced_gold: Gold(2),
            expected_revenue: Gold(1),
            output_good: FOOD,
            output_qty: 1,
            salvage_bps: 5000,
        });
        let mut plan = funding_plan(1, AgentId(1), ProjectLineId(99), Gold(2));
        plan.started_project = Some(M2ProjectId(1));
        society.project_funding_plans.push(plan);

        society.abandon_unviable_projects(&[]);

        assert_eq!(society.m2_projects[0].state, M2ProjectState::Abandoned);
        assert_eq!(society.project_funding_plans[0].reserved_gold, Gold::ZERO);
        assert_eq!(society.reserved_project_gold(AgentId(1)), Gold::ZERO);
    }

    #[test]
    fn abandoned_m2_project_returns_input_salvage_to_owner() {
        let stock = Stock::new(3);
        let mut society = test_society(test_capitalist(stock));
        society.m2_projects.push(M2Project {
            id: M2ProjectId(1),
            owner: AgentId(1),
            line: ProjectLineId(99),
            state: M2ProjectState::Forming,
            started_at: Tick(0),
            maturity: Tick(0),
            labor_advanced: 1,
            input_goods_committed: vec![(WOOD, 2)],
            input_cost_basis: Gold(2),
            advanced_gold: Gold(2),
            expected_revenue: Gold(1),
            output_good: FOOD,
            output_qty: 9,
            salvage_bps: 5000,
        });

        society.abandon_unviable_projects(&[]);

        assert_eq!(society.m2_projects[0].state, M2ProjectState::Abandoned);
        assert_eq!(society.agents[0].stock.get(WOOD), 1);
        assert_eq!(society.capital_goods_consumed, 1);
        assert_eq!(society.capital_labor_consumed, 1);
        assert_eq!(society.capital_gold_loss, Gold(2));
    }

    #[test]
    fn project_abandon_derives_missing_schedule_for_owner() {
        let stock = Stock::new(3);
        let mut society = test_society(test_capitalist(stock));
        society.project_lines = vec![duplicate_input_line()];
        society.m2_projects.push(M2Project {
            id: M2ProjectId(1),
            owner: AgentId(1),
            line: ProjectLineId(99),
            state: M2ProjectState::Waiting,
            started_at: Tick(0),
            maturity: Tick(4),
            labor_advanced: 1,
            input_goods_committed: vec![(WOOD, 8)],
            input_cost_basis: Gold(8),
            advanced_gold: Gold::ZERO,
            expected_revenue: Gold(3),
            output_good: FOOD,
            output_qty: 9,
            salvage_bps: 5000,
        });

        society.abandon_unviable_projects(&[]);

        assert_eq!(society.m2_projects[0].state, M2ProjectState::Abandoned);
        assert_eq!(society.agents[0].stock.get(WOOD), 4);
    }

    #[test]
    fn advanced_gold_is_not_abandonment_salvage() {
        let stock = Stock::new(3);
        let society = test_society(test_capitalist(stock));
        let project = M2Project {
            id: M2ProjectId(1),
            owner: AgentId(1),
            line: ProjectLineId(2),
            state: M2ProjectState::Waiting,
            started_at: Tick(0),
            maturity: Tick(4),
            labor_advanced: 1,
            input_goods_committed: Vec::new(),
            input_cost_basis: Gold::ZERO,
            advanced_gold: Gold(10),
            expected_revenue: Gold(1),
            output_good: FOOD,
            output_qty: 9,
            salvage_bps: 5000,
        };
        let schedules = vec![(AgentId(1), AgioSchedule::default())];

        assert!(!society.project_should_abandon(&project, &schedules));
    }

    #[test]
    fn input_salvage_can_make_project_unviable() {
        let stock = Stock::new(3);
        let mut society = test_society(test_capitalist(stock));
        society.project_lines = vec![duplicate_input_line()];
        society.m2_projects.push(M2Project {
            id: M2ProjectId(1),
            owner: AgentId(1),
            line: ProjectLineId(99),
            state: M2ProjectState::Waiting,
            started_at: Tick(0),
            maturity: Tick(4),
            labor_advanced: 1,
            input_goods_committed: vec![(WOOD, 8)],
            input_cost_basis: Gold(8),
            advanced_gold: Gold::ZERO,
            expected_revenue: Gold(3),
            output_good: FOOD,
            output_qty: 9,
            salvage_bps: 5000,
        });
        let schedules = vec![(
            AgentId(1),
            AgioSchedule {
                lending: vec![AgioQuote {
                    present: Gold(2),
                    future: Gold(3),
                    horizon: 4,
                }],
                borrowing: Vec::new(),
            },
        )];

        society.abandon_unviable_projects(&schedules);

        assert_eq!(society.m2_projects[0].state, M2ProjectState::Abandoned);
        assert_eq!(society.agents[0].stock.get(WOOD), 4);
        assert_eq!(society.capital_goods_consumed, 4);
    }

    #[test]
    fn synthetic_bank_and_issuer_order_agents_do_not_collide() {
        assert_ne!(
            bank_order_agent(BankId(1001)),
            issuer_order_agent(crate::ledger::IssuerId(1))
        );
        assert_ne!(
            bank_order_agent(BankId(1)),
            issuer_order_agent(crate::ledger::IssuerId(1))
        );
    }

    #[test]
    fn policy_quote_does_not_round_sub_unit_interest_up() {
        assert_eq!(
            one_unit_policy_quote(Gold(3), Gold(5)),
            Some((Gold(1), Gold(1)))
        );
        assert_eq!(
            one_unit_policy_quote(Gold(3), Gold(6)),
            Some((Gold(1), Gold(2)))
        );
        assert_eq!(
            one_unit_policy_quote(Gold(20), Gold(21)),
            Some((Gold(1), Gold(1)))
        );
        assert_eq!(
            one_unit_policy_quote(Gold(2), Gold(1)),
            Some((Gold(1), Gold(1)))
        );
        assert_eq!(one_unit_policy_quote(Gold::ZERO, Gold(1)), None);
        assert_eq!(one_unit_policy_quote(Gold(1), Gold::ZERO), None);
    }

    #[test]
    fn bank_policy_lender_does_not_post_without_borrow_demand() {
        let mut scenario = builtin_market_scenario(ScenarioName::FractionalReserve);
        scenario.agents = vec![test_capitalist(Stock::new(3))];
        scenario.events.clear();
        let mut society = Society::from_scenario(scenario);
        society.regime = Regime::FractionalConvertible;
        society.banks[0].reserve_ratio_bps = ReserveRatioBps(0);
        society.banks[0].policy = BankPolicy {
            max_new_fiduciary_per_tick: Gold(u64::MAX),
            loan_present: Gold(1),
            loan_horizon: 4,
            loan_future_due: Gold(1),
            enabled: true,
        };

        society.post_bank_lend_orders(&[]);

        assert_eq!(society.loan_book.lends.len(), 0);
        assert_eq!(
            society.loan_reservations.bank_fiduciary_open(BankId(1)),
            Gold::ZERO
        );
    }

    #[test]
    fn larger_bank_policy_amount_still_fills_unit_project_borrows() {
        let mut scenario = builtin_market_scenario(ScenarioName::FractionalReserve);
        for event in &mut scenario.events {
            if let EventKind::SetBankCreditPolicy { policy, .. } = &mut event.kind {
                policy.max_new_fiduciary_per_tick = Gold(2);
                policy.loan_present = Gold(2);
                policy.loan_future_due = Gold(2);
            }
        }
        let periods = scenario.periods;
        let mut society = Society::from_scenario(scenario);

        society.run(periods);

        let bank_trades = society
            .loan_trades
            .iter()
            .filter(|trade| matches!(trade.funding, CreditSource::BankFiduciary(_)))
            .collect::<Vec<_>>();
        assert!(!bank_trades.is_empty());
        assert!(bank_trades.iter().all(|trade| trade.present == Gold(1)));
    }

    #[test]
    fn m3_audit_tapes_are_opt_in() {
        let mut baseline = builtin_market_scenario(ScenarioName::FractionalReserve);
        baseline.periods = 1;
        let baseline = run_m3_with_shadow_without_metrics(baseline);
        assert!(baseline.money_audit.is_empty());
        assert!(baseline.bank_audit.is_empty());

        let mut money_scenario = builtin_market_scenario(ScenarioName::FractionalReserve);
        money_scenario.periods = 1;
        let mut money_society = Society::from_scenario(money_scenario);
        money_society.enable_money_audit();
        money_society.run(1);
        assert_eq!(money_society.money_audit.len(), money_society.agents.len());
        assert!(money_society.bank_audit.is_empty());

        let mut bank_scenario = builtin_market_scenario(ScenarioName::FractionalReserve);
        bank_scenario.periods = 1;
        let mut bank_society = Society::from_scenario(bank_scenario);
        bank_society.enable_bank_audit();
        bank_society.run(1);
        assert!(bank_society.money_audit.is_empty());
        assert_eq!(bank_society.bank_audit.len(), bank_society.banks.len());
    }

    #[test]
    fn larger_issuer_policy_amount_still_fills_unit_project_borrows() {
        let mut scenario = builtin_market_scenario(ScenarioName::FiatCreditExpansion);
        for event in &mut scenario.events {
            if let EventKind::SetIssuerPolicy { policy, .. } = &mut event.kind {
                policy.max_credit_issue_per_tick = Gold(2);
                policy.loan_present = Gold(2);
                policy.loan_future_due = Gold(2);
            }
        }
        let periods = scenario.periods;
        let mut society = Society::from_scenario(scenario);

        society.run(periods);

        assert_eq!(society.m3_records[0].fiat_credit_issued, Gold(2));
        let issuer_trades = society
            .loan_trades
            .iter()
            .filter(|trade| matches!(trade.funding, CreditSource::FiatCredit(_)))
            .collect::<Vec<_>>();
        assert!(!issuer_trades.is_empty());
        assert!(issuer_trades.iter().all(|trade| trade.present == Gold(1)));
    }
}
