//! M1 multi-agent market society.

use std::collections::{BTreeMap, BTreeSet};

use crate::agent::{Agent, AgentId, Role, TickProvisions, WantKind};
use crate::agio::AgioSchedule;
use crate::capital::{
    abandon_project, builtin_project_lines, find_line, mature_project, record_project_sale,
    start_project, M2Project, M2ProjectId, M2ProjectState, ProjectLine, ProjectOutputLot,
};
use crate::expect::PriceBelief;
use crate::factor::{
    FactorSide, LaborBook, LaborMarketView, LaborOrder, LaborReservations, LaborTrade,
};
use crate::good::{Gold, GoodId, Stock, FOOD, NET, WOOD};
use crate::market::{Order, OrderBook, OrderSide, Reservations, Trade};
use crate::metrics::{
    cumulative_project_profit, proxy_trades_from_schedules, structure_length_ticks_x100,
    weighted_loan_bps,
};
use crate::money::{DesignatedMoney, MoneyRegime};
use crate::project::{Recipe, RecipeId, Tick};
use crate::record::{M2Record, MarketRecord};
use crate::rng::Rng;
use crate::scenario::{Event, EventKind, MarketScenario, ScenarioName};
use crate::sim::{direct_recipe_candidates, execute_direct_recipe_for_agent, DirectRecipeAction};
use crate::timemarket::{
    settle_due_debts, DebtContract, DebtId, DebtState, LoanOrder, LoanOrderBook, LoanReservations,
    LoanSide, LoanTrade,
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
    pub recipes: Vec<Recipe>,
    pub books: Vec<OrderBook>,
    pub records: Vec<MarketRecord>,
    pub m2_records: Vec<M2Record>,
    pub trades: Vec<Trade>,
    pub loan_trades: Vec<LoanTrade>,
    pub labor_trades: Vec<LaborTrade>,
    pub debts: Vec<DebtContract>,
    pub m2_projects: Vec<M2Project>,
    pub project_output_lots: Vec<ProjectOutputLot>,
    #[allow(dead_code)]
    rng: Rng,
    seq: u64,
    next_debt_id: u64,
    next_m2_project_id: u64,
    events: Vec<Event>,
    pub reservations: Reservations,
    pub loan_reservations: LoanReservations,
    pub labor_reservations: LaborReservations,
    pub loan_book: LoanOrderBook,
    pub labor_book: LaborBook,
    money: DesignatedMoney,
    market_goods: Vec<GoodId>,
    max_good_id: u16,
    live_quotes: Vec<LiveQuote>,
    agent_order: Vec<usize>,
    agent_index: Vec<(AgentId, usize)>,
    m2_enabled: bool,
    project_lines: Vec<ProjectLine>,
    project_revenue: Gold,
    tick_labor_used: Vec<(AgentId, u32)>,
    capital_labor_consumed: u32,
    capital_goods_consumed: u32,
    capital_gold_loss: Gold,
}

impl Society {
    pub fn from_scenario(scenario: MarketScenario) -> Self {
        let market_goods = market_goods_for(&scenario);
        let max_good_id = max_good_id(&market_goods, scenario.money.money_good());
        let books = market_goods.iter().copied().map(OrderBook::new).collect();
        let m2_enabled = m2_scenario_name(scenario.name).is_some();
        let agents = scenario.agents;
        let reservations = Reservations::new(&agents, max_good_id);
        let agent_order = agent_order_for(&agents);
        let agent_index = agent_index_for(&agents);
        Self {
            tick: Tick(0),
            agents,
            recipes: scenario.recipes,
            books,
            records: Vec::new(),
            m2_records: Vec::new(),
            trades: Vec::new(),
            loan_trades: Vec::new(),
            labor_trades: Vec::new(),
            debts: Vec::new(),
            m2_projects: Vec::new(),
            project_output_lots: Vec::new(),
            rng: Rng::new(scenario.seed),
            seq: 0,
            next_debt_id: 1,
            next_m2_project_id: 1,
            events: scenario.events,
            reservations,
            loan_reservations: LoanReservations::new(),
            labor_reservations: LaborReservations::new(),
            loan_book: LoanOrderBook::new(),
            labor_book: LaborBook::new(),
            money: scenario.money,
            market_goods,
            max_good_id,
            live_quotes: Vec::new(),
            agent_order,
            agent_index,
            m2_enabled,
            project_lines: builtin_project_lines(),
            project_revenue: Gold::ZERO,
            tick_labor_used: Vec::new(),
            capital_labor_consumed: 0,
            capital_goods_consumed: 0,
            capital_gold_loss: Gold::ZERO,
        }
    }

    pub fn run(&mut self, periods: u64) {
        for _ in 0..periods {
            self.step();
        }
    }

    pub fn step(&mut self) {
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

        let agent_order = self.agent_order.clone();
        for index in agent_order {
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
        let market_goods = self.market_goods.clone();
        let agent_order = self.agent_order.clone();
        for agent_index in agent_order {
            for good in &market_goods {
                let good = *good;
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
        self.tick_labor_used.clear();
        self.apply_events();
        let _settlement = settle_due_debts(&mut self.agents, &mut self.debts, self.tick);
        let expired_orders = self.purge_expired_orders();
        let _expired_labor = self
            .labor_book
            .purge_expired(self.tick.0, &mut self.labor_reservations);
        let _expired_loans = self
            .loan_book
            .purge_expired(self.tick.0, &mut self.loan_reservations);

        let agent_order = self.agent_order.clone();
        for index in agent_order {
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
        let market_goods = self.market_goods.clone();
        let agent_order = self.agent_order.clone();
        for agent_index in agent_order {
            for good in &market_goods {
                let good = *good;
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
        self.m2_records.push(self.build_m2_record(
            &tick_trades,
            &tick_labor_trades,
            &tick_loan_trades,
            market_rate_bps,
            natural_rate_proxy_bps,
            rate_gap_bps,
        ));
        self.tick.0 += 1;
    }

    pub fn total_gold(&self) -> Gold {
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
        }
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
        let trades = self.books[book_index].add_order(
            order,
            self.tick.0,
            &mut self.agents,
            &mut self.reservations,
        );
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
            if let Some(index) = self.agent_index_for(debt.lender) {
                views[index].receivables.push(debt.clone());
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
            if debt.lender == agent {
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
            lender: AgentId(0),
            borrower,
            opened_tick: self.tick,
            due_tick: Tick(self.tick.0.saturating_add(u64::from(horizon))),
            principal: Gold(1),
            due,
            paid: Gold::ZERO,
            state: DebtState::Open,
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
            .filter(|project| self.project_should_abandon(project, schedules))
            .map(|project| project.id)
            .collect::<Vec<_>>();

        for project_id in to_abandon {
            let Some(project) = self
                .m2_projects
                .iter_mut()
                .find(|project| project.id == project_id)
            else {
                continue;
            };
            let loss = abandon_project(project);
            self.capital_labor_consumed = self
                .capital_labor_consumed
                .saturating_add(loss.labor_consumed);
            self.capital_goods_consumed = self
                .capital_goods_consumed
                .saturating_add(loss.goods_consumed);
            self.capital_gold_loss = self.capital_gold_loss.saturating_add(loss.gold_loss);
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
        let Some(schedule) = schedules
            .iter()
            .find(|(agent, _)| *agent == project.owner)
            .map(|(_, schedule)| schedule)
        else {
            return false;
        };
        let horizon = remaining_project_horizon(project, self.tick);
        let present_value = schedule
            .present_value(project.expected_revenue, horizon)
            .unwrap_or(project.expected_revenue);
        present_value < project_salvage_value(project)
    }

    fn plan_projects_and_hire(&mut self, schedules: &[(AgentId, AgioSchedule)]) {
        let agent_order = self.agent_order.clone();
        for agent_index in agent_order {
            if !self.agent_can_own_project(agent_index) {
                continue;
            }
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
        if self.owner_has_active_project(owner) {
            return;
        }
        let Some(schedule) = schedules
            .iter()
            .find(|(agent, _)| *agent == owner)
            .map(|(_, schedule)| schedule)
        else {
            return;
        };

        let mut best: Option<(u64, ProjectLine, Gold)> = None;
        for line in &self.project_lines {
            let expected_revenue = expected_revenue_for(&self.agents[agent_index], line);
            let present_value = schedule
                .present_value(expected_revenue, line.period_len)
                .unwrap_or(expected_revenue);
            let expected_cost =
                u64::from(line.required_labor).saturating_add(input_cost_basis(line));
            if present_value.0 <= expected_cost {
                continue;
            }
            let surplus = present_value.0 - expected_cost;
            let replace = best
                .as_ref()
                .map(|(best_surplus, best_line, _)| {
                    surplus > *best_surplus
                        || (surplus == *best_surplus
                            && (line.period_len, line.id) > (best_line.period_len, best_line.id))
                })
                .unwrap_or(true);
            if replace {
                best = Some((surplus, line.clone(), expected_revenue));
            }
        }
        let Some((_, line, expected_revenue)) = best else {
            return;
        };

        let project = start_project(
            owner,
            &line,
            M2ProjectId(self.next_m2_project_id),
            self.tick,
            expected_revenue,
        );
        self.next_m2_project_id = self.next_m2_project_id.saturating_add(1);
        self.m2_projects.push(project);
    }

    fn owner_has_active_project(&self, owner: AgentId) -> bool {
        self.m2_projects.iter().any(|project| {
            project.owner == owner
                && matches!(
                    project.state,
                    M2ProjectState::Forming | M2ProjectState::Waiting | M2ProjectState::Mature
                )
        })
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
            let free_gold = self.free_gold_after_all_reserves(owner);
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
            if self.free_gold_after_all_reserves(owner) < amount {
                continue;
            }
            if !self.labor_reservations.reserve_order(&self.agents, &order) {
                continue;
            }
            let trades = {
                let mut market = LaborMarketView {
                    agents: &mut self.agents,
                    reservations: &mut self.labor_reservations,
                    projects: &mut self.m2_projects,
                    lines: &self.project_lines,
                };
                self.labor_book
                    .add_order(order, Some(project_id), self.tick.0, &mut market)
            };
            self.record_labor_trades_used(&trades);
            self.labor_trades.extend(trades);
        }
    }

    fn project_max_wage(&self, project_id: M2ProjectId, schedule: &AgioSchedule) -> Option<Gold> {
        let project = self
            .m2_projects
            .iter()
            .find(|project| project.id == project_id)?;
        let line = find_line(&self.project_lines, project.line)?.clone();
        let remaining_labor = line.required_labor.saturating_sub(project.labor_advanced);
        if remaining_labor == 0 {
            return None;
        }
        let horizon = remaining_project_horizon(project, self.tick);
        let present_value = schedule
            .present_value(project.expected_revenue, horizon)
            .unwrap_or(project.expected_revenue);
        let remaining_surplus = present_value
            .saturating_sub(project.advanced_gold)
            .saturating_sub(Gold(input_cost_basis(&line)));
        Some(Gold(remaining_surplus.0 / u64::from(remaining_labor)))
    }

    fn post_labor_asks(&mut self) {
        let agent_order = self.agent_order.clone();
        let debt_views = self.agent_debt_views();
        for agent_index in agent_order {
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
                let mut market = LaborMarketView {
                    agents: &mut self.agents,
                    reservations: &mut self.labor_reservations,
                    projects: &mut self.m2_projects,
                    lines: &self.project_lines,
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
            let mut schedule = initial_schedule.clone();
            for horizon in [1u8, 2, 4] {
                if let Some(future_limit) = schedule.min_future_due_for_lending(Gold(1), horizon) {
                    if self.post_loan_order(*agent, LoanSide::Lend, future_limit, horizon) {
                        let Some(updated) = self.schedule_for_agent(*agent) else {
                            break;
                        };
                        schedule = updated;
                    }
                }
            }
        }
        for (agent, initial_schedule) in schedules {
            let mut schedule = initial_schedule.clone();
            for horizon in [1u8, 2, 4] {
                if let Some(future_limit) = schedule.max_future_due_for_borrowing(Gold(1), horizon)
                {
                    if self.post_loan_order(*agent, LoanSide::Borrow, future_limit, horizon) {
                        let Some(updated) = self.schedule_for_agent(*agent) else {
                            break;
                        };
                        schedule = updated;
                    }
                }
            }
        }
    }

    fn post_loan_order(
        &mut self,
        agent: AgentId,
        side: LoanSide,
        future_limit: Gold,
        horizon: u8,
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
            side,
            present: Gold(1),
            future_limit,
            horizon,
            seq: self.seq,
            expires_tick: self.tick.0 + ORDER_TTL,
        };
        if !self.loan_reservations.reserve_order(&self.agents, &order) {
            return false;
        }
        let trades = self.loan_book.add_order(
            order,
            self.tick.0,
            &mut self.agents,
            &mut self.loan_reservations,
            &mut self.debts,
            &mut self.next_debt_id,
        );
        self.loan_trades.extend(trades);
        true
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
        let project_counts = self.project_counts();
        M2Record {
            tick: self.tick.0,
            total_gold: self.total_gold(),
            spot_trades: u32::try_from(tick_spot_trades.len()).unwrap_or(u32::MAX),
            labor_trades: u32::try_from(tick_labor_trades.len()).unwrap_or(u32::MAX),
            loan_trades: u32::try_from(tick_loan_trades.len()).unwrap_or(u32::MAX),
            debts_open: debt_counts.open,
            debts_settled: debt_counts.settled,
            debts_defaulted: debt_counts.defaulted,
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
    }

    fn free_gold_after_all_reserves(&self, agent: AgentId) -> Gold {
        let Some(index) = self.agent_index_for(agent) else {
            return Gold::ZERO;
        };
        self.agents[index]
            .gold
            .saturating_sub(self.reserved_gold_all(agent))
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
}

fn agent_order_for(agents: &[Agent]) -> Vec<usize> {
    let mut indices = (0..agents.len()).collect::<Vec<_>>();
    indices.sort_by_key(|index| agents[*index].id);
    indices
}

fn m2_scenario_name(name: &str) -> Option<ScenarioName> {
    match name {
        "time-market-basic" => Some(ScenarioName::TimeMarketBasic),
        "roundabout-capital" => Some(ScenarioName::RoundaboutCapital),
        "sound-money-100pct" => Some(ScenarioName::SoundMoney100Pct),
        _ => None,
    }
}

fn expected_revenue_for(agent: &Agent, line: &ProjectLine) -> Gold {
    let belief = belief_for(agent, line.output_good);
    Gold(belief.expected.0.saturating_mul(u64::from(line.output_qty)))
}

fn input_cost_basis(line: &ProjectLine) -> u64 {
    line.input_goods
        .iter()
        .map(|(_, qty)| u64::from(*qty))
        .fold(0u64, u64::saturating_add)
}

fn remaining_project_horizon(project: &M2Project, tick: Tick) -> u8 {
    let remaining = project.maturity.0.saturating_sub(tick.0).max(1);
    u8::try_from(remaining).unwrap_or(u8::MAX)
}

fn project_salvage_value(project: &M2Project) -> Gold {
    Gold(
        project
            .advanced_gold
            .0
            .saturating_mul(u64::from(project.salvage_bps.min(10_000)))
            / 10_000,
    )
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
