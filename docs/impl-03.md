# Implementation Spec 03: M2 Sound-Money Time Market and Capital Structure

Source architecture: `plan.md`

Previous slices:

- `impl-01.md` / M0 Crusoe autarky.
- `impl-02.md` / M1 designated-gold spot market society.

This spec is the third executable slice of `praxsim`. It adds intertemporal
exchange and entrepreneurial capital projects to the M1 society while staying
strictly inside sound commodity money. M2 proves that interest, saving,
borrowing, factor prices, project profit/loss, and production-structure length
can be observed from individual trades and projects without an aggregate
loanable-funds equation, without a policy rate, and without bank-created money.

M2 is still not ABCT. It builds the sound-money control case that M3 will
distort with banks, fiduciary media, fiat issuance, and Cantillon routing.

## Outcome

Extend `~/p/praxsim` so it supports:

- present-gold-for-future-gold loan orders;
- sound commodity credit only: lenders transfer gold they actually hold;
- ordinally derived lending and borrowing limits through an `AgioSchedule`;
- debt contracts that settle later by transferring existing gold;
- a simple labor factor market;
- capitalist-owned roundabout projects funded by loans and wage advances;
- project maturity, product sale, repayment, profit/loss, and abandonment;
- read-only realized agio and natural-rate proxy metrics;
- derived structure-length metrics from live projects;
- built-in sound-money scenarios, especially `sound-money-100pct`;
- invariant tests proving gold conservation, no money creation, consent,
  sound-money rate coordination, and no credit-cycle bust.

The milestone should make this run:

```bash
cargo run -p praxsim -- run sound-money-100pct -f table
```

and show a small society where patient savers lend actual gold, entrepreneurs
borrow it, hire labor, complete roundabout projects, sell output, repay loans,
and leave the money stock unchanged.

## Scope

M2 includes:

- New `agio.rs`: ordinal present/future gold quote derivation.
- New `timemarket.rs`: loan orders, loan book, loan trades, debt contracts,
  loan reservations, repayment/default settlement.
- New `factor.rs`: labor orders, labor book, labor trades, labor reservations.
- New `capital.rs`: M2 project lines and owned projects.
- New `metrics.rs`: read-only realized agio, natural-rate proxy, and
  structure-length helpers.
- `agent.rs`: add roles/helpers needed for savers, borrowers, workers, and
  capitalists; keep all reservation derivation ordinal.
- `society.rs`: extend the M1 tick loop with loan settlement, project
  planning, factor clearing, project maturity, loan-market clearing, and
  metric recording.
- `scenario.rs`: add M2 built-ins.
- `record.rs` and `report.rs`: add `M2Record` or extend `MarketRecord` in a
  backward-compatible way.
- `praxsim/src/main.rs`: expose M2 scenarios and optional loan/factor tapes.
- `README.md` and `lib.rs`: update milestone descriptions and module exports.
- `praxsim-core/tests/m2_time_market.rs`: integration coverage for M2.

M2 excludes:

- banks;
- demand deposits, bank notes, bank reserves, and claim ledgers;
- fiat money;
- fiduciary media or circulation credit;
- Cantillon first-receiver routing;
- regime changes;
- TOML parsing;
- endogenous Mengerian money emergence;
- aggregate saving/investment functions;
- any solver that sets a market-wide interest rate.

M3 owns all bank/fiat/ABCT machinery. If an M2 implementation needs a field
called `fiduciary`, `reserve_ratio`, `Bank`, `Issuer`, `BaseLedger`, or
`ClaimsLedger`, it has left this milestone.

## Prerequisites

M2 starts from the current M1 architecture:

- `Agent.gold` is the only spendable money balance.
- `Stock` stores physical non-money goods.
- `market.rs` provides CDA order books for spot goods.
- `Society` owns multiple agents, reservations, spot books, records, and trade
  tapes.
- M0 `World` remains separate; M2 work should extend `Society`, not move M0
  autarky projects into the M2 path.

RESOLVED: the M1 `market-barterish-gold` seller-scale drift (code had `G×8`,
`impl-02.md` said `G×4` — introduced by a too-broad `replace_all` when M1's
price-discovery sellers were rebalanced, which also matched barterish's identical
`G×4, L×2` seller blocks) has been fixed by updating `impl-02.md` to `G×8` to
match the verified fixture. The sellers' surplus good still gives
`reservation_ask = 1`, so the documented trades are unchanged. No M2 action is
needed; implementation-order step 1 below is therefore a no-op.

## Design Commitments

1. **Interest is realized agio, not a parameter.** No function sets "the"
   interest rate. Loan trades realize future-gold prices for present gold.
2. **Credit is present good for future good.** A loan trade transfers present
   gold now and creates a non-spendable future debt contract. This follows the
   wiki's `credit-and-deferred-payment` concept and MES framing.
3. **Commodity credit only.** A lender can lend only free `Agent.gold` that it
   actually holds. M2 never creates spendable money or money substitutes.
4. **Agio is ordinal.** `AgioSchedule` is derived from ranked present/future gold
   wants. It is a quote surface, not a scalar utility or free rate knob.
5. **Entrepreneurial calculation is monetary but bounded.** Capitalists may use
   expected product prices and own agio quotes to decide project bids. They may
   not read aggregate metrics or a policy rate.
6. **Labor supply is emergent.** Workers sell labor only when the gold gained
   outranks leisure forgone on their value scale.
7. **Metrics are read-only.** Natural-rate proxy, realized agio, structure
   length, profit/loss, and phase labels cannot be imported by decision modules.
8. **The structure of production is the project set.** Do not store a stage
   vector. Structure length is derived from live project maturities.

## Workspace Changes

Add files:

```text
praxsim-core/src/agio.rs
praxsim-core/src/timemarket.rs
praxsim-core/src/factor.rs
praxsim-core/src/capital.rs
praxsim-core/src/metrics.rs
praxsim-core/tests/m2_time_market.rs
```

Update:

```text
praxsim-core/src/lib.rs
praxsim-core/src/agent.rs
praxsim-core/src/scenario.rs
praxsim-core/src/society.rs
praxsim-core/src/record.rs
praxsim-core/src/report.rs
praxsim/src/main.rs
README.md
```

Keep `praxsim-core` pure `std`. Do not add external crates.

## Data Model

### `agio.rs`

Add an ordinal quote surface for present/future gold:

```rust
use crate::good::{Gold, Horizon};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgioQuote {
    pub present: Gold,
    pub future: Gold,
    pub horizon: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgioSchedule {
    pub lending: Vec<AgioQuote>,
    pub borrowing: Vec<AgioQuote>,
}
```

Required API:

```rust
impl AgioSchedule {
    pub fn new() -> Self;
    pub fn min_future_due_for_lending(&self, present: Gold, horizon: u8) -> Option<Gold>;
    pub fn max_future_due_for_borrowing(&self, present: Gold, horizon: u8) -> Option<Gold>;
    pub fn present_value(&self, future: Gold, horizon: u8) -> Option<Gold>;
}

impl Agent {
    pub fn derive_agio_schedule(&self, existing_debts: &[DebtContract], tick: Tick) -> AgioSchedule;
}
```

Rules:

- `AgioSchedule` is derived each tick from the agent's current scale, gold, and
  non-spendable receivables/payables. It is not manually configured.
- Quotes are integer gold grains.
- `present_value` must not use a global interest rate. It returns the largest
  present-gold outlay the agent accepts for a future-gold receipt at the given
  horizon, using the derived lending quotes.
- An agent can be both lender and borrower at different ranks/horizons if its
  scale allows it, but built-in M2 scenarios keep roles simple.

### Future Claims and Payables

M2 debt contracts are not money. They are non-spendable claims/payables created
by loan trades:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DebtId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebtState {
    Open,
    Settled,
    Defaulted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebtContract {
    pub id: DebtId,
    pub lender: AgentId,
    pub borrower: AgentId,
    pub opened_tick: Tick,
    pub due_tick: Tick,
    pub principal: Gold,
    pub due: Gold,
    pub paid: Gold,
    pub state: DebtState,
}
```

Satisfaction/provisioning rules:

- A lender's receivable may provision `Good(GOLD) @ Later(h)` only when
  `due_tick <= tick + h`.
- A receivable never provisions `Good(GOLD) @ Now` or `Good(GOLD) @ Next`.
- A receivable is not spendable in spot/factor/loan markets.
- A borrower's payable reserves future-gold capacity at its due horizon when
  deriving additional borrowing quotes. It is not a current gold reserve.
- Existing payables must reduce the future-gold wants available to justify more
  borrowing, so one future want cannot back multiple promises.

Implementation note: avoid overfitting the existing M1 `want_provisioned_by_holding`
signature. Add a new pure M2 predicate instead:

```rust
pub struct TemporalEndowment<'a> {
    pub stock: &'a Stock,
    pub gold: Gold,
    pub receivables: &'a [DebtContract],
    pub payables: &'a [DebtContract],
    pub tick: Tick,
}

pub fn want_provisioned_temporally(
    scale: &[Want],
    idx: usize,
    endowment: &TemporalEndowment<'_>,
) -> bool;
```

Keep the M1 predicate intact for spot reservations.

## Ordinal Agio Derivation

### Lending Quote

A lending quote asks: "What future gold must I receive to give up this present
gold now?"

For candidate `(present, future, horizon)`:

1. Build a hypothetical endowment:
   - current gold decreases by `present`;
   - a receivable of `future` gold is added at `tick + horizon`.
2. Evaluate the temporal provisioning predicate.
3. Accept only if:
   - at least one future `Good(GOLD) @ Later(horizon_or_later)` want that was
     previously unprovided becomes provided by the receivable;
   - no want ranked above the gained future-gold want loses provisioning.
4. `min_future_due_for_lending` is the smallest accepted `future > present`.
5. Return `None` if the agent has no free present gold, no future-gold want that
   can justify lending, or lending would unprovide a higher-ranked want.

Do not compute `future = present * (1 + r)`. Search integer future amounts up to
a conservative bound derived from the scale. A simple bound is:

```text
future <= present + total_listed_future_gold_wants_at_or_below_target + existing_gold
```

For M2 built-ins, small integer amounts make brute force acceptable.

### Borrowing Quote

A borrowing quote asks: "What future gold am I willing to promise to receive
this present gold now?"

For candidate `(present, future, horizon)`:

1. Build a hypothetical endowment:
   - current gold increases by `present`;
   - a payable of `future` gold is added at `tick + horizon`.
2. Accept only if:
   - the present gold provisions a currently unprovided present/near-term gold
     want, or enables an approved project-funding plan whose target rank is known;
   - all wants ranked above that target remain provisioned after accounting for
     the future payable;
   - the future payable consumes only future-gold wants ranked below the target.
3. `max_future_due_for_borrowing` is the largest accepted `future >= present`.
4. Return `None` if the agent has no ordinal reason to prefer present gold to
   the future gold promised.

For project funding, the target rank is the highest-ranked want served by the
funded project plan. M2 can model this with explicit present gold wants on
capitalist scales. Do not add a cardinal "investment appetite" field.

### Implied Rate for Reports

Reports may display a per-tick agio in basis points:

```text
premium = future - present
agio_bps_per_tick = premium * 10_000 / (present * horizon)
```

This is a report-only integer ratio. Decisions must not consume this value.

## Time Market

### `timemarket.rs`

Implement a continuous double auction for loans.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoanSide {
    Lend,
    Borrow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoanOrder {
    pub agent: AgentId,
    pub side: LoanSide,
    pub present: Gold,
    pub future_limit: Gold,
    pub horizon: u8,
    pub seq: u64,
    pub expires_tick: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoanTrade {
    pub tick: u64,
    pub lender: AgentId,
    pub borrower: AgentId,
    pub present: Gold,
    pub future_due: Gold,
    pub horizon: u8,
    pub debt: DebtId,
}
```

Order-book rules:

- Lend orders sort by lowest `future_limit`, then lowest `seq`.
- Borrow orders sort by highest `future_limit`, then lowest `seq`.
- Match only orders with the same `present` and `horizon`.
- A loan trade occurs when best borrow `future_limit >=` best lend
  `future_limit`.
- Realized `future_due` is the resting order's `future_limit`.
- Reject self-loans.
- M2 generated loan orders use `present = Gold(1)` by default. Larger unit sizes
  may be supported later.
- Unfilled remainders are not required because generated M2 loan orders are
  unit orders. The book may still store `qty = 1` implicitly.
- Orders expire after `3` ticks.

Reservation accounting:

- Lend orders reserve `present` gold.
- Borrow orders reserve future-obligation capacity, not current gold.
- If a lend order fills, reserved present gold is transferred to the borrower.
- If a borrow order fills, the future-obligation reservation becomes a
  `DebtContract`.
- If an order expires or is canceled, release its reservation.

Debt settlement:

- At tick start, settle debts with `due_tick <= current_tick`.
- If borrower has enough gold, transfer `due - paid` to lender and mark
  `Settled`.
- If borrower has less than required, transfer all borrower gold to lender, mark
  `Defaulted`, and record the unpaid amount.
- Settlement never creates or destroys gold.
- Built-in sound-money scenarios should avoid default; tests must still cover
  default conservation.

### Natural-Rate Proxy

M2 adds the cheap in-tick proxy from `plan.md`, but only in sound-money form:

1. At the top of the loan-market phase, before inserting actual loan orders,
   build a measurement-only copy of the loan book from current agents'
   `AgioSchedule`s.
2. Clear the copied book without mutating agents, reservations, debts, or
   expectations.
3. Convert the copied loan trades into weighted `natural_rate_proxy_bps`.
4. Clear the actual loan book normally and compute `market_rate_bps`.
5. Record `rate_gap_bps = natural_rate_proxy_bps - market_rate_bps` when both
   exist.

In M2 there is no bank or fiat credit, so the sound-money scenario should show
no sustained positive gap. M3 will add the shadow counterfactual benchmark and
credit-created order flow.

Decision code must not import `metrics.rs` or read the proxy.

## Labor Factor Market

### `factor.rs`

M2 implements labor as the first factor market. Land and reusable capital-good
leasing stay out of scope; capital goods continue to trade as ordinary spot
goods on the M1 books.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactorKind {
    Labor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactorSide {
    Hire,
    Work,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaborOrder {
    pub agent: AgentId,
    pub side: FactorSide,
    pub wage_limit: Gold,
    pub qty: u32,
    pub seq: u64,
    pub expires_tick: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaborTrade {
    pub tick: u64,
    pub employer: AgentId,
    pub worker: AgentId,
    pub wage: Gold,
    pub qty: u32,
    pub project: M2ProjectId,
}
```

Order-book rules:

- Work asks sort by lowest wage, then lowest `seq`.
- Hire bids sort by highest wage, then lowest `seq`.
- Match when best hire `wage_limit >=` best work `wage_limit`.
- Realized wage is the resting order's limit.
- Reject self-hiring.
- M2 generated orders use `qty = 1`.

Worker reservation ask:

```rust
impl Agent {
    pub fn reservation_labor_ask(&self, qty: u32) -> Option<Gold>;
}
```

Rules:

- Selling one labor hour means forgoing one unit of `Leisure @ Now`.
- Candidate wage is acceptable only if the gained gold provisions a gold want
  ranked above the leisure want forgone, while preserving all higher wants.
- If the worker has no unsatisfied leisure want and has available labor, the
  minimum wage may be `Gold(1)` if a gold want exists.
- If leisure outranks every gold want that the wage can provision, return `None`.

Employer reservation bid:

Capitalists bid for labor only against a specific project plan. The maximum wage
for the NEXT labor unit must be the per-unit share of the project's remaining
surplus, so one unit cannot exhaust the funding the project still needs for its
other labor units:

```text
remaining_surplus = present_value(expected_future_revenue, project_horizon)
                    - already_advanced_gold
                    - committed_input_cost_basis
remaining_labor   = required_labor - labor_advanced        # units still needed
max_wage          = remaining_surplus / remaining_labor    # integer division
```

All terms are integer gold grains. `present_value` comes from the capitalist's
own `AgioSchedule`. `expected_future_revenue` comes from the capitalist's
per-good `PriceBelief`, hard-bounded by physical output quantity. No aggregate
price, average price, or natural-rate metric may enter this calculation.

Dividing by `remaining_labor` is load-bearing: bidding the whole `remaining_surplus`
on one unit (the naive formula) lets the capitalist overpay for the first labor
unit and then be unable to afford the rest, stalling the project in `Forming`
forever — the time-market analog of M1's budget-exhaustion choke. The realized
wage is still the resting order's limit, usually below `max_wage`.

Reservation accounting:

- Work asks reserve labor capacity.
- Hire bids reserve gold for `wage_limit * qty`.
- On fill, employer gold transfers to worker and the project receives labor.
- Unsold labor is available for leisure/direct production only if the M2 tick
  phase has not already passed those choices. Built-in M2 scenarios should keep
  direct production disabled or irrelevant so factor-market behavior is isolated.

## Capital Projects

### `capital.rs`

M2 projects are multi-agent, owner-funded, and time-consuming. Keep them separate
from M0 `Project` if that avoids breaking M0 tests.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct M2ProjectId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProjectLineId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum M2ProjectState {
    Forming,
    Waiting,
    Mature,
    Sold,
    Abandoned,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectLine {
    pub id: ProjectLineId,
    pub name: &'static str,
    pub input_goods: Vec<(GoodId, u32)>,
    pub required_labor: u32,
    pub period_len: u8,
    pub output_good: GoodId,
    pub output_qty: u32,
    pub salvage_bps: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct M2Project {
    pub id: M2ProjectId,
    pub owner: AgentId,
    pub line: ProjectLineId,
    pub state: M2ProjectState,
    pub started_at: Tick,
    pub maturity: Tick,
    pub labor_advanced: u32,
    pub input_goods_committed: Vec<(GoodId, u32)>,
    pub input_cost_basis: Gold,
    pub advanced_gold: Gold,
    pub expected_revenue: Gold,
    pub output_good: GoodId,
    pub output_qty: u32,
    pub salvage_bps: u16,
}
```

Built-in M2 project lines:

```text
DryFishShort:
  input_goods = []
  required_labor = 1
  period_len = 1
  output_good = FOOD
  output_qty = 2
  salvage_bps = 8000

BuildFishTrap:
  input_goods = []
  required_labor = 3
  period_len = 4
  output_good = FOOD
  output_qty = 9
  salvage_bps = 5000
```

The first M2 built-ins use labor-only lines to isolate time and wage advances
from input-cost bookkeeping. The type supports input goods now because M3/M4
will need richer chains.

Lifecycle:

1. `Forming`: owner is still buying labor.
2. When `labor_advanced >= required_labor`, transition to `Waiting`.
3. When `tick >= maturity`, transition to `Mature` and add output to owner's
   stock.
4. Owner sells output through existing M1 spot books.
5. Once all project output is sold or no longer tracked as project output, mark
   `Sold` and record realized P&L.
6. Owner may abandon `Forming` or `Waiting` projects if current present value of
   expected revenue falls below salvage value. Abandonment records
   `capital_labor_consumed`, `capital_goods_consumed`, and `capital_gold_loss`.

Project ownership rules:

- Only agents with `Role::Producer` or a new `Role::Capitalist` may start M2
  projects.
- M2 may add `Role::Capitalist`; keep old roles backward-compatible.
- A project owner must reserve/commit required input goods at start.
- A project owner must pay labor through labor trades; unpaid self-advanced
  labor is out of scope for M2 built-ins.

Project expected revenue:

- `expected_revenue = owner.expect[output_good].expected * output_qty`.
- If no belief exists for the output good, use `Gold(1)` as the conservative
  default already used by M1 belief helpers.
- Expected revenue is a forecast. Actual P&L uses realized sale receipts.

Project sale tracking:

M2 must be able to attribute sale proceeds to project output. Use one of:

1. A small per-agent queue of `ProjectOutputLot { project, good, qty_remaining,
   proceeds }`, consumed when the owner sells that good.
2. Or a project-output tag in `Stock`.

Prefer option 1 to avoid rewriting `Stock`.

## Society Tick Loop

Keep M0 `World` and M1 spot-market behavior intact. Extend `Society` for M2
scenarios.

M2 `step` order:

1. Apply scenario events.
2. Settle due debts.
3. Purge expired spot, labor, and loan orders; release reservations.
4. For each agent in `AgentId` order:
   - clear tick-local satisfaction;
   - consume `Now` wants;
   - run simple direct-production labor only when the scenario enables it.
5. Mature waiting projects whose `maturity <= tick`; create project output lots.
6. Recompute each agent's temporal satisfaction and `AgioSchedule`.
7. Project planning:
   - capitalists evaluate project lines;
   - start projects whose present value exceeds expected cost;
   - post hire bids for active forming projects.
8. Labor factor market:
   - workers post labor asks from `reservation_labor_ask`;
   - hire/work orders enter sequentially by `seq`;
   - fills transfer gold and advance projects.
9. Consumer/capital-good spot markets:
   - reuse M1 order generation and books;
   - project-output sale lots receive proceeds when owners sell project output.
10. Loan market:
   - build and clear measurement-only organic loan snapshot;
   - post actual lend/borrow orders from `AgioSchedule`;
   - fills transfer present gold and create debts.
11. Update expectations from this tick's spot, labor, and loan tapes.
12. Build `M2Record`.
13. Increment tick.

Boundary:

- Loans made in tick `t` fund spending in tick `t + 1`.
- Labor bought in tick `t` advances projects in tick `t`.
- Project output maturing in tick `t` can be sold in the same tick's spot market
  after maturity.
- Goods bought in a tick are still consumed no earlier than the next tick, as in
  M1.

## Order Generation

### Loan Lend Candidate

Post a lend order when:

- agent has free present gold after existing reservations;
- `AgioSchedule::min_future_due_for_lending(Gold(1), horizon)` returns `Some`;
- lending does not unprovide higher-ranked present wants.

M2 generated lend orders:

```text
present = Gold(1)
horizon in [1, 2, 4] for built-ins — but post at a horizon h ONLY where
  min_future_due_for_lending(1, h) is Some (the agent actually has an unprovided
  Good(GOLD) @ Later(h) want); skip horizons it cannot justify
future_limit = min future due from agio schedule
```

Loans match only at equal `present` AND `horizon` (per the order-book rules), so a
lender and borrower must align on a horizon for any trade — size the built-in
scales so at least one shared horizon carries both a lend and a borrow order.

### Loan Borrow Candidate

There are TWO borrow flavors; post a borrow order if EITHER holds. Do NOT gate all
borrowing on owning a project — `time-market-basic` is a pure consumption loan with
no projects and must still clear:

- Consumption borrowing: `AgioSchedule::max_future_due_for_borrowing(Gold(1), horizon)`
  returns `Some` because present gold provisions a currently unprovided
  present/near-term gold want (the borrower simply prefers present to future gold
  at this horizon), AND existing future payables leave enough ordinal capacity for
  the promise. Horizon comes from the borrower's future-gold-want horizon.
- Project-funding borrowing: additionally the agent has `Role::Capitalist` (or
  `Role::Producer`) and an active or startable project needing gold next tick;
  horizon = the project's `period_len` or remaining maturity, clamped to `[1, 4]`.

M2 generated borrow orders:

```text
present = Gold(1)
horizon = (consumption) the borrower's future-gold-want horizon, or
          (project)     the project period_len / remaining maturity, clamped [1, 4]
future_limit = max future due from agio schedule
```

### Labor Ask Candidate

Post a work ask when:

- worker has unreserved labor capacity;
- `reservation_labor_ask(1)` returns `Some(wage)`.

### Labor Hire Candidate

Post a hire bid when:

- capitalist has an active forming project;
- project needs one more labor unit;
- capitalist has free gold;
- project present-value calculation yields `max_wage >= Gold(1)`.

Limit:

```text
wage_limit = min(max_wage, free_gold_after_reserves)
```

## Scenarios

Keep M0 and M1 scenarios runnable. Add M2 built-ins.

Scenario sizing (REQUIRED — the M1 lesson). `time-market-basic` below is given
exact scales. `roundabout-capital` and `sound-money-100pct` are described by role,
not yet by exact `Want` lists. Before relying on them, give every agent an EXACT
scale (kind, horizon, qty, rank order), exact gold, and exact initial beliefs,
then RUN each scenario and TUNE the endowments until the stated behaviors actually
occur — do NOT weaken the assertions to match a thin run. (M1's price-discovery
cleared only 4 trades under its first sizing and had to be rebalanced to 7.)
Concretely:

- Size BOTH sides so the binding constraint is the one the scenario is about
  (loan demand, labor demand, food demand), not a saturated want-count or an
  exhausted budget. A lender stops lending once its future-gold wants are filled;
  a borrower/capitalist stops once its present-gold wants are filled; a worker
  stops once its leisure outranks the wage — leave head-room on each.
- Capitalists must carry explicit `Good(GOLD) @ Now` wants ranked above their
  repayment wants, so borrowing-to-fund is ordinally justified (there is no
  cardinal "investment appetite"). Workers need gold wants that outrank leisure at
  the wage the project can pay. Consumers need `FOOD @ Next` wants and enough gold
  to clear the matured output.
- The golden hash is recorded AFTER the scenario demonstrably exhibits the
  behavior, exactly as in M0/M1.

### `time-market-basic`

Purpose: prove present-for-future exchange and debt settlement with exact gold
conservation.

`periods = 8`, `seed = 20`. Both agents have `labor_capacity = 0`; no projects, no
spot or labor markets. Scales are listed rank-0 (most urgent) first; `GN` =
`Good(GOLD) @ Now`, `GL4` = `Good(GOLD) @ Later(4)`, each want `qty = 1`; `×k`
repeats a want at k adjacent ranks.

- agent 1 (saver): `gold = 5`; scale `GN×4, GL4×8`. Its 4 present-gold wants are
  provisioned (4 of its 5 grains); the 5th grain provisions only one of the eight
  future wants, leaving 7 future wants unprovided. Lending 1 present for a future
  receivable of ≥2 at horizon 4 provisions a NET-new future want (it gives up the
  one future want the lent grain covered and gains two from the receivable)
  without touching any `GN` want ⇒ `min_future_due_for_lending(1, 4) = 2`.
- agent 2 (borrower): `gold = 4`; scale `GN×6, GL4×3`. Only 4 of its 6 present
  wants are provisioned, so it strongly prefers present gold; borrowing 1 present
  provisions a 5th `GN` want. Its 3 future wants (all ranked below the target) cap
  the promise it can back ⇒ `max_future_due_for_borrowing(1, 4) = 3`.

A loan clears because borrower max (3) ≥ lender min (2); the realized `future_due`
is the resting order's `future_limit` (2 or 3, by `seq`), at `present = 1`,
`horizon = 4`.

Expected behavior:

- At least one loan trade clears; a debt is `Open` after it.
- The debt settles at its due tick (open + 4) by transferring existing gold from
  borrower to lender (the borrower holds 5 after borrowing and owes 2–3 — no
  default).
- Total gold remains 9 every tick.
- No spot trades, labor trades, projects, banks, or fiat are involved.

### `roundabout-capital`

Purpose: prove a patient saver-capitalist can self-fund labor advances into a
waiting project whose output later sells for realized gold, while separate
commodity-credit borrowing clears elsewhere in the same sound-money society.

`periods = 16`, `seed = 21`.

Agents:

- patient saver(s): hold gold, rank future gold high enough to lend.
- capitalist: patient saver-capitalist with `Role::Capitalist`; holds enough
  saved gold to self-fund `BuildFishTrap` and must not borrow to fund it.
- separate borrower: non-capitalist, cash-poor relative to present-gold wants,
  borrows commodity credit and settles later without default.
- workers: have labor capacity and gold wants that can outrank leisure at
  market wages.
- consumers: hold gold and rank `FOOD @ Next` high enough to buy output.

Expected behavior:

- Commodity-credit loan trades clear between patient savers and the separate
  non-capitalist borrower.
- Labor trades advance a `BuildFishTrap`.
- The project transitions `Forming -> Waiting -> Mature`.
- Mature output sells through the existing spot food book.
- Realized project P&L is recorded from actual sale proceeds and wage advances.
- Structure length is positive while the project is live.

Genuine borrow-to-fund-a-valued-project entrepreneurship is deferred to a future
bundle-appraisal milestone; M2 keeps scalar `present_value` lending-only.

### `sound-money-100pct`

Purpose: M2 sound-money control. This is the control case M3 will compare
against when bank/fiat credit is introduced.

`periods = 32`, `seed = 22`.

Use the same roles as `roundabout-capital`, scaled enough to produce several
loan, labor, and spot trades.

Expected behavior:

- All credit is commodity credit: every loan transfers existing gold from a
  saver to a borrower.
- Total gold is conserved exactly every tick.
- Natural-rate proxy and actual market loan rate have no sustained positive
  gap. Define sustained as `gap_bps > 0` for 3 consecutive ticks with loan
  trades or proxy trades.
- No `Bust` phase is emitted.
- No capital consumption from a credit cycle occurs. Ordinary abandonment stress
  tests may exist elsewhere, but this scenario should not abandon projects.
- A deterministic golden hash pins the integer record/tape series.

## Records and Reporting

Add M2 record fields without breaking M0/M1 output.

Recommended:

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct M2Record {
    pub tick: u64,
    pub total_gold: Gold,
    pub spot_trades: u32,
    pub labor_trades: u32,
    pub loan_trades: u32,
    pub debts_open: u32,
    pub debts_settled: u32,
    pub debts_defaulted: u32,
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
```

If extending `MarketRecord` is simpler, preserve all existing M1 fields and
tests. The CLI may render a distinct M2 table for M2 scenarios.

Structure length:

- Derived from live `Forming` and `Waiting` projects.
- Recommended integer metric:

```text
structure_length_ticks_x100 =
  weighted_average(remaining_ticks_to_maturity, by advanced_gold + labor_advanced)
  * 100
```

- If no live project has weight, record `0`.
- Do not store structure length on `Society` or `Project`.

Tape output:

Keep M1 `--tape` (a valueless boolean) working unchanged — the regression DoD runs
`market-price-discovery --tape`, so `--tape` must NOT become a value-taking flag
(that would break it). For M2 scenarios add SEPARATE boolean flags:

```text
--loan-tape    # tick,lender,borrower,present,future_due,horizon,debt
--labor-tape   # tick,employer,worker,wage,qty,project
--spot-tape    # M2 spot trades (same columns as the M1 tape)
```

(A multi-value `--tape loans|labor|spot|all` is acceptable only if `--tape` with
no value still behaves exactly as M1; the separate flags are simpler and cannot
regress M1, so prefer them.)

Loan tape CSV:

```text
tick,lender,borrower,present,future_due,horizon,debt
```

Labor tape CSV:

```text
tick,employer,worker,wage,qty,project
```

## Invariants and Tests

Create `praxsim-core/tests/m2_time_market.rs`.

### Unit Tests

Add module-local tests:

- `agio_lending_quote_respects_scale`
- `agio_borrowing_quote_respects_scale`
- `receivable_provisions_only_due_future_gold`
- `payable_reduces_future_borrowing_capacity`
- `loan_book_matches_at_resting_future_due`
- `loan_book_rejects_self_loans`
- `loan_expiry_releases_present_gold_reserve`
- `debt_settlement_transfers_existing_gold`
- `debt_default_conserves_gold`
- `labor_ask_respects_leisure_rank`
- `labor_book_matches_at_resting_wage`
- `labor_trade_advances_project_once`
- `project_matures_only_after_period_len`
- `project_output_sale_records_realized_revenue`
- `structure_length_is_derived_from_projects`

### Integration Tests

1. `time_market_basic_clears_and_settles`
   - Run `time-market-basic`.
   - Assert at least one loan trade.
   - Assert at least one debt settled.
   - Assert total gold constant each tick.

2. `commodity_credit_transfers_existing_gold_only`
   - For every loan trade, assert lender gold decreases by `present` and borrower
     gold increases by `present` at origination, modulo other same-tick trades.
   - Assert no source module creates gold during origination.

3. `roundabout_capital_forms_matures_and_sells`
   - Run `roundabout-capital`.
   - Assert labor trades > 0.
   - Assert at least one project reaches `Sold`.
   - Assert project revenue > 0.

4. `labor_supply_is_not_forced`
   - Construct a worker whose leisure outranks any wage-provisioned gold want.
   - Assert no labor ask posts and no labor trade fills.

5. `project_bids_do_not_read_metrics`
   - Static/purism test: decision modules must not import `metrics`.
   - Use `rg` from the test or keep as documented check if invoking `rg` from
     Rust is undesirable.

6. `sound_money_has_no_sustained_positive_gap`
   - Run `sound-money-100pct`.
   - Assert no `rate_gap_bps > 0` streak of 3 consecutive active loan/proxy ticks.

7. `sound_money_has_no_credit_cycle_bust`
   - Run `sound-money-100pct`.
   - Assert abandoned projects == 0.
   - Assert capital consumed == 0.
   - Assert no `Bust` phase if phase labels are implemented.

8. `m2_runs_are_deterministic`
   - Run `sound-money-100pct` twice.
   - Assert records and all tapes equal.

9. `golden_m2_sound_money_series_is_stable`
   - Hash integer record fields and tape fields with FNV-1a.
   - Store expected hash after the first correct implementation.

## Purism Checks

These should pass from `~/p/praxsim`:

```bash
! rg "sigmoid|bisect|saving_fraction|investment_fraction|equation" praxsim-core/src
! rg "HashMap" praxsim-core/src
! rg "Bank|Fiat|ClaimsLedger|BaseLedger|fiduciary|reserve_ratio|Cantillon|Issuer" praxsim-core/src
```

Allowed in M2:

- `Loan`, `DebtContract`, `AgioSchedule`, `NaturalRateEstimator`, `interest`,
  `rate`, and `agio`, because this milestone implements real time-market
  exchange.

Forbidden in decision modules:

```bash
! rg "metrics::|natural_rate|market_rate|rate_gap|structure_length" praxsim-core/src/agent.rs praxsim-core/src/capital.rs praxsim-core/src/factor.rs praxsim-core/src/timemarket.rs
```

If the final check is too broad because report-only helper names live in one of
those files, move the helpers into `metrics.rs` or `report.rs`.

## CLI Acceptance Commands

These must work:

```bash
cd ~/p/praxsim
cargo run -p praxsim -- scenarios
cargo run -p praxsim -- run time-market-basic -f table
cargo run -p praxsim -- run roundabout-capital -f table
cargo run -p praxsim -- run sound-money-100pct -f table
cargo run -p praxsim -- run sound-money-100pct -f csv
cargo run -p praxsim -- run sound-money-100pct --loan-tape
cargo run -p praxsim -- run sound-money-100pct --labor-tape
cargo run -p praxsim -- run market-price-discovery --tape
```

M0 and M1 must still pass unchanged:

```bash
cargo run -p praxsim -- run crusoe-capital -f table
cargo run -p praxsim -- run market-barterish-gold -f table
cargo run -p praxsim -- run market-no-mutual-benefit -f csv
```

## Implementation Order

1. Fix or document the M1 `market-barterish-gold` seller scale drift.
2. Add M2 scenario names and dispatch scaffolding without behavior.
3. Add `DebtContract` and debt settlement helpers with unit tests.
4. Add `agio.rs` and temporal provisioning helpers.
5. Implement `LoanOrderBook`, loan reservations, loan matching, loan tapes.
6. Add `time-market-basic` and make it pass.
7. Add `capital.rs` project lines, owned projects, maturity, output lots.
8. Add `factor.rs` labor orders, reservations, matching, and wage transfer.
9. Integrate project planning and labor clearing into `Society`.
10. Attribute project output sale proceeds through spot trades.
11. Add `metrics.rs` and M2 record/report fields.
12. Add `roundabout-capital`.
13. Add `sound-money-100pct`, sound-money invariants, and golden hash.
14. Add CLI tape options.
15. Run all M0, M1, and M2 gates.

## Definition of Done

M2 is complete when all of these pass:

```bash
cd ~/p/praxsim
cargo fmt --check
cargo build
cargo test
cargo clippy -- -D warnings
cargo run -p praxsim -- run time-market-basic -f table
cargo run -p praxsim -- run roundabout-capital -f table
cargo run -p praxsim -- run sound-money-100pct -f table
cargo run -p praxsim -- run sound-money-100pct --loan-tape
cargo run -p praxsim -- run sound-money-100pct --labor-tape
! rg "sigmoid|bisect|saving_fraction|investment_fraction|equation" praxsim-core/src
! rg "HashMap" praxsim-core/src
! rg "Bank|Fiat|ClaimsLedger|BaseLedger|fiduciary|reserve_ratio|Cantillon|Issuer" praxsim-core/src
```

M0 and M1 regression gates must still pass:

```bash
cargo run -p praxsim -- run crusoe-survival
cargo run -p praxsim -- run crusoe-capital -f table
cargo run -p praxsim -- run crusoe-abandon -f csv
cargo run -p praxsim -- run market-barterish-gold -f table
cargo run -p praxsim -- run market-price-discovery --tape
cargo run -p praxsim -- run market-no-mutual-benefit -f csv
```

## Handoff Notes for the Agent

- Keep the first M2 implementation small. A labor-only project line is enough to
  prove roundaboutness, wage advances, maturity, product sale, and repayment.
- Do not implement bank balance sheets early. M2's job is the clean sound-money
  baseline.
- Treat loan contracts as credit assets, not money. They cannot be spent.
- Use integer brute-force rank-walks for agio quotes. The tiny built-ins are
  intentionally sized so auditability beats cleverness.
- If project planning feels tempted to read `natural_rate_proxy`, stop and move
  that value into `metrics.rs` only.
- Every realized rate must be explainable by:
  - lender's ordinal minimum future due;
  - borrower's ordinal maximum future due;
  - loan-book priority;
  - resting-order future-due rule.
- Every wage must be explainable by:
  - worker's leisure-vs-gold reservation ask;
  - capitalist's project-bounded reservation bid;
  - labor-book priority;
  - resting-order wage rule.
- M3 will intentionally break the sound-money baseline by adding circulation
  credit. Do not smuggle any of that into M2.
