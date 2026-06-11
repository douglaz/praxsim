# Implementation Spec 13: M11 Explicit Tender Acceptance And Fiat Legal Tender

## Purpose

M10 made demand-claim redemption explicit. It proved that fractional demand
claims are not specie: under convertibility the bank can redeem only up to
reserves, and under suspended convertibility the same claims remain spendable in
the current payment path but cannot be redeemed.

The sharpest remaining ambiguity is acceptance. The current M3 ledger implicitly
treats every public money medium as spendable at par:

```text
public fiat + demand claims + public specie
```

and `MoneySystem::transfer_spendable()` pays in this order:

```text
fiat -> demand claims -> specie
```

That was useful for M7's "fiat displaces gold in payments" result, but it still
does not distinguish:

1. sellers voluntarily accepting fiat at par; from
2. a scenario-level tender rule that forces fiat acceptance at par.

M11 makes that distinction explicit for public spot-good exchange and adds a
controlled emerged-gold pair:

1. `emerged-gold-fiat-refusal-control`
2. `emerged-gold-fiat-legal-tender`

Both scenarios start from the M7 emerged-gold bridge and perform the same tick-0
fiat fiscal issue to the same first receivers. The refusal control marks public
spot exchange as specie-only, so fiat exists in balances and TMS but cannot
settle spot trades. The legal-tender scenario marks fiat acceptable at par, so
the same fiat is spent before specie and gold remains in public balances.

The claim becomes testable:

> Fiat does not drive emerged gold out of spot payments merely because it was
> printed. Under a specie-only acceptance rule, fiat remains idle for spot
> settlement. Under a legal-tender acceptance rule, fiat settles trades at par
> before specie, so the inferior medium circulates while specie is retained.

This is the simulation's first Gresham-style step, but still a narrow one. M11
does not model courts, tax receivability, debt-discharge doctrine, endogenous
seller psychology, bank-note legal tender, bank closure, capital controls, price
controls, or a combined bank+fiat crisis. It adds an explicit public spot-market
acceptance rule and the audit surface needed to prove which medium actually
settled trades.

## Review Addenda (patched before implementation, 2026-06-09)

These refine the spec after a code review; they OVERRIDE anything below that conflicts.

1. **Single rb-lite phase**, well-seamed by the `ParAll` default. Verified: M3 spot
   settlement is `add_order_m3` (market.rs:200) → `apply_trade` (446) →
   `transfer_spendable` (494); bid caps via `free_gold_after_all_reserves`
   (society.rs:1893, the only `add_order_m3` caller at 1919); `apply_event_kind` at 924;
   `MoneyError::InsufficientFunds { available }`, `MoneyComposition`,
   `fiscal_issuer_policy`, `emerged_gold_fiat_displacement` all present; tape exclusion
   lives at main.rs:316/323/326; M3_SCENARIOS = 14.
2. **THE regression risk: ParAll must be byte-identical to today.** Re-express
   `transfer_spendable` as `transfer_spendable_with_media(.., ParAll.accepted_media())`,
   and under ParAll `accepted_spendable_total == public_fiat + demand_claims +
   public_specie` == the current spendable cache used by the bid cap. So every existing
   M3/M7/M8/M9/M10 scenario AND the M3 golden (`0x27c2_820c_7db0_795a`,
   fiat-credit-expansion) MUST stay byte-stable. If the golden moves, the ParAll path
   diverged — fix the leak, never the constant. Do NOT touch M1/M2/V2 `add_order`, the
   `Trade` CSV/table output, or labor/loan/debt-settlement paths.
3. **The new media-filtered bid cap is the load-bearing mechanism** and only fires under
   non-ParAll policies (the two M11 scenarios). Under `SpecieOnly`, a holder of fiat but
   no specie must post NO executable spot bid (so first receivers 7/8 cannot spend the
   printed fiat on spot); under `FiatAndSpecie`, fiat settles before specie. The
   refusal/legal-tender pair shares the M7 displacement base (fiat 8 to agents 7,8;
   specie 16; tms 24) + a tick-0 `SetPublicSpotTender`.
4. **Pins**: refusal-control payment tape has ZERO fiat volume; legal-tender has
   POSITIVE fiat volume with NO demand-claim payments; both keep aggregate public fiat
   at `Gold(8)` and reconcile every tick. `emerged-gold-fiat-displacement` (the M7
   ParAll scenario) stays UNCHANGED. Demand claims stay excluded from `FiatAndSpecie`
   (the M11 scenarios have no bank, but the accepted-media set must exclude bank_claims
   so a later bank-note-tender milestone builds cleanly).
5. **`--payment-tape` joins the existing "only one tape" set and the M3-only gate**
   (main.rs:316/323/326). **Matrix**: `m3_ledgers.rs` `M3_SCENARIOS` 14→16, both new
   scenarios in the fiat branch with regime `Fiat` after tick 0;
   `m3_invariants.rs::money_ledgers_reconcile_every_tick` adds both. The golden constant
   stays put — the acceptance proof lives in the payment tape, not in new M3 columns.

## Current Code Review

The current code already has most of the accounting primitives. The missing
piece is an acceptance policy around transfer eligibility.

- `praxsim-core/src/ledger.rs`
  - `AgentMoneyBalance::spendable_total()` hard-codes fiat + claims + specie.
  - `MoneySystem::transfer_spendable()` stages a `MoneyComposition` through
    `debit_plan()` and `credited_balance()`.
  - `debit_plan()` currently chooses fiat first, then demand claims, then
    specie. This is the existing M7 displacement mechanism.
  - There is no way to ask "how much can this agent spend if only specie is
    acceptable?" or "transfer this amount using only fiat/specie media."

- `praxsim-core/src/market.rs`
  - M3 spot execution calls `transfer_spendable()` inside `apply_trade()`.
  - The returned `MoneyComposition` is discarded, so there is no per-trade proof
    of which medium settled a spot purchase.
  - `OrderBook::add_order_m3()` receives a `MoneySystem` but no tender policy.

- `praxsim-core/src/society.rs`
  - `Society::apply_events()` applies scenario events in vector order at the top
    of the tick. This is the right place for a tender-policy event.
  - M3 tick order is:

    ```text
    reset tick counters
    apply events
    settle due debts
    direct/labor/project work
    spot-good market
    loan market
    audits/records
    ```

  - For M11, the tender policy must be visible before the spot market of the
    same tick.
  - Bid posting currently caps by `agent.gold` / `free_gold_after_all_reserves`.
    In M3 this is the aggregate spendable cache, not the accepted-media amount.
    Under `SpecieOnly`, a buyer with fiat but no specie must not post a bid that
    can never settle.

- `praxsim-core/src/scenario.rs`
  - `emerged_gold_sound_control()` and `emerged_gold_fiat_displacement()` are the
    correct M11 base.
  - `emerged_gold_fiat_displacement()` already performs the right fiat issue:

    ```text
    tick 0 SetRegime(Fiat)
    tick 0 SetIssuerPolicy(fiscal issuer, Gold(8))
    tick 0 FiatPrint(Gold(8), Agents([7, 8]))
    ```

  - M11 should not replace this existing scenario. Keep it as the historical
    M7 result and add explicit-policy controls next to it.

- `praxsim-core/src/record.rs` and `report.rs`
  - `MoneyAuditRecord` shows per-agent end-of-tick balances but not per-trade
    settlement composition.
  - M11 needs a `PaymentAuditRecord` and `--payment-tape`, otherwise the proof
    remains an inference from balance deltas.

- `praxsim-core/src/shadow.rs`
  - The credit-disabled shadow already preserves non-credit events by default.
    The new tender-policy event must be preserved.
  - The shadow should remove the fiat print from both M11 scenarios, leaving no
    fiat to legally tender. That lets tests prove the policy alone does not
    create money or trades.

## Milestone Boundary

M11 includes:

- an explicit public spot tender policy;
- media-filtered spendability and transfer APIs in `MoneySystem`;
- M3 spot-market execution using the active tender policy;
- bid caps based on accepted media, not aggregate nominal spendable balances;
- a payment audit record and `--payment-tape`;
- two new built-in M3 scenarios:
  - `emerged-gold-fiat-refusal-control`;
  - `emerged-gold-fiat-legal-tender`;
- tests proving the refusal control prints fiat but uses no fiat in spot
  settlement;
- tests proving the legal-tender scenario uses fiat in spot settlement before
  specie;
- tests proving both scenarios preserve the M6 emerged-gold bridge and the M7
  fiat-print route;
- README, `plan.md`, CLI help, scenario list, M3 matrix, and invariant updates.

M11 excludes:

- no bank demand-claim legal tender yet;
- no tax receivability or state demand for fiat;
- no legal tender for debt settlement yet;
- no forced acceptance in labor markets yet;
- no endogenous seller acceptance psychology;
- no bank closure or capital controls;
- no price controls or dual exchange rates;
- no combined bank+fiat scenario;
- no runtime V2-to-M3 bridge;
- no population scaling or `export-serde`;
- no changes to M7/M8/M9/M10 built-in scenario behavior.

The exclusion of debt settlement is intentional. Legal tender historically
matters for debts, but the current simulator has several debt paths with
special accounting:

- commodity lender debt settlement;
- bank debt settlement with reserve/claim clearing;
- issuer debt settlement with fiat retirement.

M11 should not alter those semantics while introducing spot-market acceptance.
Debt-discharge tender rules are the natural follow-up milestone after the spot
acceptance policy is stable.

## Domain Semantics

### Public Money Media

M11 distinguishes three public payment media already present in `MoneySystem`:

```text
Specie       = public gold held by agents
Fiat         = public fiat held by agents
BankClaims   = public demand claims against banks
```

M11 applies acceptance rules only to public spot-good exchange. It does not
change the ledger definition of TMS:

```text
tms = public_specie + public_fiat + demand_claims
```

and it does not change `Agent.gold` cache reconciliation. The cache remains the
agent's nominal par spendable total for legacy valuation and invariant
compatibility. Spot-market posting/execution must use accepted-media helper
methods when deciding whether a bid can settle.

### Tender Policy

Add a public spot tender policy with three initial modes:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublicSpotTender {
    /// Current behavior: public fiat, bank claims, and specie all settle at par.
    ParAll,
    /// Voluntary refusal control: only public specie settles spot trades.
    SpecieOnly,
    /// Fiat legal tender: public fiat and public specie settle spot trades at par.
    ///
    /// Demand claims are intentionally excluded in M11 so this milestone proves
    /// fiat tender without changing M10 bank-claim semantics.
    FiatAndSpecie,
}
```

The active tender policy maps to an accepted-media set:

```text
ParAll         -> accept fiat, demand claims, specie
SpecieOnly     -> accept specie only
FiatAndSpecie  -> accept fiat and specie only
```

Within an accepted set, use the existing bad-money-first debit order:

```text
fiat -> demand claims -> specie
```

Skipping a disallowed medium must not reorder the remaining media. Examples:

```text
SpecieOnly:      specie
FiatAndSpecie:   fiat -> specie
ParAll:          fiat -> demand claims -> specie
```

### Legal Tender In M11

`FiatAndSpecie` is the M11 legal-tender analog. It means that for spot-good
settlement, sellers accept fiat at par with specie and the payer spends fiat
before specie. It is not a claim that the agent chose fiat voluntarily. It is a
scenario rule.

`SpecieOnly` is the refusal control. Fiat can exist in balances and in TMS, but
it is not accepted for spot settlement. If an agent holds only fiat, the agent
cannot settle a spot bid. If an agent holds both fiat and specie, the agent can
settle only up to public specie.

### Payment Composition

Every executed M3 spot trade should produce a `MoneyComposition` for the
settlement:

```text
amount = price * qty
composition.total() == amount
composition uses only media accepted by active public spot tender policy
```

For M11 scenarios:

- refusal control should have zero fiat in payment audit rows;
- legal tender should have at least one fiat payment audit row;
- legal-tender fiat payments should reduce the payer's public fiat before the
  payer's public specie falls.

### Invariants

Tender policy is not money creation. It must not mutate:

- `BaseLedger.commodity_base`;
- `BaseLedger.fiat_base`;
- `ClaimsLedger.demand_claims`;
- `ClaimsLedger.fiduciary`;
- bank reserves;
- issuer vault/unissued balances.

Only actual payments mutate balances, exactly as existing transfers do.

For every tick:

```text
public_specie + bank_reserves == initial public specie + initial bank reserves
tms == public_specie + public_fiat + demand_claims
money_ledgers_reconcile() == true
```

## Data Model And APIs

### Tender Policy Types

Add to `praxsim-core/src/money.rs` or a small new `tender.rs` module. Prefer
`money.rs` unless the file becomes noisy.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublicSpotTender {
    ParAll,
    SpecieOnly,
    FiatAndSpecie,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcceptedMedia {
    pub fiat: bool,
    pub bank_claims: bool,
    pub specie: bool,
}

impl PublicSpotTender {
    pub fn accepted_media(self) -> AcceptedMedia {
        match self {
            Self::ParAll => AcceptedMedia {
                fiat: true,
                bank_claims: true,
                specie: true,
            },
            Self::SpecieOnly => AcceptedMedia {
                fiat: false,
                bank_claims: false,
                specie: true,
            },
            Self::FiatAndSpecie => AcceptedMedia {
                fiat: true,
                bank_claims: false,
                specie: true,
            },
        }
    }
}
```

Default policy:

```rust
impl Default for PublicSpotTender {
    fn default() -> Self {
        Self::ParAll
    }
}
```

This preserves every existing M3 scenario unless it explicitly sets another
policy.

### Scenario Event

Update `praxsim-core/src/scenario.rs`:

```rust
pub enum EventKind {
    ...
    SetPublicSpotTender(PublicSpotTender),
}
```

Rules:

- event applies in vector order at tick start;
- event does not mutate balances;
- event is preserved by `credit_disabled_scenario()`;
- event should be ignored by M0/M1/M2/V2 runners just like other M3-only policy
  events that are irrelevant outside M3.

### MoneySystem Media-Filtered APIs

Add narrow helper APIs to `MoneySystem`:

```rust
pub fn accepted_spendable_total(&self, agent: AgentId, media: AcceptedMedia) -> Gold

pub fn transfer_spendable_with_media(
    &mut self,
    from: AgentId,
    to: AgentId,
    amount: Gold,
    media: AcceptedMedia,
) -> Result<MoneyComposition, MoneyError>

pub fn payment_composition_with_media(
    &self,
    from: AgentId,
    amount: Gold,
    media: AcceptedMedia,
) -> Result<MoneyComposition, MoneyError>
```

Implementation rules:

- preserve existing `transfer_spendable()` behavior by implementing it as:

  ```rust
  self.transfer_spendable_with_media(from, to, amount, PublicSpotTender::ParAll.accepted_media())
  ```

- `accepted_spendable_total()` sums only accepted media;
- `payment_composition_with_media()` uses the existing payment order, skipping
  disallowed media:

  ```text
  if media.fiat: debit public_fiat first
  if media.bank_claims: debit demand_claims by bank-id order
  if media.specie: debit public_specie last
  ```

- reject with `MoneyError::InsufficientFunds { available }` where `available`
  is accepted spendable, not aggregate spendable;
- be atomic: no balance mutation if the accepted media are insufficient;
- keep claim vectors sorted and use existing structured helpers;
- do not update global ledgers during public-to-public transfer; public fiat,
  claims, and specie are only moving between agents.

Do not use this API for:

- redemption;
- bank payment absorption;
- issuer payment absorption;
- bank/issuer debt repayment.

Those paths have separate accounting and remain out of scope.

### M3 Spot Execution

Update M3 spot-market execution so the active public spot tender policy is
available where `transfer_spendable()` is called.

One acceptable implementation shape:

```rust
pub struct ExecutedTrade {
    pub trade: Trade,
    pub payment: Option<MoneyComposition>,
}
```

- M1/M2/V2 `OrderBook::add_order()` can continue returning `Vec<Trade>`.
- M3 can use a new `OrderBook::add_order_m3_with_tender(...) ->
  Vec<ExecutedTrade>` or change `add_order_m3()` to return executions and adapt
  only its call sites.
- `apply_trade()` should return the payment composition for M3 trades.
- Existing `Trade` CSV/table output must remain unchanged.

Rules:

- before executing a M3 spot trade, require:

  ```text
  money_system.accepted_spendable_total(buyer, active_media) >= payment
  ```

- execute through `transfer_spendable_with_media()`;
- reconcile buyer and seller agent caches after transfer;
- skip the match if the transfer fails;
- do not partially fill a trade whose payment composition cannot settle.

### Bid Caps And Live Quote Invalidation

Update `Society` bid posting for M3:

```text
bid limit <= accepted free spendable after all reservations
```

Add a helper:

```rust
fn free_spot_tender_after_all_reserves(&self, agent: AgentId) -> Gold
```

For non-M3, keep current behavior.

For M3:

```text
accepted = money_system.accepted_spendable_total(agent, public_spot_tender.accepted_media())
free = accepted.saturating_sub(reserved_gold_all(agent))
```

Use this helper when:

- capping `ensure_bid()` limits;
- checking whether a bid order can be reserved;
- detecting `live_quote_changed()` for bid quotes.

Ask quotes are unchanged. Sellers can post asks according to their ordinary
value scales; the tender policy affects whether the buyer's payment can settle.

Do not change `Agent::reservation_bid_for_money()` in M11. It still performs
ordinal valuation in money units. M11 only caps executable bids by accepted
media. This keeps the policy layer separate from the acting man's value scale.

### Society State

Add to `Society`:

```rust
pub public_spot_tender: PublicSpotTender,
pub payment_audit: Vec<PaymentAuditRecord>,
```

Initialize:

```rust
public_spot_tender: PublicSpotTender::ParAll
```

Apply event:

```rust
EventKind::SetPublicSpotTender(policy) => {
    self.public_spot_tender = policy;
    self.cancel_changed_live_quotes();
}
```

The quote cancel is important when a scenario changes policy while old bids are
still live. If Rust borrow structure makes direct cancellation awkward inside
`apply_event_kind()`, set a boolean flag and cancel immediately after
`apply_events()` returns, before settlement/spot posting.

### Payment Audit Record

Add to `praxsim-core/src/record.rs`:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaymentKind {
    Spot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaymentAuditRecord {
    pub tick: u64,
    pub kind: PaymentKind,
    pub from: AgentId,
    pub to: AgentId,
    pub amount: Gold,
    pub public_fiat: Gold,
    pub demand_claims: Gold,
    pub public_specie: Gold,
    pub tender: PublicSpotTender,
}
```

For each executed M3 spot trade:

```text
amount = price * qty
public_fiat = composition.fiat
demand_claims = sum(composition.claims)
public_specie = composition.specie
tender = active public_spot_tender
```

Rows should be appended in execution order. The renderer may sort by
`(tick, from, to, kind)` only if needed for determinism, but preserving execution
order is preferable because the payment tape is an audit of actual matching.

### Report And CLI

Update `praxsim-core/src/report.rs`:

```rust
pub fn render_payment_tape(records: &[PaymentAuditRecord]) -> String
```

CSV header:

```text
tick,kind,from,to,amount,public_fiat,demand_claims,public_specie,tender
```

Kind strings:

```text
spot
```

Tender strings:

```text
par-all
specie-only
fiat-and-specie
```

Update `praxsim/src/main.rs`:

- add `--payment-tape`;
- allow it only for M3 scenarios;
- make it mutually exclusive with every existing tape:
  - `--tape`;
  - `--loan-tape`;
  - `--labor-tape`;
  - `--spot-tape`;
  - `--money-tape`;
  - `--bank-tape`;
  - `--redemption-tape`;
  - `--barter-tape`;
  - `--saleability-tape`;
- print `render_payment_tape(&society.payment_audit)`;
- add help examples for both M11 scenarios.

Do not change the main M3 CSV/table header. The proof lives in the payment tape
plus the existing money tape.

## Built-In Scenarios

Both new scenarios are M3, start from emerged gold, have one fiat issuer, no
bank, no demand claims, and no bank reserves.

### Shared Base

Prefer starting from `emerged_gold_fiat_displacement()` and changing the
name/scenario/events minimally, or factor a helper:

```rust
fn emerged_gold_fiat_print_base() -> MarketScenario
```

Shared properties:

```text
agents: emerged_gold_bridge_agents()
periods: 8
money: Designated(GOLD)
initial ScenarioName::regime() == SoundGold
starts_with_fiat_issuer() == true
project_lines == None
```

Shared tick-0 events, in order:

```rust
EventKind::SetRegime(Regime::Fiat)
EventKind::SetIssuerPolicy {
    issuer: IssuerId(1),
    policy: fiscal_issuer_policy(Gold(8)),
}
EventKind::FiatPrint {
    issuer: IssuerId(1),
    amount: Gold(8),
    route: CantillonRoute::Agents(vec![AgentId(7), AgentId(8)]),
}
```

Then append the tender event at tick 0:

```rust
EventKind::SetPublicSpotTender(...)
```

The tender event should come after `FiatPrint` for readability, but it only
needs to occur before spot posting. Since all events run before spot posting,
the ordering among the fiat print and tender event should not change balances.
Tests should still pin the full event order to avoid drift.

### `emerged-gold-fiat-refusal-control`

Purpose: fiat is printed on the emerged-gold bridge but public spot sellers do
not accept it.

Required metadata:

- `ScenarioName::EmergedGoldFiatRefusalControl`;
- CLI name: `emerged-gold-fiat-refusal-control`;
- description: "emerged-gold fiat issue with specie-only spot acceptance";
- `ScenarioKind::MarketM3`;
- initial `ScenarioName::regime() == Regime::SoundGold`;
- `starts_with_fiat_issuer() == true`;
- `project_lines() == ScenarioProjectLines::None`;
- no bank.

Required events:

```rust
SetRegime(Regime::Fiat)
SetIssuerPolicy { fiscal_enabled: true, credit_enabled: false, ... }
FiatPrint { amount: Gold(8), route: Agents([7, 8]) }
SetPublicSpotTender(PublicSpotTender::SpecieOnly)
```

Required behavior:

- M6 bridge prefix remains exact: 16 public specie across agents 1-10, zero
  stock gold;
- public fiat rises to `Gold(8)`;
- no bank, no demand claims, no fiduciary;
- TMS rises to `Gold(24)`;
- payment tape has no rows with `public_fiat > Gold::ZERO`;
- if first receivers trade, their payments are specie-only;
- aggregate public fiat remains `Gold(8)` through the run;
- money ledgers reconcile every tick;
- credit-disabled shadow removes the fiat print and has `public_fiat == 0`.

Do not require the same spot-trade count as the legal-tender scenario. The point
of the control is settlement composition, not a guaranteed quantity effect.

### `emerged-gold-fiat-legal-tender`

Purpose: the same fiat issue is accepted at par in public spot exchange, so fiat
settles trades before specie.

Required metadata:

- `ScenarioName::EmergedGoldFiatLegalTender`;
- CLI name: `emerged-gold-fiat-legal-tender`;
- description: "emerged-gold fiat issue with fiat legal-tender spot acceptance";
- `ScenarioKind::MarketM3`;
- initial `ScenarioName::regime() == Regime::SoundGold`;
- `starts_with_fiat_issuer() == true`;
- `project_lines() == ScenarioProjectLines::None`;
- no bank.

Required events:

```rust
SetRegime(Regime::Fiat)
SetIssuerPolicy { fiscal_enabled: true, credit_enabled: false, ... }
FiatPrint { amount: Gold(8), route: Agents([7, 8]) }
SetPublicSpotTender(PublicSpotTender::FiatAndSpecie)
```

Required behavior:

- M6 bridge prefix remains exact;
- public fiat rises to `Gold(8)`;
- no bank, no demand claims, no fiduciary;
- TMS rises to `Gold(24)`;
- payment tape has at least one row with `public_fiat > Gold::ZERO`;
- payment tape has no demand-claim payments;
- for a buyer who has both fiat and specie, fiat is used before specie;
- at least one first receiver retains more specie than in the refusal control
  after comparable early purchases, or the payment tape proves an early fiat
  payment where the payer still had public specie before the trade;
- aggregate public fiat remains `Gold(8)` unless later issuer repayment logic is
  explicitly involved, which it should not be in this scenario;
- credit-disabled shadow removes the fiat print, so legal tender alone does not
  create fiat payments.

### Relationship To Existing M7 Scenario

Keep `emerged-gold-fiat-displacement` unchanged. It remains the M7 historical
bridge result using the default `ParAll` policy.

Add one regression test proving:

```text
emerged-gold-fiat-displacement == emerged-gold-fiat-legal-tender
```

for the core early payment-composition claim, except for the explicit tender
policy field and any new payment-audit rows. If exact series equality is too
fragile because the new policy changes quote invalidation timing, assert the
important economics instead:

- same bridge prefix;
- same fiat issue;
- same first-receiver route;
- fiat is spent before first-receiver specie.

## Implementation Tasks

### 1. Add Tender Types

- Add `PublicSpotTender` and `AcceptedMedia`.
- Implement `Default`, `accepted_media()`, and small renderer helper names.
- Keep types `Copy`, `Eq`, and deterministic.

### 2. Add Media-Filtered Ledger Transfers

- Implement `accepted_spendable_total()`.
- Refactor `debit_plan()` into a helper that accepts `AcceptedMedia`.
- Implement `payment_composition_with_media()`.
- Implement `transfer_spendable_with_media()`.
- Re-express `transfer_spendable()` through `ParAll`.
- Add unit tests for:
  - `SpecieOnly` ignores fiat and claims;
  - `FiatAndSpecie` spends fiat before specie and ignores claims;
  - `ParAll` preserves current fiat -> claims -> specie order;
  - insufficient accepted media rejects without mutation.

### 3. Wire Society Policy Event

- Add `EventKind::SetPublicSpotTender`.
- Add `public_spot_tender` to `Society`.
- Initialize it to `ParAll`.
- Apply the event at tick start.
- Ensure live bid quotes are invalidated when policy changes.
- Preserve the event in shadow scenarios.

### 4. Route M3 Spot Settlement Through Tender Policy

- Pass active accepted media into M3 spot order execution.
- Use `transfer_spendable_with_media()` for M3 spot trades.
- Cap M3 spot bids by accepted free spendable after reservations.
- Keep M1/M2/V2 behavior unchanged.
- Keep labor, loan, and debt settlement behavior unchanged in M11.

### 5. Add Payment Audit Tape

- Add `PaymentKind` and `PaymentAuditRecord`.
- Record one payment row per executed M3 spot trade.
- Add `render_payment_tape()`.
- Add CLI `--payment-tape` with M3-only and one-tape enforcement.
- Add stable header tests.

### 6. Add Built-In Scenarios

Update `praxsim-core/src/scenario.rs`:

- add enum variants:
  - `EmergedGoldFiatRefusalControl`;
  - `EmergedGoldFiatLegalTender`;
- add `ScenarioInfo` rows;
- include both in `ScenarioName::kind()` as `MarketM3`;
- keep initial `ScenarioName::regime()` as `SoundGold`;
- include both in `starts_with_fiat_issuer()`;
- map both to `ScenarioProjectLines::None`;
- wire through `builtin_scenario()` panic arm and `builtin_market_scenario()`.

Update `praxsim-core/src/society.rs`:

- `banks_for_scenario()` remains unchanged; both scenarios have no bank.
- `issuers_for_scenario()` should return the fiat issuer for both scenarios via
  the existing `starts_with_fiat_issuer()` gate if that is how issuers are
  currently selected.

### 7. Update Test Matrices

- `praxsim-core/tests/m3_ledgers.rs`
  - `M3_SCENARIOS` 14 -> 16;
  - both new scenarios join the fiat branch;
  - expected regime after tick 0 is `Regime::Fiat`.

- `praxsim-core/tests/m3_invariants.rs`
  - include both in `money_ledgers_reconcile_every_tick`;
  - ensure stayed-sound-gold fiat assertions do not apply to them;
  - golden `FiatCreditExpansion` hash should remain unchanged.

### 8. Update Docs

- `README.md`
  - add scenario rows;
  - add a short "Emerged-gold tender acceptance" section;
  - add examples:

    ```bash
    cargo run -p praxsim -- run emerged-gold-fiat-refusal-control --payment-tape
    cargo run -p praxsim -- run emerged-gold-fiat-legal-tender --payment-tape
    cargo run -p praxsim -- run emerged-gold-fiat-legal-tender --money-tape
    ```

- `/home/master/p/plan.md`
  - add Phase 2F (M11) after M10;
  - state that M11 proves forced spot acceptance, not debt-discharge law;
  - move "legal-tender coercion" out of possible later phases, but leave
    "debt-discharge legal tender", "bank-claim legal tender", "endogenous
    panic/closure", "combined bank+fiat", "runtime V2->M3 bridge", and
    "population scaling/export-serde" in later phases.

## Tests

Add a new integration file:

```text
praxsim-core/tests/m11_tender_policy.rs
```

### Ledger Unit Tests

Add in `ledger.rs` tests:

- `specie_only_payment_ignores_fiat_and_claims`
  - agent holds `Gold(1)` specie, `Gold(2)` fiat, `Gold(3)` claims;
  - transfer `Gold(1)` with `SpecieOnly`;
  - assert composition is specie only and fiat/claims unchanged.

- `specie_only_payment_rejects_fiat_only_balance_without_mutation`
  - agent holds fiat but no specie;
  - transfer with `SpecieOnly`;
  - assert `InsufficientFunds.available == Gold::ZERO`;
  - assert all balances unchanged.

- `fiat_and_specie_payment_spends_fiat_before_specie`
  - agent holds fiat and specie;
  - transfer amount less than fiat;
  - assert composition is fiat only and specie unchanged.

- `fiat_and_specie_payment_ignores_bank_claims`
  - agent holds claims and specie but no fiat;
  - transfer with `FiatAndSpecie`;
  - assert claims are not used; specie is used.

- `par_all_payment_preserves_existing_order`
  - mirror the existing `money_transfer_preserves_composition` test;
  - assert fiat -> claims -> specie order still holds.

### Society Unit Tests

Add focused tests in `society.rs` if easier than integration setup:

- `set_public_spot_tender_event_updates_policy_without_money_mutation`
  - create M3 society;
  - snapshot money stock;
  - apply event;
  - assert policy changed and money stock unchanged.

- `m3_spot_bid_cap_uses_accepted_media`
  - buyer has fiat but no specie;
  - policy `SpecieOnly`;
  - ensure no executable bid is posted for a spot good.

- `m3_spot_trade_records_payment_composition`
  - simple two-agent M3 market;
  - policy `FiatAndSpecie`;
  - execute one spot trade;
  - assert one `PaymentAuditRecord` with fiat composition.

### Integration Tests

In `m11_tender_policy.rs`:

- `m11_scenarios_preserve_m6_bridge_prefix`
  - same bridge-prefix assertion pattern as M10.

- `m11_scenarios_have_issuer_no_bank_no_claims`
  - both have exactly one issuer and no bank;
  - no demand claims, no fiduciary, no bank reserves.

- `m11_scenarios_share_same_fiat_print`
  - event route and amount are identical:
    `Gold(8)` to `[AgentId(7), AgentId(8)]`.

- `refusal_control_prints_fiat_but_uses_no_fiat_in_spot_payments`
  - run with payment audit enabled;
  - assert final/each M3 record has public fiat `Gold(8)`;
  - assert all payment rows have `public_fiat == Gold::ZERO`;
  - assert payment rows, if any, have tender `SpecieOnly`.

- `legal_tender_spends_fiat_before_specie`
  - run with payment and money audit enabled;
  - assert at least one payment row has `public_fiat > Gold::ZERO`;
  - assert all payment rows have `demand_claims == Gold::ZERO`;
  - assert tender is `FiatAndSpecie`;
  - for at least one first receiver, public fiat falls before public specie
    falls, or public specie remains equal to pre-trade while fiat payment row
    exists.

- `legal_tender_differs_from_refusal_only_by_acceptance_path`
  - compare bridge prefix, fiat issue amount, issuer policy, and no-bank state;
  - assert refusal has zero fiat payment volume;
  - assert legal tender has positive fiat payment volume.

- `m11_shadow_removes_fiat_print_but_preserves_tender_policy`
  - run credit-disabled shadow for both;
  - assert public fiat zero;
  - assert no fiat payment rows;
  - assert records still show the intended regime event if `SetRegime(Fiat)` is
    preserved or document why the shadow strips it. Prefer preserving regime.

### CLI Tests

Update `praxsim/src/main.rs` tests:

- scenario list includes both new names and descriptions;
- `--payment-tape` works for both new scenarios;
- `--payment-tape` rejects V2 and non-M3 scenarios with the existing M3 audit
  tape error style;
- `--payment-tape` is mutually exclusive with every other tape flag;
- payment tape header is stable.

## Acceptance Checklist

Before handing off:

```bash
cargo fmt --check
cargo clippy -- -D warnings
cargo test
cargo run -q -p praxsim -- run emerged-gold-fiat-refusal-control --payment-tape
cargo run -q -p praxsim -- run emerged-gold-fiat-legal-tender --payment-tape
cargo run -q -p praxsim -- run emerged-gold-fiat-legal-tender --money-tape
```

Expected manual audit:

- refusal-control payment tape has header and zero fiat payment volume;
- legal-tender payment tape has positive fiat payment volume;
- legal-tender money tape shows public fiat moving between agents while total
  public fiat remains `Gold(8)`;
- no M3 ledger invariant fails;
- `FiatCreditExpansion` golden hash remains unchanged.

## Handoff Notes

1. Do not rename the existing M7 `emerged-gold-fiat-displacement` scenario. M11
   adds explicit-policy comparisons; it does not rewrite old history.
2. Keep `Agent.gold` as nominal par spendable cache. Introduce accepted-media
   caps at spot execution/posting boundaries instead of reinterpreting every
   value-scale method.
3. Keep debt settlement out of scope. If tests start failing in debt paths, the
   implementation probably routed tender policy too broadly.
4. Keep demand claims out of `FiatAndSpecie`. Bank-note legal tender after
   suspension is a separate milestone that should build on M10 redemption plus
   this M11 policy framework.
5. Treat payment audit as the source of proof. Money-audit deltas are useful
   supporting evidence, but the acceptance claim should not depend on inferring
   media composition after the fact.
