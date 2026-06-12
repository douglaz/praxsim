# Spec: `praxsim` — a praxeology-consistent agent-based society simulator (Rust CLI)

## Context

The goal is a Rust CLI that simulates a whole society **from the bottom up**, consistent with
Austrian praxeology as set out in Rothbard's *Man, Economy, and State* (the wiki at
`~/p/galtland-wiki-index`, topic `austrian-economics`, plus the `praxeology`,
`austrian-business-cycle-theory`, `credit-expansion-dynamics`,
`monetary-aggregates-and-credit-expansion`, `hard-money`,
`mises-on-capital-consumption`, and Salerno's True Money Supply reference).

We start from the **Crusoe model** (one acting man, labor + nature → capital → consumer goods;
MES Ch.1 §9), let it **grow** into a society of many acting men with division of labor, money,
capital, and a time market, and then run the headline experiment: **the end of the gold standard
— fiat money issuance and what it does to the economy** (the Austrian boom→bust→capital-consumption
chain, plus the Cantillon redistribution).

A prior project, `~/projects/galtsim`, already models this causal chain but **aggregately**
(formula-driven: it solves `saving_fraction(r) = investment_fraction(r)` by bisection and imputes a
price level from the equation of exchange). The user explicitly does **not** want that as the
template. `praxsim` is the photographic negative: every price and the interest rate are **realized
from actual trades between individual agents**, never computed by an aggregate response function.
galtsim is reused only for its dependency-free scaffolding (RNG, TOML-subset parser, sparkline
renderers, CLI skeleton, invariant-test style) — never its economics.

### Decisions locked with the user
- **Markets: fully emergent / purist.** No aggregate equations anywhere. Agents post bids/asks to
  per-good order books; prices are realized trades; interest is the realized agio of present-for-future
  goods. Design explicitly *against* galtsim's `saving_fraction(r)` / `investment_fraction(r)` / `bisect`.
- **Growth path: Crusoe first, society second.** M0 is an autarky harness for action, labor/leisure,
  saving, capital formation, and capital conversion. M1 deliberately designates **gold** as the money
  good so a small market society can be tested without first solving money emergence.
- **Money: phased.** M1 gold is a chosen commodity-money role, not a claim that money has already
  emerged Mengerianly. The gold→fiat transition is a scenario event. v2 retrofits endogenous
  **Mengerian** money emergence behind a `MoneyRegime` trait so it can slot in without rewrites.
- **Success: phased.** **M0** = Crusoe/autarky kernel. **M1** = designated-gold market society.
  **M2** = time market and capital structure. **M2.5** = ordinal project-bundle appraisal under
  sound commodity money. **M3** = banking, fiat, ABCT, and invariant tests.
  **M4** = quantitative instrument (Gini/Lorenz, sectoral prices, unemployment proxy, parameter sweeps,
  rich export).

---

## Core design principle: ordinal scales primary, money calculation derived

This is the crux that keeps the whole model coherent and praxeologically honest.

- **Value is ordinal.** Each agent holds a **value scale**: a strictly-ranked list of *wants*, each
  being one end served by one marginal unit of a means at a given time-horizon (Now / Later). The
  *n*-th unit of a good serves the highest-ranked still-unsatisfied want it can serve — that **is** the
  law of diminishing marginal utility, with no utility number ever summed. **Time preference is
  structural**: a present-oriented man simply ranks "bread now" above "bread later." There is no `θ`
  parameter and no cardinal utility field anywhere in household logic.
- **Money prices are the bridge.** An agent's gold-denominated reservation bid/ask is found by an
  **ordinal rank-walk against its own gold-wants** (gold is on the scale too, because gold buys future
  wants). The realized market price emerges between the marginal pairs. This is the *only* bridge from
  ordinal value to money, and it is the same machinery for households and entrepreneurs.
- **Entrepreneurial calculation in money is correct, not a cheat.** Rothbard's capitalist *calculates
  in money*: he compares present gold outlay to expected future gold revenue and requires a premium
  (the agio). An entrepreneur evaluating a roundabout project uses a per-agent `AgioSchedule`: a
  reservation-quote surface derived by ordinal rank-walks between present-money wants and future-money
  wants at specific horizons and quantities. There is no scalar free knob. Reports may render an
  implied per-tick rate for one quoted horizon/quantity or one realized trade, but decisions consume
  reservation quotes such as `present_value(future_gold, horizon, qty)`.
- **The economy-wide interest rate is measured, never set.** It is the realized spread in intertemporal
  exchanges: completed project spreads, cleared present-for-future loan trades, and factor/product
  spreads (§ Time market). `AgioSchedule` only influences *individual* reservation prices; aggregate
  rates and the `natural_rate_proxy` are emergent statistics in read-only metrics.

Hard prohibitions (enforced by code review + module boundaries):
- No `fn(r) -> quantity` response functions; no `sigmoid`/`bisect`-to-clear; no equation-of-exchange
  price level fed back into decisions; no stored "structure of production" vector you can assign.
- Any aggregate (CPI, structure length, Gini, realized interest, `natural_rate_proxy`) lives in a
  **read-only `report`/`metrics` module** that the decision and market-clearing modules **may not
  import** — so a decision can never depend on a precomputed aggregate. The compiler enforces purism.

---

## Workspace & module layout

Two-crate split (mirrors `~/p/cyberkrill`: `*-core` holds all logic + tests, thin `*` binary holds
arg-parsing/output). Proposed at `~/p/praxsim/` (name adjustable):

```
praxsim/
  Cargo.toml                 # [workspace] resolver = "2"
  README.md
  praxsim-core/              # all simulation logic + tests (pure std)
    Cargo.toml               # serde only behind optional feature "export-serde" (M4)
    src/
      lib.rs                 # pub mod re-exports + GLOSSARY (printed by `explain`)
      rng.rs                 # xorshift64* — ported verbatim from galtsim src/num.rs
      good.rs                # GoodId, Horizon, Gold (fixed-point money), FactorKind, GOLD const
      agent.rs               # Agent, Want (ordinal scale), reservation_bid/ask, decide(), AgioSchedule derivation
      market.rs              # Order, OrderBook (BTreeMap ladders), CDA matching, Trade, TTL/expiry
      expect.rs              # PriceBelief — adaptive EMA expectations (NOT rational)
      project.rs             # Project, ProjectState, Convertibility, FactorDraw, advance/abandon
      timemarket.rs          # factor + loan auctions; realized agio; NaturalRateEstimator inputs
      money.rs               # MoneyRegime trait + DesignatedMoney (v1 gold); MarketView/TimeMarketView ifaces
      ledger.rs              # BaseLedger + ClaimsLedger; TMS snapshots; exact conservation checks
      bank.rs                # Bank: reserves/deposits/time-deposits/loans; demand claims; commodity vs circulation credit
      issuer.rs              # State/Issuer: Regime ladder (SoundGold→Fractional→Suspended→Fiat); fiat issuance
      cantillon.rs           # routes new money to NAMED first-receiver agents (real flow, not a price lag)
      sim.rs                 # the per-period engine (tick loop); owns the world; emits Record
      record.rs              # Record (per-period observable snapshot) + Phase (measured, never set)
      scenario.rs            # Scenario struct + TOML-subset parser + builtins (ported from galtsim)
      report.rs              # sparkline/triangle/phase-timeline/csv/json renderers (ported from galtsim)
      metrics.rs             # (M4) Gini/Lorenz, sectoral price dispersion, unemployment proxy
      sweep.rs               # (M4) deterministic parameter-sweep driver
    tests/
      invariants.rs          # the cross-cutting invariant suite (the M3 definition-of-done)
  praxsim/                   # thin CLI binary `prax`
    Cargo.toml
    src/main.rs              # run/scenarios/explain/help (+ M4: sweep/metrics); flag parsing; output dispatch
  scenarios/                 # authored .toml mirroring the builtins
```

**Dependencies.** `praxsim-core` is **pure `std`** for the kernel, RNG, parser, and hand-rolled
CSV/JSON (galtsim's stance — builds offline, fully deterministic, no hidden hashmap order). `serde` +
`serde_json` only behind a non-default `export-serde` feature for M4 rich export. No `clap` in v1
(hand-rolled `take()` dispatch over 4 subcommands). No external RNG crate (xorshift64* is integer-only
and cross-platform reproducible).

**Determinism strategy (load-bearing).**
1. **Integer money.** `Gold(u64)` fixed-point (smallest unit = a "grain"; e.g. 1 oz = 1000 grains).
   All balances and the conservation invariant are *exact*. Prices/rates are realized `f64` ratios but
   **money stocks are never floats** (the sharpest departure from galtsim's all-`f64` money).
2. **No `HashMap` in logic.** Agents/orders live in `Vec`s indexed by `AgentId(u32)`; maps are `BTreeMap`.
   Order books are price-then-`seq` ordered `BTreeMap` ladders.
3. **One seed → one `Rng`**, threaded explicitly, consumed in fixed order during world generation only
   (not in the hot loop). Agent activation is always `agent.id` order; a global monotonic `seq` orders
   order arrival; all ties broken deterministically.
4. **Golden test.** A fixed scenario+seed hashes its `Record` series to a stored value (regression guard).
   Hash only integer fields (or floats rounded to fixed decimals): realized rates/agios use `powf`, whose
   last bits vary across libm builds, so a raw f64 hash would be falsely fragile. (M0 Records are all
   integer and hash directly.)

---

## Core data model

### The acting man and the ordinal value scale (`agent.rs`, `good.rs`)

```rust
pub struct GoodId(pub u16);            pub const GOLD: GoodId = GoodId(0); // money/numeraire (v1)
pub enum Horizon { Now, Next, Later(u8) }
pub struct Gold(pub u64);              // integer fixed-point money quantity (grains)

pub enum MoneyBalance {
    Specie(Gold),
    DemandClaim { bank: BankId, amount: Gold },
    Fiat(Gold),
}

pub struct AgioQuote { pub present: Gold, pub future: Gold, pub horizon: Horizon }
pub struct AgioSchedule { /* derived from ordinal scale; no primitive utility or scalar rate */ }

/// One end on the value scale: the want one marginal unit of `kind@horizon` serves.
/// Lower index in the scale Vec == more urgent. NO cardinal magnitude — only list position.
/// Leisure is a first-class want (so labor supply is emergent), per the M0 kernel's WantKind.
pub enum WantKind { Good(GoodId), Leisure }
pub struct Want { pub kind: WantKind, pub horizon: Horizon, pub need_qty: u32, pub satisfied: bool }

pub struct Agent {
    pub id: AgentId,
    pub scale: Vec<Want>,        // strict descending urgency; diminishing-MU baked in by listing each unit
    pub stock: Vec<u32>,         // physical goods held per GoodId; money balances are separate
    pub money: Vec<MoneyBalance>,// spendable specie/claims/fiat; all ultimately ledger-accounted
    pub income: Vec<u32>,        // flow endowment produced each tick (incl. labor-hours)
    pub expect: Vec<PriceBelief>,// per-good adaptive price expectation
    pub roles: Roles,           // may be worker / landowner / capitalist simultaneously
    pub agio: AgioSchedule,      // derived present-vs-future money quote surface; not a knob
}
```

Reservation prices are derived by an integer **rank-walk** (no utility math): the reservation bid for a
unit of X is the largest gold spend `p` such that the X-want gained is still ranked above the lowest
gold-want surrendered at spend `p`. Symmetric for asks. Leisure is a `Want` like any other, so **labor
supply is emergent** (an agent works only when the gold-want gained outranks the leisure-want given up)
— there is no labor-supply elasticity formula.

`AgioSchedule` is a cached set of ordinally derived reservation quotes, not cardinal utility. A project
or loan decision asks questions like `present_value(future_gold, horizon, qty)` or
`acceptable_future_claim(present_gold, horizon)`. Compact rate displays are derived after the fact from
one quote or one realized trade.

### Per-good market: continuous double auction (`market.rs`)

```rust
pub struct Order { pub agent: AgentId, pub side: Side, pub good: GoodId,
                   pub limit: Gold, pub qty: u32, pub seq: u64, pub expires_tick: u64 }
pub struct OrderBook {       // one per non-money good; gold is the unit of account
    pub bids: BTreeMap<(Reverse<Gold>, u64), Order>,   // best (highest) price, then time priority
    pub asks: BTreeMap<(Gold, u64), Order>,            // best (lowest) price, then time priority
    pub tape: Vec<Trade>,                               // realized trades this tick (price discovery + reporting)
}
pub struct Trade { pub good: GoodId, pub buyer: AgentId, pub seller: AgentId, pub price: Gold, pub qty: u32 }
```

Matching is price-then-`seq` priority. **Realized price = the resting (passive) order's limit** (the one
fact both parties consented to; the aggressor's surplus is its gain from trade, never observed). Orders
are GTC-with-TTL (rest 3–5 ticks → liquidity depth → convergence); agents cancel-and-repost when their
reservation moves. Guards: skip self-trades (`buyer==seller`), reserve gold per outstanding bid (no
insolvent fills), purge expired orders at tick start.

### Expectations (`expect.rs`) — adaptive, not rational

```rust
pub struct PriceBelief { pub expected: Gold, pub step: Gold, pub last_seen: u64 }
```

Per-agent EMA toward realized prices (integer math), with a **per-tick `step` clamp**. Expectations shade
only *order placement* (`bid = min(reservation, expected+step)`, `ask = max(reservation, expected-step)`);
they can never push an agent to trade against its own value scale. That single invariant — placement
shaded by expectations, but hard-bounded by the ordinal reservation — is what makes a purist CDA
*converge* toward the marginal-pair zone instead of running away or descending into noise.

### Capital & the structure of production (`project.rs`)

**There is no stage vector.** The structure of production **is** the live set of `Project`s; "stages" and
"structure length" are *derived statistics* (`fn(&[Project]) -> _`), never stored or assigned.

```rust
pub struct Project {
    pub id: ProjectId, pub owner: AgentId, pub line: GoodId,
    pub started_at: Tick, pub period_len: u32, pub maturity: Tick,   // roundaboutness = waiting time
    pub input_plan: Vec<FactorDraw>,    // labor/land needed each tick of life (long plan = higher-order)
    pub advanced_gold: Gold,            // present goods the capitalist has advanced (cost basis)
    pub embodied: f64,                  // physical good-in-process accumulated
    pub expected_yield: f64, pub expected_unit_price: f64,  // entrepreneur's forecast at start
    pub convertibility: Convertibility, // salvage fraction + redeployable lines (drives malinvestment loss)
    pub depreciation_per_tick: f64,
    pub state: ProjectState,            // Forming | Mature | Sold | Abandoned
}
```

An entrepreneur **starts/continues/abandons** by comparing present gold forgone to the present value of
expected future product through *his own* `agio.present_value(...)` quotes and agent-specific forecast
confidence — reading **realized** factor/product prices, never a global `r`. He abandons a project when
finishing it is worth less than salvaging it now; the non-convertible remainder written off **is capital
consumed**. No threshold constant — the cutoff is endogenous in current prices and the agent's own
reservation schedule.

### Money / banking / fiat (`money.rs`, `ledger.rs`, `bank.rs`, `issuer.rs`, `cantillon.rs`)

```rust
pub trait MoneyRegime {                 // v1 designates gold; v2 = MengerianEmergence slots in here
    fn money_good(&self) -> Option<GoodId>;
    fn saleability(&self, g: GoodId) -> f64;     // v1: 1.0 for gold, 0 else; v2: from realized acceptance
    fn observe(&mut self, m: &dyn MarketView);   // v1 no-op
}

pub struct BaseLedger {
    commodity_base: Gold,       // physical gold stock controlled by agents, banks, issuers, mines
    fiat_base: Gold,            // unbacked base units issued under Fiat/Suspended regimes
}

pub struct ClaimsLedger {
    demand_claims: Gold,        // notes/deposits spendable on demand by non-bank holders
    fiduciary: Gold,            // demand claims not backed by reserves; circulation credit
    time_deposits: Gold,        // credit claims, excluded unless demand-redeemable by scenario rule
}

pub struct MoneyStock {
    public_specie: Gold,        // specie held by agents, not bank reserves
    public_fiat: Gold,          // fiat held by agents
    demand_claims: Gold,        // spendable bank notes/deposits held outside banks
    bank_reserves: Gold,        // reported for backing, excluded from TMS while backing claims
}

pub struct Bank {                       // reserve_ratio = 1.0 => 100% reserve => CANNOT create fiduciary media
    reserves: Gold, deposits: Gold, time_deposits: Gold, loans_outstanding: Gold,
    fiduciary_issued: Gold, reserve_ratio: f64, convertible: bool,
}
// originate(from_savings, from_fiat): only `from_fiat` calls ClaimsLedger::issue_fiduciary — the clean
//   encoding of commodity-credit (cycle-neutral) vs circulation-credit (the cycle engine).
// repay(): retires the fiduciary portion (TMS contracts on the bust side).

pub enum Regime { SoundGold, FractionalConvertible, SuspendedConvertibility, Fiat } // the gold→fiat ladder
```

Physical conservation and spendable money are different assertions. Commodity base conservation checks
`public_specie + bank_reserves + issuer_vault + mined_unissued == commodity_base`. The TMS snapshot follows
Rothbard/Salerno-style money proper: public specie + public fiat + demand claims held by non-bank agents;
bank reserves are backing assets, not extra spendable public money. Time deposits are credit instruments
and stay outside TMS unless a scenario explicitly makes them demand-redeemable.

**Source of truth.** `BaseLedger` and `ClaimsLedger` are the only authoritative mutable money state;
`MoneyStock` is a derived per-tick snapshot built from them for reporting (never written back).
`ClaimsLedger.fiduciary` is the unbacked portion of `demand_claims` (the part exceeding bank reserves),
kept as its own counter so issuance/retirement is explicit — assert `fiduciary <= demand_claims` every
tick to catch double-counting.

The **Cantillon router** credits newly created money or claims to **specific named first-receiver agents**
(borrowers in a sector, named state contractors, or a per-capita helicopter control) and tags their
`receipt_period`. Those agents then bid into the *same order books*, so the price increases fall first on
the goods they buy — **the Cantillon redistribution emerges from realized trades and is measurable as a
real-wealth delta**, not coded as a price-index lag.

---

## The period (tick) loop (`sim.rs`)

Fixed phase order; all agent loops iterate in `agent.id` order; one global `seq` orders arrivals.

```
tick(t):
  A. apply scenario events  → flip Regime / reserve ratio; compute net-new money this period
  B. route BASE/FISCAL money → CantillonRouter credits NAMED helicopter/contractor recipients (real flow),
                                tags receipt_period. Circulation credit is NOT routed here — it is
                                originated inside the loan market (H), where the borrowers ARE the first receivers.
  C. endowment/production    → add income to stock; perish/depreciate Forming projects
  D. expire stale orders; recompute scale satisfaction (diminishing-MU walk); recompute each AgioSchedule
  E. project planning        → capitalists post factor bids from own agio + realized/expected prices
  F. factor market           → labor/land/capital-good bids fill; projects start/advance/abandon from fills and salvage
  G. consumer-good markets    → matured products + consumer demand clear on the CDA; spot prices realized
  H. loan market             → freeze the in-tick natural_rate_proxy snapshot FIRST; then originate
                                fiduciary/fiat credit AS loans to borrowers (the Cantillon first receivers)
                                and clear: present gold ↔ future-gold IOUs; realized loan rate read off cleared loans
  I. update expectations from this tick's realized tape
  J. MEASURE (read-only)     → emergent pure rate (weighted realized agio), natural_rate_proxy, market-rate gap, TMS, structure
                                length, malinvestment, capital consumed, Cantillon early/late real wealth → Record
```

Note phases E–H are all just order-book/auction clearing; the engine **reads** realized rates and prices,
it never solves for them. `Phase` (Coordinated/Boom/Peak/Bust/Recovery) is *detected* from measured
quantities for display — it is not a state the engine sets.

### Natural-rate proxy (`timemarket.rs`, `metrics.rs`)

The simulator needs a measurable benchmark for ABCT without smuggling in a global rate setter.
Two benchmarks, with different fidelity:

1. **In-tick proxy (cheap live indicator).** At the top of the loan-market phase (tick step H),
   *before* any bank- or fiat-created credit orders enter, build an organic time-market snapshot from
   agents' current `AgioSchedule`s and existing commodity-credit offers, and clear it as a
   measurement-only book; its intersection is `natural_rate_proxy`. CAVEAT: agents' schedules already
   embed the cumulative effect of prior injections (past Cantillon receipts have shifted their balances
   and ranks), so this proxy *drifts with the distortion* and will understate the gap exactly when
   issuance has been running for a while. Use it for live display, not as the authoritative ABCT signal.
2. **Market rate:** after all actual orders — including bank-created circulation credit or fiat-routed
   credit — the realized present-for-future trades produce `market_rate`.
3. **Gap:** `gap = natural_rate_proxy - market_rate`. A positive sustained gap is the live ABCT warning.
4. **Shadow counterfactual (authoritative).** Replay the same seed/events with fiduciary and fiat credit
   disabled; the rate that clears voluntary saving in that clean run is the true natural rate. The
   invariant tests that turn on a rate gap (sound-money control, fiduciary-opens-a-gap,
   suspension-widens-the-gap) assert against THIS counterfactual, not the contaminated in-tick proxy;
   the proxy is in turn validated by checking it tracks the counterfactual in sound-money runs.

Decision modules cannot import `NaturalRateEstimator` or read either benchmark; both are metrics-only.

---

## How each Austrian mechanism emerges (not formula-driven)

- **Pure rate of interest** = measurement of *realized* per-tick agios on completed projects
  (`(sale_gold/advanced_gold)^(1/period_len) − 1`) and cleared present-for-future loan trades.
  `natural_rate_proxy` is a separate organic time-market measurement taken before fiduciary/fiat credit
  enters the tick. Arbitrage (entrepreneurs entering high-spread buckets, bidding up their factors,
  bidding down their products) compresses cross-sectional agio dispersion toward a common rate — the ERE
  is the *reference*, never reached.
- **Structure of production** grows from a Crusoe-like start: with no price history, only short projects
  are evaluable; as they complete and post realized prices, longer projects become evaluable and new
  saving lengthens the structure. Length stays multi-modal because heterogeneous agio schedules put
  patient men at the long end and impatient men at the short end — no imposed stage weights.
- **Credit expansion → boom.** A `set_reserve_ratio`/`fiduciary_expansion` event lets banks create
  circulation credit and offer present-money loans below the organic proxy. Early-receiver capitalists bid
  up factors and the realized loan/factor spread is pushed below `natural_rate_proxy` (a measured **gap**).
  Longer projects now pencil out; many men independently start them → the *measured* structure lengthens.
- **Bust → capital consumption.** A `stop` event halts net issuance; loans roll off or are called
  (fiduciary retires, spendable claims contract); market rates reassert toward the organic proxy; the
  *correlated* forecast error is revealed; entrepreneurs abandon the long projects; non-convertible
  embodied capital is **consumed**; measured structure shortens. The bust is a *cluster of
  individually-rational abandonments*, not a global trigger.
- **Cantillon effect** is a real money/claim flow to named agents who spend into the books first (above).
- **Economic calculation degrades under fiat**: the dispersion between agents' expected and realized
  project P&L (and the volume of investments that turn unprofitable when market rates reassert toward the
  organic proxy) is strictly larger in fiat runs than in the sound-money control.
- **Fiat base vs fiat credit.** Base printing alone does not mechanically create the ABCT bust. A fiscal
  or helicopter injection isolates Cantillon redistribution. The boom/bust channel appears when fiat or
  unbacked claims enter through loan/factor markets and push `market_rate` below `natural_rate_proxy`.
- **Hard vs soft money**: gold has near-zero mining flow (high stock-to-flow); fiat prints base costlessly
  (≈∞ flow) → larger spendable-money growth variance and larger basket-specific relative-price dispersion.

---

## The gold→fiat experiment, scenarios & CLI

The headline experiment is a **regime ladder**, runnable as separate scenarios or as events that flip the
regime mid-timeline:

1. `sound-money-100pct` — `SoundGold`, `reserve_ratio = 1.0`. **Control**: realized market rate ≈
   `natural_rate_proxy`, zero fiduciary, no boom/bust.
2. `fractional-reserve` — event drops `reserve_ratio` (→ `FractionalConvertible`): fiduciary appears, gap
   opens, boom begins; redemption still leashes issuance.
3. `suspension-of-convertibility` — event → `SuspendedConvertibility`: redemption leash cut → wider gap.
4. `fiat-credit-expansion` — event → `Fiat`: issuer/banks create unbacked spendable money routed to
   borrowers or bank reserves that enable circulation credit; held until a `stop` → rates reassert toward
   the proxy → bust → capital consumed.
5. `fiat-fiscal-cantillon` — event → `Fiat`: issuer prints to contractors or helicopter recipients with
   **no** loan-market suppression, isolating redistribution from the cycle channel.
6. `cantillon-isolation` — a single narrow injection with **no** rate suppression and no repeated issuance,
   useful as the minimal redistribution test.

**Scenario format** — galtsim's TOML-subset parser, verbatim in structure (comment-strip, `key=value`,
repeated `[[event]]`, **unknown-key-is-an-error**), with a money-aware key set:
`population, seed, periods, gold_stock, endowment_mean, endowment_sd, money_good, reserve_ratio,
convertible, regime, mining_per_period`, and event modes
`set_regime | set_reserve_ratio | fiduciary_expansion | fiat_print | bank_quote_spread | stop` plus a
`recipients = "sector:capital_goods" | "agents:3,7,42" | "helicopter"` Cantillon entry-point. `bank_quote_spread`
is a bank limit-price policy relative to its own funding/reserve conditions, not a global market-rate
setter; it exists for stress scenarios and still clears only through actual loan orders.

**CLI** `prax` (mirrors galtsim's `galt`): `run <scenario> [-p N][-s SEED][-f table|csv|json][-o FILE]`,
`scenarios`, `explain`, `help`. M4 adds `sweep <scenario> --vary k=v1,v2,...` and `metrics <scenario>`.
Output reuses galtsim's three formats (sparklines + Hayekian-triangle snapshots + phase timeline for
`table`); a `--tape` mode dumps every `Trade` and a `--scale AGENTID` mode dumps one agent's value scale
and its reservation prices, so **every printed price is auditable back to a real bilateral trade and every
order back to an ordinal rank**.

---

## Invariant test suite (`tests/invariants.rs`) — the M3 definition of done

Philosophy: **assert the direction and the causal chain, never the magnitude** — signs, monotone
relations, presence/absence of phases. The one exception is **exact integer money conservation**.

1. `money_is_conserved` — every tick, physical base and spendable claims both reconcile: public specie +
   bank reserves + issuer vault + mined-unissued stock equals `BaseLedger.commodity_base`; fiat base is
   exactly issued minus retired; TMS includes public specie, public fiat, and non-bank demand claims, but
   excludes bank reserves backing those claims. Exact integer equality.
2. `sound_money_has_no_cycle` (control) — 100% reserve: no sustained positive
   rate gap vs the credit-disabled shadow counterfactual, `fiduciary == 0`, `capital_consumed == 0`, no `Bust`. True
   *by construction* (`lending_capacity_fiduciary()==0`).
3. `commodity_credit_is_cycle_neutral` — fractional reserve but lending only real `time_deposits` (zero
   circulation credit): fiduciary flat, no sustained positive gap, no bust. Proves the commodity- vs
   circulation-credit distinction.
4. `fiduciary_expansion_opens_a_rate_gap` — mid-boom `market_rate` falls below the shadow-counterfactual
   natural rate, `gap > 0`, fiduciary rose.
5. `expansion_then_stop_busts_and_consumes_capital` — structure length peaks (boom) → `any(Bust)` →
   `capital_consumed > 0` → spendable claims contract as fiduciary retires.
6. `cantillon_early_receivers_gain_real_wealth_vs_late` — by `receipt_period` cohort, Δreal-wealth
   measured against each cohort's *own* realized basket has early > late. Read from realized prices, no
   lag formula or single CPI.
7. `fiat_fiscal_injection_does_not_force_bust` — fiscal/helicopter injection with no loan-market
   suppression changes relative prices and wealth distribution but does not mechanically trigger
   `capital_consumed > 0` or `Bust`.
8. `calculation_degrades_under_fiat` — fiat run's expected-vs-realized P&L error metric strictly exceeds the
   sound run's.
9. `hard_vs_soft_money` — fiat run's spendable-money growth variance and basket-specific relative-price
   dispersion strictly exceed the gold run's.
10. `fractional_then_suspension_widens_gap` — gap (vs the shadow counterfactual) under `Suspended` >
    gap under `FractionalConvertible`.
11. `golden_series_is_stable` — fixed scenario+seed hashes the `Record` series to a stored value.

Plus inline `#[cfg(test)]` unit tests: `rng_is_deterministic`, `reservation_bid_respects_scale`,
`agio_schedule_respects_ordinal_scale`, `cda_matches_at_resting_limit`, `no_self_trades`,
`bank_claims_spend_like_money`, `base_ledger_excludes_bank_reserves_from_tms`,
`natural_rate_proxy_excludes_fiduciary_orders`, `hundred_pct_reserve_lends_no_fiduciary`,
`repayment_retires_fiduciary`, `parses_minimal_scenario`, `rejects_unknown_key`,
`structure_length_is_derived_not_stored`.

---

## Milestones

### M0 — Crusoe/autarky kernel
Build order: workspace + `rng.rs` + `good.rs` + `record.rs`; `agent.rs` ordinal scale, labor/leisure,
diminishing marginal utility, saving, capital formation, project conversion/salvage, and abandonment.
No money, no market, no banking.
**DoD:** deterministic Crusoe scenarios show higher-order capital formation from saving and real capital
consumption from abandoned non-convertible projects.

### M1 — designated-gold market society
Add gold balances, `MoneyRegime::DesignatedMoney`, reservation bid/ask rank-walks, `market.rs` CDA,
`expect.rs`, simple projects, realized prices, first `prax run`, `scenarios`, `explain`, and `help`.
Gold is designated as the money good here; true barter-to-money emergence waits for v2.
**DoD:** a small deterministic society discovers prices through order books; every price can be traced to
a bilateral trade and every order to an ordinal reservation.

### M2 — time market and capital structure
Add `AgioSchedule`, present-for-future loan orders, factor auctions, project P&L, `NaturalRateEstimator`,
commodity credit from real savings, structure-length metrics, and the sound-money controls.
**DoD:** `prax run sound-money-100pct` shows no sustained positive gap, zero fiduciary, no bust, and no
capital consumption from a credit cycle.

### M2.5 — ordinal project-bundle appraisal
Add `ProjectPlanId`, project-purpose loan/debt metadata, project-funding reservations, and a pure
`bundle.rs` appraisal that compares baseline vs borrow/build/sell/repay temporal endowments without
calling scalar `present_value`. `borrow-to-build` demonstrates a cash-poor capitalist receiving actual
commodity credit, reserving it for the matching project, selling real output, and settling the debt.
Banking, fiduciary media, fiat, Cantillon routing, and ABCT benchmarks remain out of scope until M3.
**DoD:** `borrow-to-build` has project-purpose loan → later labor → maturity/sale → settlement with no
default and conserved gold; `roundabout-capital` remains the M2 self-funded control.

### M3 — banking, fiat, ABCT, and invariants
Add `BaseLedger`, `ClaimsLedger`, `bank.rs`, `issuer.rs`, `cantillon.rs`, the regime ladder, fiat-credit
and fiat-fiscal scenarios, `tests/invariants.rs` items 1–11, and deterministic golden series.
**DoD:** all 11 invariants green; `prax run fiat-credit-expansion` shows gap-open → boom → stop → bust →
capital consumed with a visible Cantillon early/late split; `prax run fiat-fiscal-cantillon` shows
redistribution without a forced bust; pure-std build.

### M4 — quantitative instrument — IMPLEMENTED (phase A `e44e9de`, phase B `79c842d`)
A read-only measurement layer over the M3 society — observations never feed back into
decisions (a source gate keeps `metrics`/`sweep`/M4 records out of every decision module).
`metrics.rs` gained pure integer helpers: real wealth (spendable + non-money stock at last
realized price), Cantillon cohorts from all receipt sources, `gini_bps`, Lorenz
bottom-50/top-10 share, sectoral price dispersion (FOOD = consumer, WOOD/NET = capital),
and an idle-labor proxy from the single `tick_labor_used` accumulator. Per-tick
`MetricObservation` capture at the end of `run_m3_tick` feeds `build_m4_records` (zipped
with `m3_records` after shadow attach). `sweep.rs` (`SweepKey`/`SweepAxis`/`SweepRecord`,
`apply_sweep_values`, `run_sweep`) runs a deterministic Cartesian product over a small
whitelist (`issuer-credit-per-tick`, `bank-credit-per-tick`, `reserve-ratio-bps`,
`fiscal-print`). Bank/issuer credit origination got a pre-commit overflow guard
(Concern 6). New CLI: `prax metrics <m3-scenario>` (table + stable CSV, rejects non-M3),
`prax sweep <m3-scenario> --vary KEY=VALUES`, and `--money-tape` / `--bank-tape` audit
exports (CSV, M3-only, mutually exclusive with the other tapes). `export-serde` remains
deferred; population scaling later got its lab-side instrument in M18 (`prax emergence`).
**DoD met:** deterministic sweep matrix (two runs byte-identical); `prax metrics` reports
the per-tick distributional series; ~63 new M4 tests green; all 11 M3 invariants still hold
and the M3 golden series (`0x27c2_820c_7db0_795a`) is unchanged — proving the capture is
read-only. Example commands:
```
prax metrics fiat-credit-expansion -f table
prax sweep   fiat-credit-expansion --vary issuer-credit-per-tick=0,1,2,3 -f csv
prax run     fiat-credit-expansion --money-tape
prax run     fractional-reserve    --bank-tape
```

### v2 — endogenous Mengerian money

**Phase 1 (M5) — IMPLEMENTED (phase A `3c5596a`, phase B `289d2bc`).** The
`menger-salt-money` scenario starts a ten-agent society in pure barter (zero money
balances, no gold wants): a `BarterBook` clears reciprocal 1-for-1 goods swaps gated by
each agent's ordinal counterfactual (`would_accept_barter_swap` — accept iff an
unsatisfied want becomes provisioned and no higher-ranked provided want breaks); a
`SaleabilityTracker` measures acceptance share/breadth from realized trades only (two
acceptances per trade, unique acceptors, unique counterpart goods, integer bps); agents
accept the provisional saleability leader *indirectly* (`IndirectFor{target}` — holding
the more-saleable good instrumentally, never as a final want); when one good clears
every floor with a strict lead for the stability window, promotion fires once,
atomically converting its stock into money units and handing the society to the
ordinary money-price CDA via dynamic money-good helpers
(`MoneyRegime::current_money_good() -> Option<GoodId>`). In the built-in run salt
promotes at tick 3 (5000 bps vs 2222 runner-up), 16 money units emerge and stay
conserved, and spot trades clear in salt from tick 4. Historical note: M5 used salt as
the proving commodity while pre-money gold stock was still unproven. Tapes:
`--barter-tape`, `--saleability-tape`; M0–M4 byte-stable throughout (M3 golden
unchanged).

**Phase 2A (M6) — physical gold emergence — IMPLEMENTED (`b41f9dd`).** The
`menger-gold-money` scenario proves the salt machinery generalizes to gold with no
special-casing: every agent starts with `Agent.gold == 0` and physical gold ONLY in
ordinary stock; `Good(GOLD)` is a stock want pre-money (the no-money seam:
`recompute_satisfaction_with_optional_money(None)`); gold trades in barter against
food/wood/cloth, is accepted indirectly once it has a provisional lead, and wins
saleability against a genuine runner-up (food ties it at 5000 bps at tick 0, then gold
leads on acceptor/counterpart breadth). The generic `promote_v2_money_good(GOLD)` path
converts all 16 stock units into 16 conserved money units at tick 3; afterward gold is
never spot-traded — other goods price in it, landing in the exact `Agent.gold`
representation the legacy designated-gold scenarios use. The salt control is pinned by
regression tests (still tick 3 / 16 units). A sound-gold emergence CONTROL — no fiat
claims.

**Phase 2B (M7) — emerged-gold M3 bridge + fiat-first displacement — IMPLEMENTED
(`bfddc62`).** A static bridge seed encodes the exact M6 promotion-tick state (16 gold
units across agents 1–10, zero stock gold; pinned by a test against a real
`menger-gold-money` run — construction never executes a V2 prelude), so M3's ledgers
now initialize from money the market itself selected. `emerged-gold-sound-control`
proves the post-promotion economy spends SPECIE when no fiat exists (buyer 7: 4→2,
buyer 8: 4→0). `emerged-gold-fiat-displacement` runs the end-of-standard policy
sequence at tick 0 — `SetRegime(Fiat)` → enable fiscal → `FiatPrint(8)` to first
receivers 7/8 — and the EXISTING ledger debit order (fiat → demand claims → specie)
becomes the displacement mechanism: the same first purchases now spend fiat while both
buyers retain all 4 specie. Gold is hoarded while fiat circulates (specie 16, TMS 24);
the shadow counterfactual strips the print; M4 metrics shows the first-receiver wealth
gap. The claim is deliberately narrow: fiat-FIRST payment composition against emerged
gold — not legal-tender coercion, not yet fractional banking or ABCT from emergent money.

**Phase 2C (M8) — emerged-gold credit ladder — IMPLEMENTED (`f28ba05`).** The full
historical arc now runs end-to-end from first principles: market exchange selects gold
(M6) → the state ends the standard and fiat displaces specie in payments (M7) → the
credit institutional layer arrives on top (M8). Both credit scenarios preserve the
EXACT 10-agent M6 bridge (pinned by a prefix test) and append a deterministic add-on
credit-cycle cohort whose specie is accounted SEPARATELY from the 16 emerged units —
the docs claim only "the bridge remains intact; credit is introduced on top".
`emerged-gold-fractional-reserve`: a convertible bank's fiduciary lend orders cross
real borrower demand — demand claims/fiduciary rise, public fiat stays zero, the
shadow rate gap opens on active bank-credit ticks, bank-credit first receivers are
tagged. `emerged-gold-fiat-credit-expansion`: fiat enters ONLY as issuer credit (zero
fiscal printing every tick) — boom (gap opens, structure lengthens above the shadow) →
stop → long projects abandoned → capital consumed → bad debt, per the pinned default
rule. The falsification requirement makes the causal claim testable: with issuer
credit at zero the same scenario produces NO bust, and the sweep is a clean
dose-response (capacity 0/1/2/3 → fiat credit 0/4/8/8, peak shadow gap
0/5000/6667/7500 bps, abandonments 0/3/6/6). The ABCT bust depends on circulation
credit entering the loan/project channel — not on scenario shape, base money, or
ordinary commodity credit.

**Phase 2D (M9) — reserve leash + suspension of convertibility — IMPLEMENTED
(`97ab3e7`).** The missing middle of the historical ladder, on the emerged-gold bridge
with no fiat. `emerged-gold-reserve-leash-control`: a convertible bank with real
reserves (`Gold(2)`, 50% ratio) — demand deposits climb to the convertible cap
(`reserves×10000/ratio = 4`) and STICK there; the existing `convertible_deposit_capacity`
rule is the binding constraint, made visible by the bank-audit tape (no new bank logic).
`emerged-gold-suspension-of-convertibility`: identical until tick 4, when
`SetRegime(Suspended)` + `SetBankConvertibility(false)` + a wider policy cut the leash —
in the one post-suspension tick before the 5-period horizon ends, deposits break past 4
to 6, and fiduciary and the post-suspension shadow gap exceed the control, still with
zero fiat. The falsification holds (zero bank-credit
capacity → no widening), so the credit expansion depends on circulation credit, not the
regime flip alone. Bank reserve specie is accounted as an institutional balance-sheet
layer (`commodity_base = bridge 16 + addon + reserves`; `tms` excludes reserves), never
conflated with the emerged 16. The claim is narrow: capacity constrained by
reserves/reserve-ratio — NOT depositor redemption requests, bank runs, or legal tender.

**Phase 2E (M10) — demand-claim redemption + bank runs — IMPLEMENTED (`35dcfb9`).**
Adds explicit redemption requests and a deterministic bank-run queue on the M9
reserve-leashed bank, proving demand claims are not specie.
`emerged-gold-redemption-run`: a convertible bank where all claim holders redeem in
agent-id order — with `Gold(2)` reserves against `Gold(4)` of claims, two requests are
honored and two hit reserve-exhausted (requested 4 / honored 2 / failed 2); reserves
fall to zero, claims fall to 2, public specie rises by 2, and crucially `commodity_base`
AND `tms` are unchanged — redemption is a reserve→public-specie composition transfer
(`redeem_demand_claim_for_specie`), never `credit_specie`. `emerged-gold-suspended-
redemption`: the same four requests after convertibility is suspended at tick 4 — every
row refused (honored 0, failed 4), reserves retained, claims still spendable but not
convertible. The credit-disabled shadow fabricates no claims, so it honors nothing. A
`--redemption-tape` audits each request/outcome. The scope stays narrow: the bank "could
not redeem all claims" / "refused under suspended convertibility" — NOT legal tender,
forced acceptance, endogenous panic, or political bank closure.

**Phase 2F (M11) — explicit spot tender: fiat refusal vs legal tender — IMPLEMENTED
(`2a7b3fa`).** The first Gresham-style step: M3 previously treated every public medium as
spendable at par, conflating voluntary acceptance with a forced rule. M11 adds a
`PublicSpotTender` policy (`ParAll` default, `SpecieOnly`, `FiatAndSpecie`) that gates
which media settle public spot trades, on the M7 emerged-gold fiat-print base (Gold(8) to
receivers 7/8). `emerged-gold-fiat-refusal-control` (`SpecieOnly`): fiat is printed and
sits in TMS but is refused for spot settlement — every payment is specie, gold moves,
zero fiat payment volume. `emerged-gold-fiat-legal-tender` (`FiatAndSpecie`): the *same*
trades settle in fiat before specie — fiat circulates, gold is retained. Identical real
exchange, opposite settlement medium; aggregate public fiat stays Gold(8) in both (a
composition change, never money creation). A `--payment-tape` audits which medium settled
each trade. The policy routes only M3 spot execution (via media-filtered
`transfer_spendable_with_media`) and bid caps; `ParAll` is byte-identical to before, so
the M7 displacement scenario and the M3 golden are unchanged. The claim stays narrow:
forced SPOT acceptance — NOT debt-discharge legal tender, bank-claim tender, tax
receivability, endogenous seller psychology, or price controls.

**Phase 2G (M12) — debt-discharge legal tender for commodity debts — IMPLEMENTED
(`38eb6ed`).** Applies M11's tender pattern to where legal tender historically bites
hardest — debt discharge — on one deliberately narrow surface: agent-to-agent commodity
debts (`CreditSource::Commodity` + `CreditLender::Agent`), with bank/issuer/fiscal debt
retirement explicitly untouched. A separate `PublicDebtTender` policy + a
`SeedCommodityDebt` fixture event seed an identical Gold(4) debt (agent 7 owes agent 1)
on the M7 fiat-print base; agent 7 holds Gold(4) printed fiat + Gold(4) bridge specie, so
the *same* debt settles `4 specie / 0 fiat` under `emerged-gold-fiat-debt-refusal-control`
(`SpecieOnly`) and `4 fiat / 0 specie` under `emerged-gold-fiat-debt-legal-tender`
(`FiatAndSpecie`). Crucially the *spot* tender stays `SpecieOnly` in both, so the policy
is debt-only — fiat debt discharge does not imply fiat spot acceptance. Aggregate public
fiat stays Gold(8) (composition change, not money creation); a `--debt-payment-tape`
audits each settlement. Under the `ParAll` default the commodity path is byte-identical,
so `commodity-credit-neutral`, the M7/M11 scenarios, and the M3 golden are unchanged. The
claim stays narrow: COMMODITY-DEBT discharge only — NOT bank-claim tender, bank/issuer
repayment, labor wages, tax receivability, spot acceptance, or a combined crisis.

**Phase 2H (M13) — bank-claim debt legal tender after suspension — IMPLEMENTED
(`f09bb0e`).** Closes the last tender ambiguity by combining M10 (suspended redemption)
with M12 (debt tender). On the M10 suspended-redemption base, at tick 4 the bank is
non-convertible, credit is stopped, all four claim holders are refused redemption, and a
seeded Gold(1) commodity debt (borrower 121, lender 1) comes due. Agent 121 holds one
*unredeemable* claim, zero fiat, zero specie. Under `emerged-gold-bank-claim-debt-refusal-control`
(`SpecieOnly`) it cannot pay and **defaults** (paid 0); under
`emerged-gold-bank-claim-debt-legal-tender` (the new `PublicDebtTender::BankClaimsAndSpecie`)
the same unredeemable claim **discharges the debt at par** (paid 1). The payment is a
claim TRANSFER (121 → agent 1) handled by the existing media-filtered transfer — aggregate
demand claims stay Gold(4), bank reserves stay Gold(2), TMS unchanged; no redemption, no
reserve movement, no retirement. Spot tender stays `SpecieOnly` in both, so the proof is
debt-only. The aggregate claim stock doesn't change — only the holder does.

**Phase 2I (M14) — bank-claim spot tender after suspension — IMPLEMENTED (`30ae15f`).**
The spot mirror of M13's debt tender, on the same M10 suspended-redemption base. After
tick 4 (bank non-convertible, credit stopped, four redemptions refused), agent 121 holds
one *unredeemable* claim and is offered one FOOD unit (seeded to a fresh seller, agent
400, via the new `SeedStock` fixture event) at price Gold(1). Under
`emerged-gold-bank-claim-spot-refusal-control` (`SpecieOnly`) it cannot post an executable
bid and no trade occurs; under `emerged-gold-bank-claim-spot-legal-tender` (the new
`PublicSpotTender::BankClaimsAndSpecie`) the same claim buys the food at par. The payment
is a claim TRANSFER (121 → 400) — aggregate demand claims stay Gold(4), reserves stay
Gold(2), TMS unchanged; no redemption, no reserve movement, no retirement. M11's spot
machinery needed no new settlement code. The tender thread is now complete across all
three public surfaces: spot exchange (M11), commodity debt (M12/M13), and now spot with
bank claims (M14).

**Phase 2J (M15) — bank-loan repayment tender after suspension — IMPLEMENTED (`83a4b3c`).**
The institutional counterpart to M13/M14: those were public transfers (a claim moves
between agents, aggregate unchanged), but repaying a *bank* with its own unredeemable
claim is **credit contraction** — the bank takes its liability back to cancel its asset,
*retiring* the claim. On the M10 suspended-redemption base, an already-existing bank debt
(debt 4, `BankFiduciary(1)`, borrower 124) is accelerated to tick 4 via the new
`SetDebtDueTick` event (no fake seed). After redemption is refused, agent 124 holds one
unredeemable claim: under `emerged-gold-bank-loan-repayment-refusal-control` (`SpecieOnly`)
it cannot repay and the bank debt **defaults** (claim retained); under
`emerged-gold-bank-loan-repayment-claim-tender` (the new `BankRepaymentTender::BankClaimsAndSpecie`)
the bank accepts its own claim back — `credit_retired 1`, and aggregate demand claims,
fiduciary, loans outstanding, demand deposits, and TMS all fall by exactly one while bank
reserves and public specie stay put. A separate `--bank-repayment-tape` audits it
(distinct from the public `--debt-payment-tape`), and a separate `BankRepaymentTender`
enum keeps it independent of public debt tender. This completes the tender thread across
all four surfaces: spot (M11/M14), commodity debt (M12/M13), and bank-loan repayment (M15).

**Phase 2K (M16) — issuer fiat-credit repayment tender — IMPLEMENTED (`8f13058`).** The
sixth and final repayment surface, completing the tender thread. Issuer fiat-credit
repayment is fiat-only by the `concerns2.md` Option-A rule (`credit_retired` is an honest
money-stock-contraction metric — it moves only when fiat actually returns to the issuer;
specie must never retire fiat credit), so the tender is binary: `FiatOnly` (default) vs
`FiatRefused`. On the M8 `emerged-gold-fiat-credit-expansion` base, an existing fiat-credit
debt (debt 10, `FiatCredit(1)`, borrower 212) is accelerated to tick 13 via `SetDebtDueTick`.
Borrower 212 holds one public fiat: under `emerged-gold-issuer-repayment-fiat-refusal-control`
the issuer refuses and the debt **defaults** (fiat overhang retained); under
`emerged-gold-issuer-repayment-fiat-tender` the issuer accepts the returned fiat —
`credit_retired 1`, public fiat 8→7, TMS 102→101, `fiat_credit_outstanding` −1, and
**public specie unchanged** (the Option-A invariant). The golden scenario runs through this
same path, so `FiatOnly` is byte-identical and the golden held.

**Phase 2L (M17) — labor-wage tender — IMPLEMENTED (`727d08a`).** Makes the wage
surface explicit on the M8 `emerged-gold-fiat-credit-expansion` base. A new
`LaborWageTender` policy (`ParAll` default, `SpecieOnly`, `FiatAndSpecie`) gates only
M3 wage settlement, the hire-bid funding caps, and the first project-funding feasibility
check. The base's silent default is now named `ParAll` and remains byte-identical: the
M3 golden hash stays `0x27c2_820c_7db0_795a`.

The proof pair isolates the transmission channel. In the base, the project-cluster
capitalists hold no specie, no claims, and no stock; every wage they pay is borrowed
issuer fiat. `emerged-gold-fiat-wage-refusal-control` sets labor wages to `SpecieOnly`:
issuer credit still issues, but fiat-only employers cannot fund a wage bid, no labor
trade clears, structure length stays zero, no bust consumes capital, and the unspent fiat
round-trips to the issuer at maturity. `emerged-gold-fiat-wage-legal-tender` sets wages
to `FiatAndSpecie` and reproduces the base run byte-for-byte, with the new
`--wage-payment-tape` proving each committed wage is paid in fiat. M17 is not bank-claim
wage tender, tax receivability, spot tender, debt tender, bank or issuer repayment
tender, redemption, worker psychology, or a price-control model.

**The tender thread is complete.** Legal-tender refusal-vs-acceptance is now explicit on
all seven monetary surfaces: public spot exchange (M11 fiat, M14 bank-claim), public
commodity-debt discharge (M12 fiat, M13 bank-claim), bank-loan repayment (M15 bank-claim),
issuer fiat-credit repayment (M16 fiat), and labor wages (M17 fiat) — each cleanly
separating *who must accept what* from money creation, and distinguishing public transfer
(M13/M14/M17) from credit contraction (M15/M16).

**Phase 2M (M18) — emergence-robustness harness — IMPLEMENTED (`22fc25c`).** A measurement
milestone in the M4 tradition, not a tuning milestone. Every Mengerian result so far
(M5 salt, M6 gold) ran on a hand-built ten-agent cast; M18 builds the instrument that
asks whether commodity money emerges from the *unchanged* barter/saleability/promotion
machinery on worlds nobody tuned — and correctly fails to emerge where it shouldn't.

Two new instrument modules, no change to any promotion rule, config default, scenario,
tape, or record. `worldgen.rs` deterministically generates randomized V2 casts: per
world it draws a candidate subset of the static pool `{gold, food, wood, salt, cloth,
ore}` and distributes endowments and wants across the draw uniformly — no per-good bias
constant exists (the `generator_designates_no_winner` test is the grep-able guard). All
randomness is consumed from `Rng` (xorshift64*) at generation time, sub-seeded per world
index; the tick loop draws nothing, so two runs with the same arguments are
byte-identical. The `random` family seeds gains from trade by construction of preferences
(wants sit on non-held goods, a `future_want_share_bps` fraction get a larger
`Later`-horizon store-of-value want on a randomly drawn good); the `degenerate` family is
the true-negative control — identical endowments and self-satisfied wants, zero gains
from barter, never promotes. Worlds are classified, never resampled: `InEnvelope` iff
`surplus_goods >= 2`. The generated `MengerianConfig` is the salt config with two floors
scaled to population (pinned): `min_total_acceptances = max(12, population)` and
`min_acceptor_agents = max(3, population * 3 / 10)`, so a 40-agent world cannot promote
on a 6-agent quorum. `emergence.rs` runs each world 40 ticks, extracts an
`EmergenceOutcome` from the public V2 surfaces only (`v2_records`, the barter and spot
tapes), and computes a corpus summary; `prax emergence` exposes it (table + CSV). A
source gate keeps `worldgen`/`emergence` out of every decision module, exactly as
`metrics`/`sweep` are gated.

**Calibration baseline (`prax emergence --worlds 200 -s 18`, default envelope —
population 6–40, candidates 3–6, endowed goods 1–2, endowment qty 1–4, wants 1–6,
future-want share 3000 bps):** 200/200 worlds in-envelope; **21 promotions →
emergence rate 1050 bps (10.5%)**; **5 distinct winners** (gold 9, food 5, wood 4,
cloth 2, salt 1; ore 0); promotion-tick median 4, p90 6; **0 degenerate promotions,
0 conservation failures.** The degenerate control (`--family degenerate --worlds 50`)
yields 0 promotions, 0 in-envelope worlds. These numbers are the BASELINE the game's
G5 tuning will be measured against; M18 chases no target and asserts nothing on the
rate. The harness also reproduces the hand-built anchors exactly (salt and gold promote
at tick 3 with 16 conserved money units), proving the extractor against known truth.
**DoD met:** 10 acceptance tests in `m18_emergence_robustness.rs` (determinism,
seed-purity, no-winner-bias, degenerate true-negatives, conservation, winner diversity,
anchor reproduction, post-promotion settlement, classification partition, pinned
baseline); full suite green; M3 golden `0x27c2_820c_7db0_795a` and the M5/M6 pins
unchanged. Example:
```
prax emergence --worlds 200 -s 18 -f table
prax emergence --worlds 50 --family degenerate -f table
prax emergence --worlds 200 -s 18 -f csv -o emergence-baseline.csv
```

**Phase 2N (M19) — emergence-conditions study — IMPLEMENTED (`576f0fa`).** A STUDY milestone, not
a tuning one: it extends the M18 instrument with a `--vary` Cartesian sweep mode and one
new worldgen axis (`demand-breadth-skew-bps`), runs a structured dose-response experiment
over four falsification-shaped hypotheses, and writes up the findings with a recommended
G5 worldgen envelope in `docs/emergence-study.md`. It changes **no default**: an
`EmergenceTuning` overrides struct (all `None` = today's pinned values) threads through
`generate_world`/`run_emergence_corpus` so the M18 baseline reproduces bit-for-bit
(golden-pinned over the default 200-world per-world rows). The new skew axis consumes
**zero** RNG draws at its default 0 — the sharp RNG-stream invariant — and at skew > 0
boosts one per-world *randomly drawn* good's appearance in want scales (a saleability
differential; no good designated globally) using an **isolated** RNG stream for the
target and redirect rolls, so the main generation stream is untouched and positive-skew
worlds are paired world-for-world with the skew-0 baseline. Each combo runs at the
**same** master seed (paired comparison) plus an automatic 50-world degenerate control,
and reports two
additive quality aggregates (`money_use_share_bps`, `winner_share_median_bps`) over
promoted in-envelope worlds; empty statistics stay empty.

**Study findings (seed 18, in-envelope rate in bps).** **H1 (floors): supported** —
relaxing the promotion threshold (4500 → 2500) or the acceptor-share quorum (3000 → 1000)
each roughly doubles the rate (1050 → ~2000–2200), but spends quality (winner-share
median drifts down); the lead margin is secondary and the total-acceptances floor nearly
inert. **H2 (patience): refuted (null)** — `future-want-share` 0 → 9000 leaves the
rate unchanged at 1050 bps (the store-of-value want lands on a uniform-random good,
so it concentrates saleability on none). **H3 (asymmetry, the Mengerian hypothesis): supported, monotone** — the rate
rises at every step with skew (1050 → 1400 → 1550 → 2250 at 200 worlds; 1200 → 2380 at 500),
the winner *is* the skew target in ≥96% of promoted worlds at skew ≥ 5000 (200w; ~85–91% at
500w), all six goods appear as targets, and quality *rises* (money-use → 100%, winner-share
median → 5000) — asymmetry is the Goodhart-**safe** lever, floor-relaxation the
Goodhart-risk one. The dose-response is clean because the skew target and redirect rolls are
drawn from an isolated stream, so positive-skew worlds are paired world-for-world with the
skew-0 baseline. **H4 (time): refuted** —
`periods` 40/80/160 give byte-identical results; emergence is settled by tick 6 (p90).
**H3 × H1** is roughly additive: the baseline 10.5% is low for *both* reasons — strict
floors *and* near-symmetric (Mengerian-desert) worlds — independently. **Recommended G5
starting envelope:** a demand-breadth-skew floor of 5000–7500 (measured 2380 bps / 23.8%
at 500 worlds with quality intact), default config floors, 40 ticks — far below the game
§10.3's ≥80% target, the remaining gap being the game's spatial/encounter frictions, not a
lab re-tuning. **DoD met:** 10 acceptance tests in `m19_emergence_study.rs` (golden
baseline, sweep determinism, parser discipline, Cartesian coverage, paired-world identity,
skew-zero no-draw, random-target, monotone breadth, well-formed quality aggregates,
default-path identity); full suite green; M3 golden `0x27c2_820c_7db0_795a` and the M5/M6
pins unchanged. The study document is the deliverable; the follow-up re-defaulting (if
any) cites it. Example:
```
prax emergence --vary demand-breadth-skew-bps=0,2500,5000,7500 -f csv
prax emergence --vary promotion-threshold-bps=1500,2500,3500,4500 --vary lead-margin-bps=500,1000,1500 -f csv
prax emergence --worlds 500 -s 18 --vary demand-breadth-skew-bps=0,5000,7500 -f csv
```

**Phase 2O (M20) — adopt the recommended emergence envelope — IMPLEMENTED (`e83e019`).** The
deliberately tiny re-defaulting milestone M19 deferred, taken after the project owner
accepted the study's recommendation (2026-06-12). One constant moves:
`DEFAULT_DEMAND_BREADTH_SKEW_BPS = 7500` becomes the `demand_breadth_skew_bps` fallback
(`worldgen.rs`) — every promotion floor, formula, envelope range, and the 40-tick budget
stay untouched, and no M0–M17 surface changes (all four series goldens hold). The new
default calibration (200 worlds, seed 18): **45 promotions → 2250 bps (22.5%)**, 5
distinct winners (gold 27, food 10, wood 5, cloth 2, salt 1), tick median 3 / p90 4,
money-use 10000 bps, winner-share median 5000 bps, 0 degenerate promotions, 0
conservation failures — pinned by a new per-world golden
(`default_run_matches_m20_baseline`). The M18 symmetric baseline remains first-class:
`--vary demand-breadth-skew-bps=0` reproduces it byte-identically (forked-stream
pairing), and its golden + semantic calibration moved intact to
`skew_zero_reproduces_m18_baseline` / `baseline_calibration_is_pinned_at_skew_zero`.
Reproduction note: the M19 study's H1/H2/H4 tables were measured against the skew-0
baseline; after M20 those commands need an explicit `--vary demand-breadth-skew-bps=0`.

**Phase 2P (M21) — tax receivability — IMPLEMENTED (`d837ab3`, impl-23.md).** The state's counter-lever and the
chartalist experiment the lab's open list has carried since M3: a tax liability, payable
only in the media the state names, levied per-agent on subjects who never agreed to
anything. The tax is an ordinary `DebtContract` (issuer lender, `principal = ZERO`, the
levy as `due`); entering it with the taxed agent as borrower feeds the **existing**
payables-accounting labor behaviour (`agent_debt_views` → `wage_needed_for_money_rank`),
so there is no parallel liability system and no new decision logic. A new
`TaxReceivability` policy (`specie-only` default, `fiat-only`, `fiat-and-specie`; bank
claims never accepted) plus `SetTaxReceivability` / `LevyTax` events (both M0-ignored and
shadow-preserved) drive a `settle_tax_debt_m3` arm: fiat receipts return to the issuer via
`record_fiat_retirement` + `absorb_issuer_payment` and leave circulation, specie receipts
vault, defaults move no money and trigger no enforcement, and `credit_retired` /
`fiat_credit_outstanding` are never touched (concerns2 Option-A). Four scenarios:
`emerged-gold-tax-specie-control` (specie levy → vault, TMS ↓, commodity base conserved),
`emerged-gold-tax-fiat-unpayable-defaults` (a wealthy but fiat-less agent defaults —
receivability, not ability, gates discharge), the headline
`emerged-gold-tax-drives-fiat-labor` (a fiat-only tax pulls a leisured worker into
fiat-wage labor; the wage and tax settle in fiat, the fiat returns to the issuer, and no
spot trade settles fiat), and its falsification twin `emerged-gold-no-tax-idle-control`
(headline minus exactly the `LevyTax` event → the worker stays idle and the employer's
fiat sits unused). New `--tax-tape` (M3-only, one-tape exclusion). The default
`SpecieOnly` plus no existing scenario levying a tax keeps every series, emergence, and
anchor golden inert. Known seam, documented not engineered around: the labor pull is
amount-based and media enter only at settlement; the demand-for-fiat flows through cast
construction plus the fiat-first debit order, never media-aware planning. Out of scope:
endogenous media-targeted acquisition, broad/sectoral levies, tax-funded spending
(receipts retire or vault), bank-claim receivability, and enforcement beyond the default
state.

**Possible later phases.** Endogenous media-targeted tax acquisition (the
endogenous-acceptance milestone), tax-funded spending (the treasury loop / G8),
broad/sectoral levies, bank-claim wage tender, endogenous depositor-panic / bank-closure
reactions, a combined emerged-gold bank+fiat crisis scenario, a runtime V2→M3 bridge, and
`export-serde` remain open, deliberately out of scope so far. The lab-side
population-scaling question now has its instrument — M18's
`prax emergence` harness measures emergence over untuned multi-agent casts — so what
remains is the game's spatial-scale gate (`game-spec.md` §10.3's G5), which re-runs this
measurement under encounter topology, spoilage, and transport frictions the lab kernel
does not model.

---

## Verification

- `cd ~/p/praxsim && cargo build` (pure std, offline) and `cargo test` — all invariants + unit tests green.
- `cargo test -- --nocapture` to watch the invariant messages (each names the economic law it defends).
- `cargo run -p praxsim -- run sound-money-100pct` — eyeball: flat rate gap, zero fiduciary, no bust
  (the control case).
- `cargo run -p praxsim -- run fiat-credit-expansion -f table` — eyeball the full chain: gap opens, structure
  lengthens, TMS and prices rise with the capital/consumer Cantillon split, then `stop` → bust → capital
  consumed.
- `cargo run -p praxsim -- run fiat-fiscal-cantillon --tape` — audit that every printed price is a real trade;
  confirm early-receiver real-wealth gain without a bust.
- `cargo run -p praxsim -- run fiat-credit-expansion -f csv -o run.csv` — full per-period series for external plotting.
- `cargo clippy -- -D warnings && cargo fmt --check` before any commit (per the repo conventions).

## Key reuse / reference files
- `~/projects/galtsim/src/num.rs` — port `Rng` (xorshift64*) **verbatim**; do **not** reuse `sigmoid`/`bisect`.
- `~/projects/galtsim/src/scenario.rs` — port the TOML-subset parser + `[[event]]`/`EventBuilder` machinery.
- `~/projects/galtsim/src/report.rs` — port sparkline/`triangle`/`phase_timeline`/csv/json renderers.
- `~/projects/galtsim/src/main.rs` — CLI skeleton (`take()` flag dispatch, builtin-vs-path resolution).
- `~/projects/galtsim/src/{agent,economy,production}.rs` — the **anti-patterns** to invert (read to know what to avoid).
- `~/p/cyberkrill/Cargo.toml` — workspace `*-core` lib + thin `*` binary split to mirror.
