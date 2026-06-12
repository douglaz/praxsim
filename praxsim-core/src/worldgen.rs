//! Deterministic randomized V2 world generation for the emergence harness.
//!
//! This module is an instrument, not a decision module: it constructs
//! `MarketScenario` casts that the existing barter/saleability/promotion
//! machinery then runs unchanged. All randomness lives here, at world
//! GENERATION time, consumed from `Rng` (xorshift64*) in a fixed order and
//! sub-seeded per world index. The tick loop draws nothing.
//!
//! The generator privileges no good: it draws a candidate subset of the
//! static V2 pool uniformly and distributes endowments and wants across the
//! draw uniformly. There is no per-good bias constant anywhere below;
//! `generator_designates_no_winner` is the guard.

use crate::agent::{Agent, AgentId, Role, Want, WantKind};
use crate::expect::PriceBelief;
use crate::good::{Gold, GoodId, Horizon, Stock, CLOTH, FOOD, GOLD, ORE, SALT, WOOD};
use crate::money::{MarketMoneyConfig, MengerianConfig};
use crate::rng::Rng;
use crate::scenario::{MarketScenario, ScenarioName};

/// The static V2 candidate good pool (id order, excluding NET). No good is
/// privileged; the generator draws subsets and distributes endowments/wants
/// uniformly across the draw.
pub const GOOD_POOL: [GoodId; 6] = [GOLD, FOOD, WOOD, SALT, CLOTH, ORE];

/// Cosmetic scenario name for generated worlds. The harness owns world
/// generation, so this is display-only and is never parsed as a built-in.
pub const GENERATED_WORLD_NAME: &str = "emergence-world";

/// Econ ticks each generated world runs (a non-promoting world at the final
/// tick counts as non-emergent).
pub const WORLD_PERIODS: u64 = 40;

/// Internal generator constants for the store-of-value (future-horizon) demand.
/// These are NOT envelope knobs; they shape the patience ingredient the salt
/// cast hand-authored, here randomized so no good is privileged.
const FUTURE_NEED_QTY: (u8, u8) = (3, 6);
const FUTURE_HORIZON: (u8, u8) = (1, 4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldEnvelope {
    pub population: (u16, u16),
    pub candidate_goods: (u8, u8),
    pub endowed_goods_per_agent: (u8, u8),
    pub endowment_qty: (u8, u8),
    pub wants_per_agent: (u8, u8),
    /// Share of agents (in bps) given an additional `Later`-horizon want.
    pub future_want_share_bps: u16,
}

impl Default for WorldEnvelope {
    fn default() -> Self {
        Self {
            population: (6, 40),
            candidate_goods: (3, 6),
            endowed_goods_per_agent: (1, 2),
            endowment_qty: (1, 4),
            wants_per_agent: (1, 6),
            future_want_share_bps: 3_000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldFamily {
    Random,
    Degenerate,
}

impl WorldFamily {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "random" => Some(Self::Random),
            "degenerate" => Some(Self::Degenerate),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Random => "random",
            Self::Degenerate => "degenerate",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldClass {
    InEnvelope,
    OutOfEnvelope,
}

impl WorldClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InEnvelope => "in-envelope",
            Self::OutOfEnvelope => "out-of-envelope",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldProfile {
    pub population: u16,
    pub candidate_goods: u8,
    pub surplus_goods: u8,
    pub class: WorldClass,
}

#[derive(Clone, Debug)]
pub struct GeneratedWorld {
    pub world_seed: u64,
    pub scenario: MarketScenario,
    pub profile: WorldProfile,
}

/// Sub-seed for world `world_index`: the master `Rng::new(master_seed)` draws
/// one u64 per world index in order; world *i* uses the `(i+1)`-th draw. This
/// makes the corpus a pure function of `(master_seed, count, family,
/// envelope)` while keeping each world reproducible in isolation.
pub fn sub_seed(master_seed: u64, world_index: u32) -> u64 {
    let mut rng = Rng::new(master_seed);
    let mut seed = 0u64;
    for _ in 0..=world_index {
        seed = rng.next_u64();
    }
    seed
}

/// Generate world `world_index` from `master_seed`. Worlds are never resampled:
/// the returned world is profiled and classified, never discarded.
pub fn generate_world(
    master_seed: u64,
    world_index: u32,
    family: WorldFamily,
    envelope: &WorldEnvelope,
) -> GeneratedWorld {
    let world_seed = sub_seed(master_seed, world_index);
    generate_world_from_seed(world_seed, family, envelope)
}

pub(crate) fn generate_world_from_seed(
    world_seed: u64,
    family: WorldFamily,
    envelope: &WorldEnvelope,
) -> GeneratedWorld {
    let mut rng = Rng::new(world_seed);

    let candidate_count = draw_in_range(
        &mut rng,
        u64::from(envelope.candidate_goods.0),
        u64::from(envelope.candidate_goods.1),
    ) as usize;
    let candidates = draw_subset(&mut rng, &GOOD_POOL, candidate_count);

    let population = draw_in_range(
        &mut rng,
        u64::from(envelope.population.0),
        u64::from(envelope.population.1),
    ) as u16;

    let agent_stock_slots = max_good_id(&GOOD_POOL);
    let agents = match family {
        WorldFamily::Random => generate_random_agents(&mut rng, population, &candidates, envelope),
        WorldFamily::Degenerate => generate_degenerate_agents(
            &mut rng,
            population,
            &candidates,
            envelope,
            agent_stock_slots,
        ),
    };

    let surplus = surplus_goods(&agents);
    let class = if surplus >= 2 {
        WorldClass::InEnvelope
    } else {
        WorldClass::OutOfEnvelope
    };
    let profile = WorldProfile {
        population,
        candidate_goods: u8::try_from(candidates.len()).unwrap_or(u8::MAX),
        surplus_goods: surplus,
        class,
    };

    let scenario = build_scenario(world_seed, population, agents, candidates);
    GeneratedWorld {
        world_seed,
        scenario,
        profile,
    }
}

fn generate_random_agents(
    rng: &mut Rng,
    population: u16,
    candidates: &[GoodId],
    envelope: &WorldEnvelope,
) -> Vec<Agent> {
    let mut agents = Vec::with_capacity(usize::from(population));
    let stock_slots = max_good_id(&GOOD_POOL);
    for id in 1..=population {
        let endowed_count = draw_in_range(
            rng,
            u64::from(envelope.endowed_goods_per_agent.0),
            u64::from(envelope.endowed_goods_per_agent.1),
        ) as usize;
        let endowed = draw_subset(rng, candidates, endowed_count);

        let mut stock = Stock::new(stock_slots);
        for good in &endowed {
            let qty = draw_in_range(
                rng,
                u64::from(envelope.endowment_qty.0),
                u64::from(envelope.endowment_qty.1),
            ) as u32;
            stock.add(*good, qty);
        }

        // Wants sit predominantly on non-held goods so gains from trade exist
        // by construction of preferences, not of outcomes.
        let non_held: Vec<GoodId> = candidates
            .iter()
            .copied()
            .filter(|good| !endowed.contains(good))
            .collect();
        let want_pool: &[GoodId] = if non_held.is_empty() {
            candidates
        } else {
            &non_held
        };

        let want_count = draw_in_range(
            rng,
            u64::from(envelope.wants_per_agent.0),
            u64::from(envelope.wants_per_agent.1),
        ) as usize;
        let mut scale = Vec::new();
        for _ in 0..want_count {
            let good = want_pool[draw_index(rng, want_pool.len())];
            scale.push(near_want(good));
        }

        // A future_want_share_bps fraction of agents additionally carry a
        // larger Later-horizon want on a randomly drawn good — the demand for
        // a store of value, randomized so the winner varies.
        let roll = draw_in_range(rng, 0, 9_999) as u16;
        if roll < envelope.future_want_share_bps {
            let good = candidates[draw_index(rng, candidates.len())];
            let need = draw_in_range(
                rng,
                u64::from(FUTURE_NEED_QTY.0),
                u64::from(FUTURE_NEED_QTY.1),
            ) as usize;
            let horizon = draw_in_range(
                rng,
                u64::from(FUTURE_HORIZON.0),
                u64::from(FUTURE_HORIZON.1),
            ) as u8;
            for _ in 0..need {
                scale.push(future_want(good, horizon));
            }
        }

        agents.push(build_agent(id, stock, scale, stock_slots));
    }
    agents
}

fn generate_degenerate_agents(
    rng: &mut Rng,
    population: u16,
    candidates: &[GoodId],
    envelope: &WorldEnvelope,
    stock_slots: u16,
) -> Vec<Agent> {
    // Every agent receives the identical endowment and identical want scale,
    // and every want is satisfied by the agent's own holdings: zero gains from
    // barter. Mechanically valid worlds in which no good should ever promote.
    let good = candidates[draw_index(rng, candidates.len())];
    let want_count = draw_in_range(
        rng,
        u64::from(envelope.wants_per_agent.0),
        u64::from(envelope.wants_per_agent.1),
    ) as u32;
    let drawn_qty = draw_in_range(
        rng,
        u64::from(envelope.endowment_qty.0),
        u64::from(envelope.endowment_qty.1),
    ) as u32;
    let hold_qty = drawn_qty.max(want_count).max(1);

    let mut agents = Vec::with_capacity(usize::from(population));
    for id in 1..=population {
        let mut stock = Stock::new(stock_slots);
        stock.add(good, hold_qty);
        let mut scale = Vec::new();
        for _ in 0..want_count {
            scale.push(near_want(good));
        }
        agents.push(build_agent(id, stock, scale, stock_slots));
    }
    agents
}

fn near_want(good: GoodId) -> Want {
    Want {
        kind: WantKind::Good(good),
        horizon: Horizon::Next,
        qty: 1,
        satisfied: false,
    }
}

fn future_want(good: GoodId, horizon: u8) -> Want {
    Want {
        kind: WantKind::Good(good),
        horizon: Horizon::Later(horizon),
        qty: 1,
        satisfied: false,
    }
}

fn build_agent(id: u16, stock: Stock, scale: Vec<Want>, max_good_id: u16) -> Agent {
    let belief_slots = usize::from(max_good_id) + 1;
    let expect = vec![PriceBelief::new(Gold(2), Gold(1)); belief_slots];
    Agent {
        id: AgentId(u32::from(id)),
        scale,
        stock,
        gold: Gold::ZERO,
        labor_capacity: 0,
        hunger_deficit: 0,
        roles: vec![Role::Trader],
        expect,
    }
}

fn build_scenario(
    world_seed: u64,
    population: u16,
    agents: Vec<Agent>,
    candidates: Vec<GoodId>,
) -> MarketScenario {
    let config = MengerianConfig {
        candidate_goods: candidates,
        // Floors scale with population so a 40-agent world cannot promote on a
        // 6-agent quorum. Pinned formulas (recorded in the calibration report):
        //   min_total_acceptances = max(12, population)
        //   min_acceptor_agents   = max(3, population * 3 / 10)
        min_total_acceptances: u32::from(population).max(12),
        promotion_threshold_bps: 4_500,
        lead_margin_bps: 1_500,
        min_acceptor_agents: min_acceptor_agents(population),
        min_counterpart_goods: 2,
        stability_ticks: 2,
        indirect_min_acceptance_share_bps: 3_000,
    };

    MarketScenario {
        name: GENERATED_WORLD_NAME,
        scenario: ScenarioName::MengerGoldMoney,
        seed: world_seed,
        periods: WORLD_PERIODS,
        agents,
        recipes: Vec::new(),
        events: Vec::new(),
        money: MarketMoneyConfig::Emergent(config),
    }
}

fn min_acceptor_agents(population: u16) -> u16 {
    let scaled = u32::from(population) * 3 / 10;
    u16::try_from(scaled.max(3)).unwrap_or(u16::MAX)
}

fn max_good_id(goods: &[GoodId]) -> u16 {
    goods.iter().map(|good| good.0).max().unwrap_or(0)
}

/// Number of goods `g` for which at least one agent holds `g` beyond its own
/// near (Now/Next) `g`-wants AND at least one other agent has a near `g`-want
/// without holding any `g`. Classification is computed on the generated cast;
/// worlds are never resampled to force a class.
pub fn surplus_goods(agents: &[Agent]) -> u8 {
    let mut count = 0u8;
    for &good in &GOOD_POOL {
        let surplus_holder = agents
            .iter()
            .any(|agent| agent.stock.get(good) > near_wants_for(agent, good));
        let needy_non_holder = agents
            .iter()
            .any(|agent| agent.stock.get(good) == 0 && near_wants_for(agent, good) > 0);
        if surplus_holder && needy_non_holder {
            count = count.saturating_add(1);
        }
    }
    count
}

fn near_wants_for(agent: &Agent, good: GoodId) -> u32 {
    let count = agent
        .scale
        .iter()
        .filter(|want| {
            want.kind == WantKind::Good(good)
                && matches!(want.horizon, Horizon::Now | Horizon::Next)
        })
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

fn draw_in_range(rng: &mut Rng, lo: u64, hi: u64) -> u64 {
    if hi <= lo {
        return lo;
    }
    let span = hi - lo + 1;
    lo + rng.next_u64() % span
}

fn draw_index(rng: &mut Rng, len: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    (rng.next_u64() % len as u64) as usize
}

/// Uniform random `k`-subset of `pool` via partial Fisher-Yates, returned in
/// id order. No good is privileged: every good is equally likely to be drawn.
fn draw_subset(rng: &mut Rng, pool: &[GoodId], k: usize) -> Vec<GoodId> {
    let mut items = pool.to_vec();
    let k = k.min(items.len()).max(1);
    for i in 0..k {
        let j = i + draw_index(rng, items.len() - i);
        items.swap(i, j);
    }
    let mut chosen = items[..k].to_vec();
    chosen.sort();
    chosen
}

#[cfg(test)]
mod tests {
    use super::{
        generate_world, sub_seed, surplus_goods, WorldClass, WorldEnvelope, WorldFamily, GOOD_POOL,
        WORLD_PERIODS,
    };
    use crate::good::GoodId;
    use crate::money::MarketMoneyConfig;

    #[test]
    fn generation_is_a_pure_function_of_seed_and_index() {
        let envelope = WorldEnvelope::default();
        let a = generate_world(7, 13, WorldFamily::Random, &envelope);
        let b = generate_world(7, 13, WorldFamily::Random, &envelope);
        assert_eq!(a.world_seed, b.world_seed);
        assert_eq!(a.scenario.agents.len(), b.scenario.agents.len());
        assert_eq!(a.profile, b.profile);
    }

    #[test]
    fn sub_seed_matches_sequential_master_draws() {
        use crate::rng::Rng;
        let mut master = Rng::new(99);
        for index in 0..8 {
            assert_eq!(master.next_u64(), sub_seed(99, index));
        }
    }

    #[test]
    fn generated_world_is_valid_v2_with_scaled_floors() {
        let envelope = WorldEnvelope::default();
        let world = generate_world(18, 0, WorldFamily::Random, &envelope);
        let population = world.profile.population;
        assert!((6..=40).contains(&population));
        let MarketMoneyConfig::Emergent(config) = &world.scenario.money else {
            panic!("generated worlds must use emergent money");
        };
        assert_eq!(config.min_total_acceptances, u32::from(population).max(12));
        assert_eq!(
            config.min_acceptor_agents,
            u16::try_from((u32::from(population) * 3 / 10).max(3)).unwrap()
        );
        assert_eq!(config.promotion_threshold_bps, 4_500);
        assert_eq!(world.scenario.periods, WORLD_PERIODS);
        assert!(world.scenario.agents.iter().all(|agent| agent.gold.0 == 0));
    }

    #[test]
    fn degenerate_world_has_no_surplus_goods() {
        let envelope = WorldEnvelope::default();
        for index in 0..25 {
            let world = generate_world(5, index, WorldFamily::Degenerate, &envelope);
            assert_eq!(surplus_goods(&world.scenario.agents), 0);
            assert_eq!(world.profile.class, WorldClass::OutOfEnvelope);
        }
    }

    #[test]
    fn candidate_goods_are_drawn_from_the_pool() {
        let envelope = WorldEnvelope::default();
        let world = generate_world(18, 3, WorldFamily::Random, &envelope);
        let MarketMoneyConfig::Emergent(config) = &world.scenario.money else {
            panic!("emergent money expected");
        };
        for good in &config.candidate_goods {
            assert!(GOOD_POOL.contains(good));
        }
        assert!(!config.candidate_goods.contains(&GoodId(3)), "NET excluded");
    }
}
