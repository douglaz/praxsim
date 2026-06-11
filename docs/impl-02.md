# Implementation Spec 02: M1 Designated-Gold Market Society

Source architecture: `plan.md`

Previous slice: `impl-01.md` / M0 Crusoe autarky.

This spec is the second executable slice of `praxsim`. It turns the one-agent
Crusoe kernel into a small multi-agent market society with **gold designated as
the money good**. Agents still hold ordinal value scales. They now exchange
physical goods through per-good order books, with every bid/ask derived from an
ordinal rank-walk against each agent's own gold wants. Prices are realized by
actual bilateral trades.

M1 is not ABCT yet. It exists to prove that money prices and exchange can emerge
from individual action without aggregate demand/supply functions or a global
solver.

## Outcome

Extend `~/p/praxsim` so it supports:

- multiple agents;
- `GOLD` as designated commodity money;
- per-agent gold balances;
- gold wants on value scales;
- reservation bid/ask derivation by ordinal rank-walk;
- per-good continuous double auction order books;
- deterministic order placement and matching;
- adaptive price expectations used only to shade orders within reservation
  bounds;
- market scenarios and reports that show realized prices, volumes, and trade
  tapes;
- invariant tests proving conservation, consent, no self-trades, no aggregate
  clearing functions, and price traceability.

## Scope

M1 includes:

- `good.rs`: add `GOLD`, `Gold`, and money formatting helpers.
- `agent.rs`: extend `Agent` with `gold`, basic roles, and reservation
  bid/ask APIs.
- New `money.rs`: `MoneyRegime` and `DesignatedMoney`.
- New `expect.rs`: per-agent adaptive `PriceBelief`.
- New `market.rs`: order books, orders, trades, reserve/unreserve accounting.
- New `society.rs` or extended `sim.rs`: a multi-agent tick loop that combines
  simple per-agent production/consumption with market posting and clearing.
- `scenario.rs`: add M1 built-ins.
- `record.rs` and `report.rs`: market snapshots and optional trade tape output.
- CLI: `--tape` for trade audit.

M1 excludes:

- loans, IOUs, time market, `AgioSchedule`, and interest;
- banks, deposits, claims, bank reserves, fiat, TMS;
- endogenous Mengerian money emergence;
- ABCT scenarios;
- TOML parsing;
- external crates;
- any aggregate equation or market-clearing solver;
- multi-agent capital-project ownership. M0 projects stay in the M0 `World`.
  M1 market scenarios should use direct recipes and initial endowments only.

## Prerequisites

RESOLVED in shipped M0, and the rule is: **abandonment is checked before
completion.** Two M0 tests pin it:

- `ready_initial_project_completes_without_extra_project_labor` — a project at or
  over `required_labor` **completes** (no extra labor) *when it still has an
  instrumental rank* (its enabling recipe is enabled): `completed_projects == 1`,
  `nets == 1`.
- `same_tick_disabled_recipe_abandons_ready_project_before_completion` — if the
  project has **lost** its instrumental rank that tick (e.g. its enabling recipe,
  `FishWithNet`, was disabled by a same-tick event), the abandonment pass runs
  first and it is **abandoned even though it was ready**: `completed_projects == 0`,
  `abandoned_projects == 1`, with capital consumed.

So a ready project completes only if it has not lost its instrumental rank;
otherwise it is abandoned. M1 keeps this unchanged and adds no new project
lifecycle semantics: M1 is pure exchange, and the M0 `Project` stays inside the
M0 `World`.

## Design Commitments

1. **Gold is designated, not emergent.** M1 treats `GOLD` as the money good by
   scenario construction. Do not implement saleability competition.
2. **Gold is a scarce good.** It is held by agents, can be wanted on ordinal
   scales, and is conserved exactly.
3. **Prices are not computed.** Agents post orders. The order book matches
   compatible bids/asks. Realized prices are resting-order limits.
4. **Reservation prices are ordinal.** No utility scores, no willingness-to-pay
   curves, no `fn(price) -> quantity`.
5. **Expectations are subordinate.** `PriceBelief` can shade order placement but
   can never move an order beyond the ordinal reservation.
6. **Metrics are read-only.** Average price, volume, spread, and wealth reports
   cannot be imported by decision logic.

## Workspace Changes

Add files:

```text
praxsim-core/src/money.rs
praxsim-core/src/expect.rs
praxsim-core/src/market.rs
praxsim-core/src/society.rs      # preferred: keep M0 World intact; M1 Society is separate
praxsim-core/tests/m1_market.rs
```

Update:

```text
praxsim-core/src/lib.rs
praxsim-core/src/good.rs
praxsim-core/src/agent.rs
praxsim-core/src/scenario.rs
praxsim-core/src/record.rs
praxsim-core/src/report.rs
praxsim/src/main.rs
README.md
```

Keep `praxsim-core` pure `std`.

## Data Model

### `good.rs`

Add `GOLD` and fixed-point money:

```rust
pub const GOLD: GoodId = GoodId(0);
pub const FOOD: GoodId = GoodId(1);
pub const WOOD: GoodId = GoodId(2);
pub const NET: GoodId = GoodId(3);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Gold(pub u64);
```

Required `Gold` API:

```rust
impl Gold {
    pub const ZERO: Gold = Gold(0);

    pub fn checked_add(self, other: Gold) -> Option<Gold>;
    pub fn checked_sub(self, other: Gold) -> Option<Gold>;
    pub fn saturating_add(self, other: Gold) -> Gold;
    pub fn saturating_sub(self, other: Gold) -> Gold;
    pub fn mul_qty(self, qty: u32) -> Option<Gold>;
}
```

Rules:

- Gold amounts are integer grains. Use `u64`.
- No floating-point money balances.
- `Stock` remains physical goods. Do not store `GOLD` in `Stock`; use
  `Agent.gold`.

### `money.rs`

M1 only needs designated commodity money:

```rust
pub trait MoneyRegime {
    fn money_good(&self) -> GoodId;
    fn is_money_good(&self, good: GoodId) -> bool {
        self.money_good() == good
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DesignatedMoney {
    pub good: GoodId,
}
```

Built-in M1 scenarios must use `DesignatedMoney { good: GOLD }`.

No fiat, claims, reserves, ledgers, or money-supply aggregates in M1.

### `agent.rs`

Extend `Agent`:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Household,
    Producer,
    Trader,
}

pub struct Agent {
    pub id: AgentId,
    pub scale: Vec<Want>,
    pub stock: Stock,
    pub gold: Gold,
    pub labor_capacity: u32,
    pub hunger_deficit: u32,
    pub roles: Vec<Role>,
}
```

Existing M0 scenarios can initialize `gold = Gold::ZERO` and
`roles = vec![Role::Household]`.

Add `WantKind::Good(GOLD)` support. A gold want means command over future
exchange opportunities. In M1, gold wants are what let an agent rank giving up
goods for gold or giving up gold for goods without cardinal utility.

Gold satisfaction rules:

- `Good(GOLD)` wants are provisioned from `Agent.gold`, not `Stock`.
- Gold is not consumed by ordinary `consume_now_wants`; it is reserved or
  transferred only by market orders and trades.
- When recomputing satisfaction, walk gold wants in scale order and reserve
  available gold grains against earlier gold wants exactly like stock-backed
  `Next` goods. A gold grain cannot satisfy two gold wants.
- `Good(GOLD) @ Later(_)` may be provisioned by current gold in M1. The M0
  distant-provision gate applies to consumer goods, not to money balances.

## Reservation Rank-Walks

Implement reservation price derivation in `agent.rs` or a new
`reservation.rs`. Keep it independent from `market.rs`.

### Pure Provisioning Predicate (reconcile with M0)

The rank-walk evaluates HYPOTHETICAL endowments, so it must NOT call M0's
`recompute_satisfaction` (which mutates `self` and, critically, does **not** mark
`Now` wants satisfied — only `consume_now_wants` does). Add a pure, borrow-free
predicate the rank-walk can call on a candidate `(scale, stock, gold)` without
mutation:

```rust
// Is this want provisioned by simply HOLDING this endowment? Used only by
// reservation derivation, never by the live tick's consume/recompute pass.
fn want_provisioned_by_holding(scale: &[Want], idx: usize, stock: &Stock, gold: Gold) -> bool
```

Reservation-time satisfaction semantics (distinct from the live consume/recompute
split — this is what reconciles the reservation predicate with M0's live pass):

- `Good(g) @ Now` and `Good(g) @ Next` (`g != GOLD`): provisioned when on-hand
  `stock.get(g) >= qty` after reserving for higher-ranked same-good wants. For
  reservation purposes ACQUIRING stock satisfies a `Now` want too (the agent
  could consume it now) — if you require the consume pass here, every bid
  targeting a `Now` want is rejected and buyers never bid.
- `Good(g) @ Later(_)` (`g != GOLD`): NOT provisioned by holding stock (the M0
  capital-only reach gate still applies). M1 has no capital, so a buyer whose
  only want for a good is `Later` cannot satisfy it by purchase and will not bid
  for it. Built-in M1 trade-wants are therefore `Now`/`Next` (see Scenarios).
- `Good(GOLD) @ any`: provisioned from `gold` (not `Stock`), including `Later`
  (money is general command over the future; the distant-provision gate is for
  consumer goods only). Reserve gold grains against higher-ranked gold wants
  first, exactly as stock is reserved for goods.

Every bid/ask rule below is defined in terms of THIS predicate.

### Core Types

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Bid,
    Ask,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reservation {
    pub side: Side,
    pub good: GoodId,
    pub limit: Gold,
    pub qty: u32,
}
```

### Marginal Want Helpers

Required helpers:

```rust
impl Agent {
    pub fn first_unsatisfied_good_rank(&self, good: GoodId) -> Option<usize>;
    pub fn would_accept_buy(&self, good: GoodId, qty: u32, price: Gold) -> bool;
    pub fn would_accept_sell(&self, good: GoodId, qty: u32, price: Gold) -> bool;
    pub fn reservation_bid(&self, good: GoodId, qty: u32) -> Option<Gold>;
    pub fn reservation_ask(&self, good: GoodId, qty: u32) -> Option<Gold>;
}
```

Use counterfactual rank-walks, not formulas. For M1 populations and prices,
brute-force search over integer gold grains is acceptable and easier to audit.

### Bid Rule

For a bid to buy `qty` of non-money good `X` (the target must be a `Now`/`Next`
want — a `Later` consumer want is not provisioned by purchased stock; see the
Provisioning Predicate):

1. Find the rank of the highest unsatisfied `Good(X) @ {Now,Next}` want.
2. For a candidate price `p`, evaluate the predicate on the HYPOTHETICAL
   endowment `(gold - p, stock + qty of X)` — no mutation of the live agent.
3. Accept the candidate only if the target `X` want is provisioned under that
   predicate and no want ranked above the target loses provisioning because gold
   was surrendered (the surrendered gold may un-provision only gold wants ranked
   BELOW the target).
4. `reservation_bid` is the largest accepted `p <= free_gold`.
5. Return `None` when the agent has no unsatisfied `Now`/`Next` `X` want, no
   spendable gold, or no positive price is acceptable.

For M1, one `Good(GOLD)` want represents one gold grain unless `qty > 1`; if a
gold want has `qty = n`, it represents `n` adjacent marginal grains at that
rank.

### Ask Rule

For an ask to sell `qty` of non-money good `X`:

1. Verify the agent owns at least `qty` units of `X` not reserved by other live
   orders.
2. Identify the highest-ranked currently satisfied `Good(X)` want that would
   become unsatisfied if `qty` of `X` were removed. If no current want is served
   by the marginal unit, treat the lost rank as worse than every listed want.
3. For a candidate price `p`, simulate: remove `qty` of `X`, add `p` gold,
   recompute satisfaction/provisioning.
4. Accept the candidate only if all wants ranked above the lost `X` rank remain
   satisfied and at least one gold want at or above the lost rank becomes
   satisfied. If the marginal unit served no want, any listed gold want may
   justify sale.
5. `reservation_ask` is the smallest accepted positive `p`.
6. Return `None` if no amount of gold represented on the scale justifies
   surrendering `X`.

Simplifying rule for M1:

- If the owned unit of `X` serves no current want, its lost rank is worse than
  every listed want, so any gold want justifies the sale. Then `reservation_ask`
  is the smallest positive `p` whose gold provisions the agent's first
  unsatisfied gold want (typically `p = Gold(1)` when that want is a single
  grain), bounded by the agent's scale.

### What Not To Do

Do not:

- assign utility numbers to wants;
- use market prices to compute reservation prices;
- use aggregate supply/demand curves;
- use expected price as reservation price;
- let an order exceed `reservation_bid` or undercut `reservation_ask`.

## Expectations

### `expect.rs`

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceBelief {
    pub expected: Gold,
    pub step: Gold,
    pub last_seen: u64,
}
```

Required API:

```rust
impl PriceBelief {
    pub fn new(expected: Gold, step: Gold) -> Self;
    pub fn observe(&mut self, price: Gold, tick: u64);
    pub fn shade_bid(self, reservation: Gold) -> Gold;
    pub fn shade_ask(self, reservation: Gold) -> Gold;
    /// No-fill belief adjustment: an unfilled order nudges `expected` toward
    /// the reservation it failed to transact at, by at most `step`.
    pub fn nudge_unfilled_bid(&mut self, reservation: Gold, tick: u64);
    pub fn nudge_unfilled_ask(&mut self, reservation: Gold, tick: u64);
}
```

Rules:

- `observe` moves `expected` toward realized price by at most `step`.
- `shade_bid(reservation)` returns `min(reservation, expected + step)`.
- `shade_ask(reservation)` returns `max(reservation, expected.saturating_sub(step))`.
- `nudge_unfilled_bid` raises `expected` toward the agent's reservation bid by at
  most `step`; `nudge_unfilled_ask` lowers `expected` toward the reservation ask
  by at most `step`. Neither crosses the reservation.
- If there is no recent price, initial beliefs come from the scenario.
- Beliefs affect posting only, never ordinal reservation derivation.

No-Fill Belief Adjustment — why it is needed: `observe` fires only on realized
trades, but the price-discovery scenario starts with non-crossing beliefs (buyers
below sellers). With observe-only updates the book deadlocks — no cross, no trade, no
observation, frozen beliefs, forever — so the "≥5 trades" assertion can never be
met. The no-fill nudge moves an agent's belief toward its own fixed ordinal
reservation when its order does not fill, so dispersed beliefs converge until
reservations cross and the first trades happen. Reservations are never breached,
so the nudge cannot push a trade against an agent's value scale.

Agent belief storage:

```rust
pub struct Agent {
    ...
    pub expect: Vec<PriceBelief>, // indexed by GoodId. GOLD may be unused.
}
```

M0 scenarios can initialize this vector empty if the M0 path does not use it.

## Market

### `market.rs`

Implement per-good order books. Do not use `HashMap`; use `Vec<OrderBook>`
indexed by `GoodId` or `BTreeMap` ladders inside each book.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderSide {
    Bid,
    Ask,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub agent: AgentId,
    pub side: OrderSide,
    pub good: GoodId,
    pub limit: Gold,
    pub qty: u32,
    pub seq: u64,
    pub expires_tick: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trade {
    pub tick: u64,
    pub good: GoodId,
    pub buyer: AgentId,
    pub seller: AgentId,
    pub price: Gold,
    pub qty: u32,
}

pub struct OrderBook {
    pub good: GoodId,
    pub bids: BTreeMap<(Reverse<Gold>, u64), Order>,
    pub asks: BTreeMap<(Gold, u64), Order>,
    pub tape: Vec<Trade>,
}
```

Order-book rules:

- One book per non-money good.
- `GOLD` has no order book in M1.
- Bids sort by highest price then lowest `seq`.
- Asks sort by lowest price then lowest `seq`.
- A trade occurs when best bid limit >= best ask limit.
- Realized price is the resting/passive order's limit.
- Reject self-trades.
- Support partial fills.
- Preserve unfilled remainder until expiry.
- Purge expired orders at tick start.

### Passive Price Rule

When a new order enters:

- If it crosses resting orders, it is the aggressor.
- Match against resting orders in priority order.
- Trade price is the resting order's limit.
- Any unfilled aggressor remainder rests in the book if not expired.

This requires `add_order(order, tick, agents) -> Vec<Trade>` rather than a
batch-clearing solver. Batch construction is allowed only if orders are then
inserted sequentially by deterministic `seq`.

### Reservation Accounting

Before matching, reserve assets for live orders:

- Bid reserves `limit * qty` gold.
- Ask reserves `qty` units of the good.

On trade:

- Buyer pays `price * qty`, not bid limit.
- Release unused bid reserve for the filled quantity.
- Seller receives gold.
- Buyer receives goods.

Implementation options:

1. Track reserves inside `Society` with per-agent `reserved_gold` and
   `reserved_stock`.
2. Or remove assets when posting and return unused balances on expiry/cancel.

Prefer option 1 for auditability. Add helper:

```rust
pub struct Reservations {
    pub gold: Vec<Gold>,      // by AgentId index
    pub goods: Vec<Stock>,    // by AgentId index
}
```

Invariant (option 1, source of truth = `Agent.gold` / `Agent.stock`; reserves are
an overlay, so `free = held - reserved`):

```text
for every agent, every tick:  reserved_gold[a]  <= agent[a].gold
                              reserved_stock[a] <= agent[a].stock   (per good)
conservation:  sum_a agent[a].gold  is constant across the whole run
               sum_a stock(a, g)    changes only by production/consumption, never by trade
```

A trade moves gold and goods between the two agents' balances and releases the
matching reserves; it never creates or destroys either.

## Society Tick Loop

Keep M0 `World` for autarky scenarios. Add `Society` for M1:

```rust
pub struct Society {
    pub tick: Tick,
    pub agents: Vec<Agent>,
    pub recipes: Vec<Recipe>,
    pub books: Vec<OrderBook>,
    pub records: Vec<Record>,
    pub trades: Vec<Trade>,
    rng: Rng,
    seq: u64,
    events: Vec<Event>,
    reservations: Reservations,
}
```

M1 `step` order:

1. Apply scenario events.
2. Purge expired orders and release reserves.
3. For each agent in `AgentId` order:
   - clear tick-local satisfaction;
   - consume `Now` wants;
   - allocate simple direct-production labor using the M0 ordinal planner pieces
     for `GatherFood`, `CutWood`, and `FishWithNet`.
4. Recompute each agent's satisfaction after production.
5. For each agent in `AgentId` order, build candidate market orders:
   - bids for goods with unsatisfied wants;
   - asks for goods held beyond higher-ranked own wants;
   - no orders for `GOLD`.
6. Insert orders sequentially by `seq`; match immediately.
7. Update price beliefs: `observe` from this tick's realized trades, and apply
   the no-fill belief adjustment to agents whose bid/ask did not fill.
8. Append `MarketRecord`.
9. Increment tick.

Important boundary:

- Market trades occur after same-tick consumption/production. Goods bought in a
  tick are available for consumption in the next tick.
- This matches M0's consume-before-produce ordering and keeps tick accounting
  simple.
- Do not move M0 `Project` into `Society` in this milestone. Multi-agent capital
  ownership and factor markets are M2 work.
- The direct-recipe planning logic currently lives inside M0's `World::step`.
  Extract the `GatherFood`/`CutWood`/`FishWithNet` selection into a shared,
  `World`-independent function so `World` and `Society` cannot drift — do not
  copy-paste it.
- The built-in M1 scenarios are a PURE-EXCHANGE economy: every agent has
  `labor_capacity = 0`, so no production occurs and price formation is isolated
  from the produce-vs-buy choice (that interaction is M2). The production step
  no-ops for the built-ins but must still exist for M2.

## Order Placement

For each non-money good and each agent:

### Bid Candidate

Post a bid when:

- agent has an unsatisfied want for the good;
- `reservation_bid(good, 1)` returns `Some(limit)`;
- free gold after existing bid reserves is at least `1`.

Limit:

```text
limit = min(reservation_bid, belief.expected + belief.step)
limit <= free gold after reserves
```

Quantity:

- M1 uses `qty = 1` for all generated orders.
- Multi-unit orders may be supported by the book but are not required in
  scenario generation.

### Ask Candidate

Post an ask when:

- agent owns at least one free unit of the good;
- `reservation_ask(good, 1)` returns `Some(limit)`;
- the good is not reserved for a higher-ranked own want.

Limit:

```text
limit = max(reservation_ask, belief.expected - belief.step)
```

Quantity:

- M1 generated asks use `qty = 1`.

### TTL

Generated orders expire after `3` ticks.

Agents may have at most one live bid and one live ask per good. If a new
reservation **or a belief-shaded limit** changes a live order's posted limit,
cancel and repost (next tick) rather than stacking duplicate orders or letting a
stale limit rest until TTL. The no-fill belief adjustment moves beliefs on every
tick an order does not fill, so a live order's shaded limit usually changes each
tick — repost it so the adjustment actually reaches the book.

Cross-good gold budgeting (known M1 simplification): an agent that bids on more
than one good computes each `reservation_bid` independently against its full free
gold, then posts in deterministic good order and clamps each later bid's `limit`
to the gold still free after earlier reserves. This can post a second bid below
its true joint-ordinal reservation. Acceptable for M1 (`qty = 1`, tiny
scenarios); joint multi-good budgeting is not required here.

## Scenarios

Keep M0 scenarios unchanged. Add M1 built-ins:

All built-in M1 scenarios are PURE-EXCHANGE economies: every agent has
`labor_capacity = 0`, so goods only transfer (trade-wants are `Next`, served by
holding stock, never consumed/produced), which keeps conservation exact and the
run deterministic. Scales are listed rank-0 (most urgent) first; `G` =
`Good(GOLD) @ Later(1)`, `F` = `Good(FOOD) @ Next`, `W` = `Good(WOOD) @ Next`,
`L` = `Leisure @ Now`, each want `qty = 1`; `×k` repeats a want at k adjacent
ranks. Gold wants ranked ABOVE a goods want are what bound a buyer's
`reservation_bid` (max spend = free gold − grains held by those higher gold
wants); a seller's surplus good (serving no want) has `reservation_ask = 1`.

### `market-barterish-gold`

Purpose: smallest market society where gold mediates trades between different
endowments. One food trade and one wood trade must clear.

`periods = 12`, `seed = 10`. Initial beliefs `FOOD = Gold(3)`, `WOOD = Gold(3)`,
`step = Gold(1)`.

- agent 1 (food buyer): `gold = 10`, `food = 0`, `wood = 0`; scale `G×7, F×2, L×2`
  ⇒ 7 gold wants outrank the first food want, free gold 10 ⇒ `reservation_bid(food) = 3`.
- agent 2 (food seller): `gold = 0`, `food = 5`, `wood = 0`; scale `G×8, L×2`
  ⇒ food serves no want ⇒ `reservation_ask(food) = 1`.
- agent 3 (wood buyer): `gold = 9`, `food = 0`, `wood = 0`; scale `G×6, W×2, L×2`
  ⇒ `reservation_bid(wood) = 3`.
- agent 4 (wood seller): `gold = 0`, `wood = 6`, `food = 0`; scale `G×8, L×2`
  ⇒ `reservation_ask(wood) = 1`.

Expected behavior:

- Food trade clears (agent 1 bid ≤3 crosses agent 2 ask ≥1) and wood trade clears
  (agent 3 vs agent 4): `food_volume > 0` and `wood_volume > 0`.
- Total gold (19) is conserved; goods only transfer (no production/consumption).
- No agent trades against its reservation bound.

### `market-price-discovery`

Purpose: prove resting-order CDA price discovery and belief convergence via the
no-fill belief adjustment.

`periods = 20`, `seed = 11`, `step = Gold(1)`. Three food buyers, three food
sellers. Buyer reservations are heterogeneous (gold wants at different ranks) and
initial beliefs are dispersed so early ticks do NOT cross — without the no-fill
nudge the book would deadlock and never reach the ≥5 trades below.

- buyer b1: `gold = 20`, `food = 0`; scale `G×4, F×3, L×2` ⇒ `reservation_bid(food) = 16`; initial `FOOD` belief `Gold(1)`.
- buyer b2: `gold = 20`, `food = 0`; scale `G×6, F×3, L×2` ⇒ `reservation_bid(food) = 14`; initial belief `Gold(1)`.
- buyer b3: `gold = 20`, `food = 0`; scale `G×7, F×3, L×2` ⇒ `reservation_bid(food) = 13`; initial belief `Gold(2)`.
- sellers s1, s2, s3: `gold = 0`, `food = 6`; scale `G×8, L×2` ⇒ `reservation_ask(food) = 1`; initial `FOOD` beliefs `Gold(9)`, `Gold(8)`, `Gold(7)`.

Sizing rationale (do not under-size either side): a seller stops asking once its
gold wants are all provisioned, so `G` must exceed its food supply (`G×8 > 6`) or
supply chokes; a buyer stops bidding once it has spent down to the gold reserved
by the gold wants ranked above its food wants, so `gold` must exceed those wants
by enough to afford its food at discovered prices (`gold = 20`, ~13–16 spendable
≫ 3 food). With both sized, demand (9 food) binds and ≥5 trades clear; under-size
either and the market dies after only a handful (the original `G×4`/`gold=10`
choked it at 4).

Expected behavior:

- Early ticks: no trade / wide spreads (shaded bids below shaded asks).
- The no-fill nudge raises buyer beliefs toward their reservations (3–6) and
  lowers seller beliefs toward 1 until bids cross asks; trades then cluster.
- Realized prices are always the resting order's limit.
- At least 5 food trades clear over the 20 ticks (demand = 9 food binds; supply
  and budgets are sized not to choke it). A `price_discovery_clears_at_least_five_trades`
  test asserts this, and the golden-hash literal is recorded after the first
  correct run, as in M0.

### `market-no-mutual-benefit`

Purpose: prove no trade when no marginal pair is compatible.

`periods = 8`, `seed = 12`, `step = Gold(1)`. Each agent both refuses to sell what
it holds (its goods all serve wants → no surplus) and refuses to buy what it
lacks (gold wants outrank the missing good → `reservation_bid = None`).

- agent 1: `gold = 5`, `food = 3`, `wood = 0`; scale `F×3, G×5, W×1, L×2`.
  Its 3 food provision the 3 `F` wants (no surplus ⇒ no food ask); the lone `W`
  want (rank 8) sits below all 5 gold wants, so buying wood would un-provision a
  higher gold want ⇒ `reservation_bid(wood) = None`.
- agent 2: `gold = 5`, `wood = 3`, `food = 0`; scale `W×3, G×5, F×1, L×2`.
  Symmetric: holds its 3 wood, won't spend gold for the lower-ranked `F` want ⇒
  `reservation_bid(food) = None`.

Expected behavior:

- Most agents generate no order at all; no order crosses; zero trades.
- Conservation invariants hold trivially.

## Scenario Types

Extend `Scenario` without breaking M0:

```rust
pub enum ScenarioKind {
    AutarkyM0,
    MarketM1,
}

pub struct Scenario {
    pub name: &'static str,
    pub kind: ScenarioKind,
    pub seed: u64,
    pub periods: u64,
    pub agent: Option<Agent>,       // M0
    pub agents: Vec<Agent>,         // M1
    pub recipes: Vec<Recipe>,
    pub project_templates: Vec<ProjectTemplate>,
    pub initial_projects: Vec<Project>,
    pub events: Vec<Event>,
    pub initial_beliefs: Vec<(GoodId, PriceBelief)>,
}
```

Alternative accepted implementation:

- keep existing `Scenario` for M0;
- add `MarketScenario` for M1;
- make CLI dispatch by enum wrapper.

Prefer the alternative if it avoids many `Option` fields.

If using the shared `Scenario` form, M1 market scenarios should set
`project_templates = Vec::new()` and `initial_projects = Vec::new()`.

## Records and Reporting

### Record Types

Either extend `Record` with market fields or add `MarketRecord`.

Recommended:

```rust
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
}
```

Reports:

- table: one line per tick with volumes and last prices;
- csv: include all `MarketRecord` fields;
- tape: each trade as:

```text
tick,good,buyer,seller,price,qty
```

CLI:

```text
prax run <scenario> [-p PERIODS] [-s SEED] [-f table|csv] [--tape] [-o FILE]
```

Rules:

- `--tape` changes output to trade tape for M1 scenarios.
- `--tape` on M0 scenarios returns a clear error or prints an empty tape with
  header. Prefer a clear error.

## Invariants and Tests

Create `praxsim-core/tests/m1_market.rs`.

### Unit Tests

Add module-local unit tests:

- `gold_checked_arithmetic_is_safe`
- `reservation_bid_respects_scale`
- `reservation_ask_respects_scale`
- `reservation_bid_never_exceeds_free_gold`
- `price_belief_shades_inside_reservation`
- `price_belief_nudge_converges_toward_reservation_without_crossing`
- `cda_matches_at_resting_limit`
- `cda_supports_partial_fill`
- `cda_rejects_self_trade`
- `expired_orders_release_reserves`
- `agent_cannot_double_spend_reserved_gold`
- `agent_cannot_sell_reserved_good`

### Integration Tests

1. `market_gold_is_conserved`
   - Run every M1 scenario.
   - Assert total free gold + reserved gold is constant each tick.

2. `market_goods_are_conserved_except_production_consumption`
   - For scenarios with production disabled or fixed initial goods, assert
     physical goods transfer but do not disappear.
   - If production/consumption is enabled, assert record deltas reconcile with
     production, consumption, and trades.

3. `market_price_is_resting_order_limit`
   - Construct one book:
     - ask rests at `Gold(5)`;
     - incoming bid has limit `Gold(7)`;
     - assert trade price is `Gold(5)`.
   - Reverse direction:
     - bid rests at `Gold(7)`;
     - incoming ask has limit `Gold(5)`;
     - assert trade price is `Gold(7)`.

4. `market_no_self_trades`
   - Same agent posts crossing bid/ask.
   - Assert no trade and both orders do not match each other.

5. `market_barterish_gold_trades_food_and_wood`
   - Run `market-barterish-gold`.
   - Assert food volume > 0 and wood volume > 0.
   - Assert total gold conserved.

6. `market_no_mutual_benefit_has_zero_trades`
   - Run `market-no-mutual-benefit`.
   - Assert total trades == 0.

7. `market_runs_are_deterministic`
   - Run `market-price-discovery` twice with same seed and periods.
   - Assert records and tape are identical.

8. `golden_m1_market_series_is_stable`
   - Run `market-price-discovery`.
   - Hash integer record fields and trade fields with FNV-1a.
   - Store expected hash after first correct implementation.

## Purism Checks

These should pass from `~/p/praxsim`:

```bash
! rg "sigmoid|bisect|saving_fraction|investment_fraction|equation" praxsim-core/src
! rg "HashMap" praxsim-core/src
! rg "loan|IOU|Bank|Ledger|Fiat|NaturalRate|AgioSchedule|interest" praxsim-core/src
```

Allowed terms:

- `Gold`, `MoneyRegime`, and `DesignatedMoney` are expected in M1.
- `AgioSchedule` may appear only in docs/comments saying it is out of scope.

## CLI Acceptance Commands

These must work:

```bash
cargo run -p praxsim -- scenarios
cargo run -p praxsim -- run crusoe-capital -f table
cargo run -p praxsim -- run market-barterish-gold -f table
cargo run -p praxsim -- run market-price-discovery -f csv
cargo run -p praxsim -- run market-price-discovery --tape
cargo run -p praxsim -- run market-no-mutual-benefit -f table
```

## Implementation Order

1. Add `Gold` and `GOLD` in `good.rs`; update M0 constructors to keep working.
2. Add `money.rs` and `DesignatedMoney`.
3. Extend `Agent` with `gold`, `roles`, and `expect`; update M0 initializers.
4. Implement reservation rank-walk helpers and unit tests.
5. Implement `expect.rs` and tests.
6. Implement `market.rs` order book matching without Society integration.
7. Implement reservations and asset transfer helpers.
8. Add `MarketScenario` / M1 scenario definitions.
9. Add `Society` tick loop and market order generation.
10. Add `MarketRecord`, report rendering, and `--tape`.
11. Add M1 integration tests and golden hash.
12. Run all M0 and M1 gates.

## Definition of Done

M1 is complete when all of these pass:

```bash
cd ~/p/praxsim
cargo fmt --check
cargo build
cargo test
cargo clippy -- -D warnings
cargo run -p praxsim -- run market-barterish-gold -f table
cargo run -p praxsim -- run market-price-discovery --tape
cargo run -p praxsim -- run market-no-mutual-benefit -f csv
! rg "sigmoid|bisect|saving_fraction|investment_fraction|equation" praxsim-core/src
! rg "HashMap" praxsim-core/src
! rg "loan|IOU|Bank|Ledger|Fiat|NaturalRate|AgioSchedule|interest" praxsim-core/src
```

M0 must still pass unchanged:

```bash
cargo run -p praxsim -- run crusoe-survival
cargo run -p praxsim -- run crusoe-capital -f table
cargo run -p praxsim -- run crusoe-abandon -f csv
```

## Handoff Notes for the Agent

- Keep M1 about spot exchange only. It is tempting to add loans once gold exists;
  do not.
- If reservation rank-walks feel awkward, resist replacing them with numeric
  utility. Add better helper functions and tests instead.
- Do not let reports leak into decisions. If a decision module imports a metrics
  or report module, that is a design bug.
- If an order cannot reserve its assets, do not post it.
- Every trade must be explainable by:
  - buyer's reservation bid;
  - seller's reservation ask;
  - order-book priority;
  - resting-order price rule.
- Prefer small deterministic scenarios over large noisy ones. M1 is about
  auditability, not realism at scale.
