# Implementation Spec 07: M5 V2 Phase 1 Barter and Mengerian Commodity-Money Emergence

## Status

This is the next milestone after `impl-06.md`.

It was written after reviewing the current docs and code on 2026-06-04.

Current source truth:

- M0 through M4 are implemented in `/home/master/p/praxsim`.
- Latest relevant commits:
  - `ab03733` fixes M4 sector price dispersion for unknown goods.
  - `79c842d` implements M4 phase B: money/bank audit tapes, sweeps, README updates.
  - `e44e9de` implements M4 phase A: read-only quantitative metrics.
  - `88dcc10` fixes M3 fiat-credit retirement and credit-receiver tagging.
- `concerns.md` says M4 is done. Population scaling and `export-serde` remain deferred.
- `plan.md` names the next economic roadmap item as v2 endogenous Mengerian money:
  start in barter, derive saleability from realized acceptance, promote the most
  saleable good to money, and later use the fiat ladder to displace it.

Current code shape:

- `praxsim-core/src/money.rs` has `MoneyRegime::money_good() -> GoodId` and
  `DesignatedMoney`. It cannot represent "no money yet".
- `praxsim-core/src/good.rs` defines `GOLD`, `FOOD`, `WOOD`, `NET`, and a `Gold`
  quantity type. `Stock` can hold arbitrary `GoodId`s, but `good_name` only names
  the built-ins.
- `praxsim-core/src/agent.rs` treats `GOLD` specially inside satisfaction and
  reservation logic. `Agent.gold` is the spendable money balance. `reservation_bid`
  and `reservation_ask` reject `GOLD`, and there is no dynamic money good.
- `praxsim-core/src/market.rs` is a money-price CDA. Bids reserve `Agent.gold`;
  asks reserve stock. There is no goods-for-goods clearing path.
- `praxsim-core/src/scenario.rs` has `ScenarioKind::{AutarkyM0, MarketM1,
  MarketM2, MarketM3}` and `MarketScenario { money: DesignatedMoney }`.
- `praxsim-core/src/society.rs` removes `scenario.money.money_good()` from
  `market_goods_for`, skips money-good bid/ask books, and uses `Agent.gold`
  throughout spot, labor, loan, M2, and M3 flows.
- `praxsim-core/src/record.rs` and `report.rs` have M0-M4 records and tapes, but
  nothing for barter, saleability, or money-emergence events.
- `praxsim/src/main.rs` dispatches by `ScenarioKind` and currently has no V2
  scenario kind or V2 tape flags.

The main design constraint is that actual `GOLD` cannot honestly be the first
emergent commodity in this milestone without first making gold an ordinary stock
good before it becomes money. Today physical gold is already separated into
`Agent.gold`, and `GOLD` is excluded from ordinary reservation and market paths.

Therefore M5 should demonstrate Mengerian emergence with a new regular stock good,
`SALT`, and leave "physical gold emerges, then fiat displaces it" for a later V2
phase that unifies commodity holdings and money balances more deeply.

## Review Addenda (patched before implementation, 2026-06-04)

These refine the spec after a code review; they OVERRIDE anything below that conflicts.

1. **Implement in TWO rb-lite phases** (the M3/M4 lesson — one run over this much surface
   ratchets the panel to max-rounds):
   - **Phase A — foundations, no V2 runner.** Steps 1-6: SALT/CLOTH/ORE goods, the
     dynamic money-good agent helpers (legacy GOLD wrappers delegate and stay
     behavior-identical), the `MarketMoneyConfig`/`MarketMoneyState` refactor with every
     M1-M4 call site updated, `barter.rs` (offers, reservations, reciprocal matching),
     `menger.rs` (saleability tracker), and ALL their unit tests. M0-M4 stays green and
     byte-stable (golden unchanged). No scenario, no step_v2, no CLI yet.
   - **Phase B — the V2 runtime.** Steps 7-13: `ScenarioKind::MarketV2`, the
     `menger-salt-money` builder, `step_v2` + promotion + post-promotion CDA, V2 records/
     renderers/tapes, CLI flags, the integration tests, source gates, and the in-repo
     README update. (`plan.md` is outside the repo and is updated separately.)
2. **Scenario sizing (REQUIRED — the M0-M2.5/M3 lesson).** `menger-salt-money` is the
   tuning-heavy deliverable. Give every agent EXACT stocks and scales, then RUN and TUNE
   until the full trace holds — do NOT weaken assertions. Tune TWO sub-targets
   separately: (a) the barter phase — repeated barter with salt clearing EVERY floor
   (>=12 total acceptances, >=45% share, >=15% lead, >=3 acceptor agents, >=2
   counterpart goods, 2 stability ticks) and promotion firing exactly once at a
   deterministic tick; (b) the post-money phase — actual CDA spot trades in the emerged
   salt money afterward.
3. **Good-id reuse with M4.** SALT=GoodId(4) and CLOTH=GoodId(5) are the ids used by the
   M4 test `sector_price_dispersion_aggregates_unknown_goods_into_one_sector` as
   "unknown" goods. That test stays valid because the M4 sector map is UNCHANGED in M5:
   only FOOD is consumer and WOOD/NET capital; SALT/CLOTH/ORE map to the single Other
   sector. Do NOT extend the M4 sector map in this milestone.
4. **Stock and max-good-id sizing.** The scenario `stock()` helper builds
   `Stock::new(3)` (covers GoodId 0..=3 only). The V2 builder needs its own stock helper
   sized for ORE=GoodId(6), and `max_good_id` (society.rs) currently takes
   `(market_goods, money: GoodId)` — with emergent money there may be NO money good yet,
   so its signature must accept the optional/candidate set per §7 ("max_good_id must
   include ... emergent candidate goods").
5. **Barter qty semantics (pinned).** A barter offer's `qty` is a count of 1-for-1 unit
   swaps; a match fills `min(a.qty, b.qty)` at the fixed 1:1 ratio. Saleability counts
   TWO acceptances per completed TRADE (one per side), independent of qty, exactly as
   §Saleability says — do not count per unit.
6. **Regression bar.** The M3 golden constant stays `0x27c2_820c_7db0_795a` through BOTH
   phases, and M0-M4 table/CSV output is byte-stable — the money-config refactor must be
   purely structural for designated-money scenarios. If golden moves, the refactor
   leaked into behavior; fix the leak, never the constant.

## Goal

Add a deterministic V2 market scenario that starts with no designated money, clears
direct barter, measures saleability from realized barter acceptance, promotes one
commodity to money, and then continues with the existing money-price CDA using the
emerged commodity as the dynamic money good.

The demonstration target is:

1. Agents begin with heterogeneous goods and ordinal value scales.
2. Before money exists, agents can only exchange goods for goods.
3. Saleability is derived from realized barter trades, not seeded popularity,
   constants, random choice, or final utility.
4. Once one commodity is accepted broadly and persistently enough, the society
   promotes it as money.
5. After promotion, the promoted commodity is no longer traded as an ordinary stock
   good. Its stock units become spendable money units, and the existing CDA trades
   other goods against it.
6. M0-M4 behavior and golden/invariant tests stay unchanged.

The built-in scenario for this milestone is `menger-salt-money`.

## Non-Goals

Do not implement these in M5:

- No banking, fiduciary media, fiat, Gresham effects, or gold-to-fiat displacement
  for V2.
- No M2/M3 integration for emergent money.
- No attempt to make `GOLD` emerge before the physical-gold/money-balance refactor.
- No f64 saleability scores. Use integer counts and basis points only.
- No random population scaling.
- No barter price ratios beyond one unit for one unit.
- No external dependencies.
- No broad rename of `Gold` or `Agent.gold`; isolate the legacy naming behind V2
  records that call the field "money units".

## Domain Rules

### Barter

Barter is direct ownership exchange:

```text
Agent A gives one unit of good X and receives one unit of good Y.
Agent B gives one unit of good Y and receives one unit of good X.
```

For M5, all barter trades are 1-for-1. This is intentional. Ratios, multi-good
bundles, and money-price discovery before money exists belong in later milestones.

A barter trade may execute only when all of these are true:

- The two agents are different.
- Both agents still hold the stock they offered after reservations.
- Both offers are live and not expired.
- The swap is ordinally acceptable under the agent's own value scale.
- The swap does not break a higher-ranked already-provided Now/Next want.
- No money balance is involved.

### Direct Barter Offer

An agent may post a direct barter offer when it has:

- a near-term unsatisfied `WantKind::Good(receive_good)` for `Horizon::Now` or
  `Horizon::Next`;
- a unit of `give_good` that is not reserved for a higher-ranked Now/Next want;
- `give_good != receive_good`.

The receiving good must provision the target want in a counterfactual state where
the offered good is removed and the received good is added.

### Narrow Indirect Exchange

M5 needs a small, explicit indirect-exchange rule so saleability is not only a
post-hoc statistic.

After at least one good has a provisional saleability lead, an agent may post an
indirect offer for that provisional leader even if it has no direct consumption
want for the leader:

```text
give_good -> provisional_leader
```

This is allowed only when:

- the agent has an unsatisfied near-term direct want for some other `target_good`;
- the provisional leader is not `target_good`;
- the provisional leader has met the configured `indirect_min_acceptance_share_bps`
  and breadth floors;
- giving `give_good` does not break any higher-ranked provided want;
- the offer records `IndirectFor { target_good }` as its reason.

On later ticks, the received leader is just stock. The same direct-barter offer
builder may offer it for the final `target_good`. The agent is accepting the more
saleable good instrumentally, not because saleability is a final want.

### Saleability

Saleability is measured only from completed barter trades.

For every barter trade, count two acceptances:

- A accepted B's good.
- B accepted A's good.

For each candidate good, track:

- `acceptances`: completed acceptances of that good.
- `acceptor_agents`: unique agents who accepted that good.
- `counterpart_goods`: unique goods exchanged against that good.
- `acceptance_share_bps = acceptances * 10_000 / total_acceptances`.

Promotion eligibility requires all configured floors:

- `total_acceptances >= min_total_acceptances`;
- candidate `acceptance_share_bps >= promotion_threshold_bps`;
- candidate leads the runner-up by at least `lead_margin_bps`;
- candidate has `min_acceptor_agents`;
- candidate has `min_counterpart_goods`;
- the same candidate remains eligible for `stability_ticks` consecutive ticks.

All arithmetic must be checked or saturating integer arithmetic. Do not use floats.

### Promotion

Promotion happens after the barter clearing and saleability observation for a tick.
The tick's V2 record must say whether promotion happened.

Promotion of `money_good` performs this atomic transition:

1. Cancel all live barter offers and release their stock reservations.
2. Cancel any live spot quotes for `money_good` and release reservations.
3. For each agent, move its `stock[money_good]` into `agent.gold` as money units:

   ```text
   agent.gold += Gold(stock[money_good] as u64)
   stock[money_good] = 0
   ```

4. Remove `money_good` from `market_goods`.
5. Keep or rebuild CDA books only for non-money goods.
6. Set the emergent money state to `Some(money_good)`.
7. Freeze saleability promotion state. Post-money spot trades do not alter the
   historical barter saleability score.

If any addition would overflow, promotion must fail closed with no partial mutation.
The built-in scenario should be far below that limit, but the guard belongs in code.

## Code Changes

### 1. Goods

In `praxsim-core/src/good.rs` add named V2 commodities:

```rust
pub const SALT: GoodId = GoodId(4);
pub const CLOTH: GoodId = GoodId(5);
pub const ORE: GoodId = GoodId(6);
```

Update `good_name`:

```rust
SALT => "salt",
CLOTH => "cloth",
ORE => "ore",
```

Do not change existing good ids.

### 2. Dynamic Money-Good Helpers

Do not rename `Agent.gold` in M5. Instead add dynamic helper methods that treat
the current money good as the good satisfied by `Agent.gold`.

In `agent.rs`, keep existing public wrappers for M0-M4:

```rust
pub fn recompute_satisfaction(&mut self) { ... uses GOLD ... }
pub fn reservation_bid(&self, good: GoodId, qty: u32) -> Option<Gold> { ... uses GOLD ... }
pub fn reservation_ask(&self, good: GoodId, qty: u32) -> Option<Gold> { ... uses GOLD ... }
```

Add parameterized equivalents:

```rust
pub fn recompute_satisfaction_for_money(&mut self, money_good: GoodId);
pub(crate) fn consume_now_wants_with_provisions_for_money(
    &mut self,
    money_good: GoodId,
) -> (Consumption, TickProvisions);
pub(crate) fn recompute_satisfaction_with_provisions_for_money(
    &mut self,
    provisions: &TickProvisions,
    money_good: GoodId,
);
pub fn reservation_bid_for_money(
    &self,
    good: GoodId,
    qty: u32,
    money_good: GoodId,
) -> Option<Gold>;
pub fn reservation_ask_for_money(
    &self,
    good: GoodId,
    qty: u32,
    money_good: GoodId,
) -> Option<Gold>;
```

Semantics:

- `money_good` wants are provisioned from `Agent.gold`.
- `money_good` is skipped by food/stock consumption, the same way `GOLD` is skipped
  today.
- Bids reject `good == money_good`.
- Asks reject `good == money_good`.
- Existing methods delegate to the new methods with `GOLD`.

Add a barter-only counterfactual helper:

```rust
pub fn would_accept_barter_swap(
    &self,
    give_good: GoodId,
    receive_good: GoodId,
    qty: u32,
) -> bool;
```

This helper treats `receive_good` and `give_good` as ordinary stock goods. It should
not use `Agent.gold` except for preserving existing `GOLD` wants if a test creates
them. The V2 scenario should avoid `GOLD` wants before promotion.

### 3. Money Model

Replace the one-good-only assumption with an explicit configured state.

In `money.rs` add:

```rust
pub trait MoneyRegime {
    fn current_money_good(&self) -> Option<GoodId>;

    fn is_money_good(&self, good: GoodId) -> bool {
        self.current_money_good() == Some(good)
    }

    fn saleability_bps(&self, _good: GoodId) -> Option<u16> {
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarketMoneyConfig {
    Designated(DesignatedMoney),
    Emergent(MengerianConfig),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarketMoneyState {
    Designated(DesignatedMoney),
    Emergent(MengerianEmergence),
}
```

Keep an inherent `DesignatedMoney::money_good(&self) -> GoodId` if that reduces
churn, but update decision code to use `current_money_good()` where money may be
absent.

Add integer config defaults:

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MengerianConfig {
    pub candidate_goods: Vec<GoodId>,
    pub min_total_acceptances: u32,
    pub promotion_threshold_bps: u16,
    pub lead_margin_bps: u16,
    pub min_acceptor_agents: u16,
    pub min_counterpart_goods: u16,
    pub stability_ticks: u8,
    pub indirect_min_acceptance_share_bps: u16,
}
```

Suggested built-in values:

```text
min_total_acceptances = 12
promotion_threshold_bps = 4_500
lead_margin_bps = 1_500
min_acceptor_agents = 3
min_counterpart_goods = 2
stability_ticks = 2
indirect_min_acceptance_share_bps = 3_000
```

`MengerianEmergence` should own the saleability tracker, current promoted good,
stable-winner counter, and `promoted_at_tick`.

### 4. Barter Module

Add `praxsim-core/src/barter.rs`.

Core types:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarterReason {
    DirectWant,
    IndirectFor { target: GoodId },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarterOffer {
    pub agent: AgentId,
    pub give_good: GoodId,
    pub receive_good: GoodId,
    pub qty: u32,
    pub reason: BarterReason,
    pub seq: u64,
    pub expires_tick: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarterTrade {
    pub tick: u64,
    pub a: AgentId,
    pub b: AgentId,
    pub a_gives: GoodId,
    pub b_gives: GoodId,
    pub qty: u32,
    pub a_reason: BarterReason,
    pub b_reason: BarterReason,
}
```

Add a `BarterBook` that matches reciprocal offers:

```text
A: give X, receive Y
B: give Y, receive X
```

Guardrails:

- reject self-trades;
- reject zero quantity;
- reject expired offers;
- reserve offered stock;
- release reservations on cancel, expiration, and fill;
- do not allow one stock unit to back multiple live offers;
- re-check stock and ordinal acceptability immediately before applying the swap.

`BarterBook` should be independent of `market.rs`. Do not shoehorn barter into
`OrderBook`, because money-price orders and goods-for-goods offers reserve different
assets and have different observability.

### 5. Saleability Module

Add `praxsim-core/src/menger.rs` or keep the implementation in `money.rs` if small.
Prefer `menger.rs` once the tracker has more than a few helpers.

Core record:

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaleabilitySnapshot {
    pub tick: u64,
    pub good: GoodId,
    pub acceptances: u32,
    pub acceptance_share_bps: u16,
    pub acceptor_agents: u16,
    pub counterpart_goods: u16,
    pub eligible: bool,
    pub winner: bool,
}
```

`SaleabilityTracker` responsibilities:

- observe completed barter trades;
- count both goods accepted in each trade;
- derive integer shares;
- choose the eligible winner, if any;
- require stable winner ticks before promotion;
- expose provisional leader for indirect barter;
- emit deterministic snapshots sorted by `(tick, good)`.

Tie-breaking must be deterministic. If two goods tie in share and breadth, choose
no winner until one has a strict lead. Do not break ties by lower `GoodId`.

### 6. Scenario

Add `ScenarioKind::MarketV2`.

Add `ScenarioName::MengerSaltMoney` with CLI name `menger-salt-money` and a
description like:

```text
barter society where salt becomes commodity money through realized saleability
```

Update:

- `BUILTIN_SCENARIOS`;
- `ScenarioName::parse`;
- `ScenarioName::kind`;
- `ScenarioName::regime` if needed. V2 should either keep returning
  `Regime::SoundGold` for compatibility or avoid regime fields in V2 records.
- `builtin_market_scenario`.

Change `MarketScenario`:

```rust
pub money: MarketMoneyConfig,
```

All existing M1-M3 builders should use:

```rust
money: MarketMoneyConfig::Designated(DesignatedMoney { good: GOLD })
```

The new V2 builder should use:

```rust
money: MarketMoneyConfig::Emergent(MengerianConfig { ... })
```

The V2 scenario must start with:

- `Agent.gold == Gold::ZERO` for every agent;
- no `WantKind::Good(GOLD)` wants;
- ordinary stock holdings in `FOOD`, `WOOD`, `SALT`, `CLOTH`, and `ORE`;
- enough direct salt wants and cross-good wants to produce repeated barter;
- enough non-salt wants after promotion that post-money CDA trades execute.

Recommended shape:

- two food-heavy agents wanting salt and one other good;
- two wood-heavy agents wanting salt and one other good;
- one cloth-heavy agent wanting salt and food;
- one ore-heavy agent wanting salt and wood;
- two salt-heavy agents wanting food, wood, cloth, and ore;
- one connector agent that first accepts salt indirectly for a non-salt target once
  salt has a provisional saleability lead.

Keep the scenario deterministic and small enough to inspect from table output.

### 7. Society Tick Flow

Extend `Society` rather than creating a second top-level runner, but keep the V2
logic isolated in helper methods and modules.

Add fields similar to:

```rust
v2_enabled: bool,
money: MarketMoneyState,
barter_book: Option<BarterBook>,
barter_trades: Vec<BarterTrade>,
saleability_snapshots: Vec<SaleabilitySnapshot>,
v2_records: Vec<V2Record>,
```

`Society::step()` should branch before M1:

```rust
if self.v2_enabled {
    self.step_v2();
    return;
}
```

V2 tick order:

1. Clear tick-local labor/consumption counters as M1 does.
2. Apply events, but V2 should reject M2/M3 bank/issuer events in scenario setup.
3. Run the direct production/consumption pass. Before promotion use stock-goods
   semantics. After promotion use `*_for_money(current_money_good)` helpers.
4. If no money has emerged:
   - purge expired barter offers;
   - cancel invalid barter offers;
   - generate direct offers;
   - generate indirect offers if a provisional leader exists;
   - clear reciprocal barter matches;
   - observe barter trades into saleability;
   - append saleability snapshots;
   - maybe promote.
5. If money has emerged:
   - purge expired CDA orders;
   - cancel changed live quotes;
   - post bid/ask quotes using `reservation_*_for_money(..., money_good)`;
   - clear CDA trades;
   - observe prices and nudge unfilled quotes using the existing M1 mechanics.
6. Append one `V2Record`.
7. Increment tick.

`market_goods_for` must remove a money good only when `current_money_good()` is
`Some(good)`. Before emergence, `SALT` remains an ordinary market/barter good.

`max_good_id` must include:

- all market goods;
- designated money good, if any;
- emergent candidate goods.

### 8. Records and Reports

In `record.rs` add:

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum V2Phase {
    #[default]
    Barter,
    Money,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct V2Record {
    pub tick: u64,
    pub phase: V2Phase,
    pub money_good: Option<GoodId>,
    pub promoted_this_tick: bool,
    pub barter_trades: u32,
    pub spot_trades: u32,
    pub candidate_good: Option<GoodId>,
    pub candidate_share_bps: Option<u16>,
    pub runner_up_share_bps: Option<u16>,
    pub total_money_units: Gold,
    pub bid_count: u32,
    pub ask_count: u32,
    pub expired_orders: u32,
}
```

Also expose `BarterTrade` and `SaleabilitySnapshot` either from their modules or
record them in `record.rs` if that matches local style better.

In `report.rs` add:

- `render_v2(&[V2Record], OutputFormat)`;
- `render_barter_tape(&[BarterTrade])`;
- `render_saleability_tape(&[SaleabilitySnapshot])`.

Stable CSV headers:

```text
tick,phase,money_good,promoted_this_tick,barter_trades,spot_trades,candidate_good,candidate_share_bps,runner_up_share_bps,total_money_units,bid_count,ask_count,expired_orders
```

```text
tick,a,b,a_gives,b_gives,qty,a_reason,b_reason
```

```text
tick,good,acceptances,acceptance_share_bps,acceptor_agents,counterpart_goods,eligible,winner
```

Table output may be narrower, but every CSV field above must be present.

### 9. CLI

Update `praxsim/src/main.rs`:

- Add `ScenarioKind::MarketV2` dispatch.
- Add flags:
  - `--barter-tape`;
  - `--saleability-tape`.
- Permit `--spot-tape` for V2 after promotion.
- Keep `--tape` behavior unchanged for M1 unless you deliberately preserve it as
  an alias for M1 only.
- Keep the "only one tape may be selected" rule.
- Reject M3 audit tapes for V2.
- Reject V2 barter/saleability tapes for non-V2 scenarios.

Example commands that must work:

```bash
cargo run -p praxsim -- run menger-salt-money -f table
cargo run -p praxsim -- run menger-salt-money -f csv
cargo run -p praxsim -- run menger-salt-money --barter-tape
cargo run -p praxsim -- run menger-salt-money --saleability-tape
cargo run -p praxsim -- run menger-salt-money --spot-tape
```

Update `help` and `scenarios`.

### 10. Documentation

Update `/home/master/p/plan.md` after implementation:

- mark M5/V2 phase 1 as implemented;
- explicitly state that M5 uses salt as the emergent commodity because physical
  gold is still represented as the existing money-balance field;
- add a follow-up V2 phase for making gold an ordinary pre-money stock good and
  then connecting emergent gold to the existing fiat ladder.

Update `/home/master/p/praxsim/README.md`:

- add the `menger-salt-money` scenario;
- add the V2 commands and tape flags;
- state that M5 is a barter-to-commodity-money milestone, not a banking/fiat
  milestone.

## Acceptance Tests

Add tests in focused files, preferably:

- `praxsim-core/tests/m5_barter.rs`;
- `praxsim-core/tests/m5_menger.rs`;
- CLI unit tests in `praxsim/src/main.rs` tests.

Required test coverage:

### Dynamic Money Good

- `dynamic_money_good_wants_are_satisfied_from_money_balance`: with `money_good =
  SALT`, `WantKind::Good(SALT)` is provisioned from `Agent.gold`.
- `dynamic_money_good_is_not_consumed_as_stock`: Now/Next money-good wants do not
  remove `stock[SALT]` after promotion because promoted salt is no longer stock.
- `legacy_gold_wrappers_still_match_existing_behavior`: existing `GOLD` methods
  behave as before.

### Barter

- `barter_trade_swaps_only_stock_goods`: a completed barter changes only stock,
  not `Agent.gold`.
- `barter_trade_preserves_goods_conservation`: total units per good are unchanged.
- `barter_rejects_self_trade`.
- `barter_reservations_prevent_double_spend`.
- `barter_expiration_releases_reserved_stock`.
- `barter_offer_requires_ordinal_improvement`.
- `barter_offer_preserves_higher_ranked_wants`.
- `indirect_offer_requires_provisional_saleability_and_final_want`.

### Saleability

- `saleability_counts_realized_acceptances_only`: unfilled offers do not count.
- `saleability_counts_both_sides_of_trade`: one trade increments two accepted goods.
- `saleability_requires_breadth_not_single_pair_churn`.
- `saleability_requires_strict_lead`: ties do not promote.
- `saleability_stability_ticks_delay_promotion`.
- `saleability_uses_integer_bps`.

### Promotion

- `menger_scenario_promotes_salt_once`: `menger-salt-money` promotes `SALT` exactly
  once by a deterministic tick.
- `promotion_moves_money_good_stock_into_money_balances`.
- `promotion_removes_money_good_from_market_goods`.
- `promotion_cancels_barter_and_money_good_quotes`.
- `after_promotion_spot_trades_use_emerged_money`.
- `post_promotion_total_money_units_are_conserved`.

### Scenario and CLI

- `menger_money_emergence_is_deterministic`: two runs produce identical V2 records.
- `menger_csv_has_stable_header`.
- `barter_tape_has_stable_header`.
- `saleability_tape_has_stable_header`.
- `cli_lists_menger_salt_money`.
- `cli_rejects_barter_tape_for_m1_m2_m3`.
- `cli_rejects_money_tape_for_v2`.

### Regression

- All existing M0-M4 tests pass unchanged.
- Existing M3 golden hash remains unchanged.
- Existing `market-barterish-gold`, `sound-money-100pct`, and
  `fiat-credit-expansion` outputs remain semantically unchanged.

### Source Gates

Extend the existing source-gate style in `praxsim-core/src/lib.rs`:

- `metrics`, `sweep`, and M4 records still do not feed decision modules.
- `barter.rs` and `menger.rs` must not be imported by `bank.rs`, `issuer.rs`,
  `ledger.rs`, `timemarket.rs`, or `shadow.rs`.
- `bank.rs`, `issuer.rs`, and `ledger.rs` must not import V2 saleability types.

`society.rs` may orchestrate V2 because it is already the scenario runner, but
banking and credit modules must remain ignorant of barter emergence.

## Implementation Order

Use this order to keep failures localized:

1. Add `SALT`, `CLOTH`, `ORE` names and tests.
2. Add dynamic money-good agent helpers with tests. Keep existing wrappers green.
3. Add `MarketMoneyConfig` and `MarketMoneyState`; update designated-money call
   sites for M1-M4.
4. Add `ScenarioKind::MarketV2` and the `menger-salt-money` builder, but do not
   wire the CLI until the runner works.
5. Add `barter.rs` with reservation and matching unit tests.
6. Add `menger.rs` saleability tracker with pure unit tests.
7. Add V2 fields and `step_v2` in `Society`.
8. Implement promotion and post-promotion CDA using dynamic money-good helpers.
9. Add V2 records and renderers.
10. Add CLI flags, help, and scenario listing.
11. Add source gates.
12. Update `plan.md` and `praxsim/README.md`.
13. Run full verification.

Do not proceed to gold emergence or fiat displacement until these steps are green.

## Verification Commands

Implementation agents must run:

```bash
cd /home/master/p/praxsim
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
cargo run -p praxsim -- run menger-salt-money -f table
cargo run -p praxsim -- run menger-salt-money -f csv
cargo run -p praxsim -- run menger-salt-money --barter-tape
cargo run -p praxsim -- run menger-salt-money --saleability-tape
cargo run -p praxsim -- run menger-salt-money --spot-tape
cargo run -p praxsim -- run fiat-credit-expansion -f csv
cargo run -p praxsim -- metrics fiat-credit-expansion -f table
cargo run -p praxsim -- sweep fiat-credit-expansion --vary issuer-credit-per-tick=0,1,2,3 -f csv
```

Final implementation report should include:

- the tick where salt is promoted;
- the final saleability snapshot for salt and the runner-up;
- whether post-promotion spot trades occurred;
- confirmation that M3 golden output did not change;
- any intentionally deferred V2.2 work.

## Handoff Notes

The core M5 line is this: barter and saleability are part of exchange behavior,
but M4 metrics remain read-only observations. Do not use M4 metrics to choose the
money good.

The `Gold` type name is now a legacy implementation detail. In V2 output, call it
`money_units` once salt has been promoted. A later refactor can rename the type,
but M5 should not spend its budget on cross-cutting naming churn.

Do not hide the salt choice. The README and `plan.md` should say plainly that salt
is the M5 proving commodity because current gold is already represented as a money
balance. That keeps the model honest and sets up the next milestone cleanly.

The next milestone after M5 should be V2 phase 2: make physical gold an ordinary
pre-money stock good, let gold win saleability in the same emergence machinery,
then connect the emerged gold money to the existing bank/fiat ladder.
