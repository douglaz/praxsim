//! M1 multi-agent market society.

use std::collections::{BTreeMap, BTreeSet};

use crate::agent::{Agent, AgentId, TickProvisions, WantKind};
use crate::expect::PriceBelief;
use crate::good::{Gold, GoodId, Stock, FOOD, NET, WOOD};
use crate::market::{Order, OrderBook, OrderSide, Reservations, Trade};
use crate::money::{DesignatedMoney, MoneyRegime};
use crate::project::{Recipe, RecipeId, Tick};
use crate::record::MarketRecord;
use crate::rng::Rng;
use crate::scenario::{Event, EventKind, MarketScenario};
use crate::sim::{direct_recipe_candidates, execute_direct_recipe_for_agent, DirectRecipeAction};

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

pub struct Society {
    pub tick: Tick,
    pub agents: Vec<Agent>,
    pub recipes: Vec<Recipe>,
    pub books: Vec<OrderBook>,
    pub records: Vec<MarketRecord>,
    pub trades: Vec<Trade>,
    #[allow(dead_code)]
    rng: Rng,
    seq: u64,
    events: Vec<Event>,
    pub reservations: Reservations,
    money: DesignatedMoney,
    market_goods: Vec<GoodId>,
    max_good_id: u16,
    live_quotes: Vec<LiveQuote>,
    agent_order: Vec<usize>,
    agent_index: Vec<(AgentId, usize)>,
}

impl Society {
    pub fn from_scenario(scenario: MarketScenario) -> Self {
        let market_goods = market_goods_for(&scenario);
        let max_good_id = max_good_id(&market_goods, scenario.money.money_good());
        let books = market_goods.iter().copied().map(OrderBook::new).collect();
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
            trades: Vec::new(),
            rng: Rng::new(scenario.seed),
            seq: 0,
            events: scenario.events,
            reservations,
            money: scenario.money,
            market_goods,
            max_good_id,
            live_quotes: Vec::new(),
            agent_order,
            agent_index,
        }
    }

    pub fn run(&mut self, periods: u64) {
        for _ in 0..periods {
            self.step();
        }
    }

    pub fn step(&mut self) {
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
        let mut remaining = self.agents[index].labor_capacity;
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
            self.trades.push(trade);
        }
        self.sync_live_quotes();
        if !affected_agents.is_empty() {
            self.cancel_changed_live_quotes_for_agents(&affected_agents);
        }
    }

    fn available_agent(&self, agent_index: usize, existing: Option<usize>) -> Option<Agent> {
        let source = &self.agents[agent_index];
        let reserved_gold = self.reservations.reserved_gold(source.id);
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
            .reservations
            .reserved_gold(agent_id)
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
}

fn agent_order_for(agents: &[Agent]) -> Vec<usize> {
    let mut indices = (0..agents.len()).collect::<Vec<_>>();
    indices.sort_by_key(|index| agents[*index].id);
    indices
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
