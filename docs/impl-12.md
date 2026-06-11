# Implementation Spec 12: M10 Demand-Claim Redemption And Bank Runs

## Purpose

M9 proved the reserve-ratio leash on an emerged-gold bank and showed that
suspending convertibility cuts that lending-capacity leash. It deliberately did
not model depositors asking for specie. That is now the sharpest missing step.

M10 adds explicit demand-claim redemption requests and a minimal deterministic
bank-run queue:

1. `emerged-gold-redemption-run`
2. `emerged-gold-suspended-redemption`

The first scenario keeps convertibility active and lets all public holders of a
bank's demand claims request specie. The bank honors requests in deterministic
agent-id order until reserves are exhausted; remaining requests fail because the
bank lacks reserves.

The second scenario uses the same bridge, cohort, bank, and claim stock, but
suspends convertibility before the requests. Requests are recorded and refused
because redemption is suspended; bank reserves remain inside the bank.

The claim becomes testable:

> Fractional demand claims are not the same thing as specie. When claim holders
> redeem under convertibility, limited reserves determine how many claims can be
> paid in specie. When convertibility is suspended, the same claims remain
> spendable in the existing payment system but cannot be redeemed for specie.

This is still not a legal-tender or Gresham milestone. M10 models voluntary
redemption requests and bank reserve exhaustion/refusal. It does not force
agents to accept bank claims, impose legal-tender rules, seize specie, or add a
political bank-closure reaction beyond the scenario's explicit suspension event.

## Review Addenda (patched before implementation, 2026-06-08)

These refine the spec after a code review; they OVERRIDE anything below that conflicts.

1. **Single rb-lite phase.** M9-shaped: same bridge + M8 cohort + M9 `reserve_leashed_bank()`
   (verified at society.rs:4302), a new `RedeemDemandClaims` event + handler in
   `apply_event_kind` (events apply in vector order), a narrow ledger method, an audit
   tape, and two scenarios. Every referenced API exists (`Bank::retire_redeemed_claim`/
   `debit_reserves`/`retire_demand_deposit`; `AgentMoneyBalance.demand_claims:
   Vec<(BankId,Gold)>`; `money_ledgers_reconcile` → `invariants_hold_with_banks`).
2. **The accounting invariant is THE risk (the spec's own handoff note).**
   `redeem_demand_claim_for_specie` is a reserve→public-specie transfer:
   `public_specie += H; bank_reserves -= H; demand_claims -= H`. Both `commodity_base`
   (= agent gold + bank reserves, per `from_agents_with_bank_reserves`) AND `tms`
   (= specie + fiat + claims; specie up H and claims down H net to zero) are UNCHANGED —
   redemption is a money-composition change, not money creation/destruction. NEVER call
   `credit_specie`/`debit_specie` (they move `commodity_base`). Stage base+claims+balance,
   commit atomically, reconcile via `invariants_hold_with_banks` every tick.
3. **The arithmetic is pinned by the verified M9 prefix.** The M9 control drives demand
   deposits to exactly `Gold(4)` by tick 3 against `Gold(2)` reserves (confirmed: the
   bank tape reads deposits 1,2,3,4). So the redemption-run (route AllClaimHolders, all
   4 claims requested) honors `Gold(2)` and fails `Gold(2)`, reserves → 0, claims 4 → 2,
   public specie += 2; the suspended-redemption honors 0, fails 4, reserves stay 2,
   claims stay 4. The pre-redemption prefix MUST be byte-equal to
   `emerged-gold-reserve-leash-control` through tick 3 (a test pins it).
4. **Event order at tick 4 is load-bearing** (events apply in vector order before the
   loan phase): the suspended scenario must list `SetRegime(Suspended)` +
   `SetBankConvertibility(false)` + `StopBankCredit` BEFORE `RedeemDemandClaims`, so the
   redeem handler sees `convertible == false` → every row `Suspended`, no mutation. The
   redemption-run fires the redeem event at tick-4 start, exhausting reserves before the
   loan phase, so the cap-0 loan phase issues no new credit that tick.
5. **`--redemption-tape` joins the existing "only one tape may be selected" set** and is
   M3-only. **Matrix**: `m3_ledgers.rs` `M3_SCENARIOS` 12→14 with `expected_regime_for_tick`
   arms (redemption-run → `FractionalConvertible` post tick-0; suspended-redemption
   mirroring the legacy suspension, `tick >= 4` → `SuspendedConvertibility`), both joining
   the fractional/suspended branch + `money_ledgers_reconcile_every_tick`. The M3 golden
   constant `0x27c2_820c_7db0_795a` stays put (the proof lives in the audit tape, not new
   M3 columns).

## Current Code Review

The current M9 code has the right primitives but no redemption surface.

- `praxsim-core/src/scenario.rs`
  - `emerged_gold_reserve_leash_control()` already creates the exact M10 base:
    the M6 bridge prefix, the M8 fractional add-on cohort, tick-0
    `FractionalConvertible`, reserve ratio `ReserveRatioBps(5_000)`, and bank
    policy `Gold(1)` per tick.
  - `emerged_gold_suspension_of_convertibility()` proves the suspension event
    and widened credit path, but M10 should not clone its widened-credit behavior
    if the goal is redemption isolation.
  - Event order is vector order inside `Society::apply_events()`. This matters:
    in the suspended redemption scenario, `SetRegime`, `SetBankConvertibility`,
    and `StopBankCredit` must run before the redemption event.

- `praxsim-core/src/bank.rs`
  - `Bank::debit_reserves()`, `Bank::retire_demand_deposit()`, and
    `Bank::retire_redeemed_claim()` already provide the bank-side state changes.
  - `retire_redeemed_claim()` reduces demand deposits and the bank's
    `fiduciary_issued` counter by the redeemed amount up to outstanding
    fiduciary issue. Pair it with `debit_reserves()` for specie redemption.
  - Do not change `fiduciary_lend_capacity_after_tick_issuance()`. M10 is about
    claim redemption, not lending capacity.

- `praxsim-core/src/ledger.rs`
  - `MoneySystem` stores per-agent demand claims by bank in
    `AgentMoneyBalance::demand_claims`.
  - The existing `transfer_spendable()` payment path spends fiat first, then
    claims, then public specie. M10 should leave this untouched.
  - `MoneySystem::absorb_bank_payment()` and the interbank repayment path retire
    claims when claims are paid to a bank, but there is no public API for a
    depositor redeeming a demand claim for specie.
  - Important: `credit_specie()` increases `commodity_base`. It must not be used
    to pay redemption out of bank reserves. Redemption is a reserve-to-public
    transfer inside the existing commodity base:

    ```text
    public_specie += honored
    bank_reserves -= honored
    demand_claims -= honored
    commodity_base unchanged
    ```

- `praxsim-core/src/timemarket.rs`
  - Bank-debt settlement already stages money and bank mutations before commit.
    M10 should use the same staged/atomic style for each redemption request.
  - The helper `bank_payment_claim_limits()` limits foreign-bank claim use by
    reserves. That is related but not a redemption queue; do not overload it.

- `praxsim-core/src/society.rs`
  - `apply_event_kind()` is the correct place for a scenario-driven redemption
    event.
  - `money_ledgers_reconcile()` already checks `MoneySystem` against bank
    reserves. New redemption mutations must preserve this invariant every tick.
  - `banks_for_scenario()` already has `reserve_leashed_bank()` with `Gold(2)`
    reserves for M9. Reuse this profile for both M10 scenarios.

- `praxsim-core/src/record.rs` and `report.rs`
  - Existing M3 records do not need new columns for M10 if the redemption proof
    is carried by a dedicated audit tape plus existing money/bank tapes.
  - Add a `RedemptionAuditRecord` and a CLI `--redemption-tape` instead of
    changing the main M3 table/CSV. This keeps the M3 golden hash and existing
    headers stable unless an implementation detail truly requires otherwise.

- `praxsim-core/src/shadow.rs`
  - The credit-disabled shadow preserves unknown/non-credit events by default.
    Once the new redemption event exists, it should be preserved.
  - In the shadow replay there should be no bank-created claims, so the built-in
    `AllClaimHolders` redemption route should produce no honored redemption and
    no money mutation.

## Milestone Boundary

M10 includes:

- explicit demand-claim redemption events;
- deterministic bank-run ordering over public claim holders;
- bank-reserve-to-public-specie redemption accounting;
- a redemption audit tape;
- two new built-in M3 scenarios:
  - `emerged-gold-redemption-run`;
  - `emerged-gold-suspended-redemption`;
- tests proving reserve exhaustion under convertibility;
- tests proving suspended redemption refuses the same request without touching
  bank reserves;
- README, `plan.md`, CLI help, scenario listing, tape, and matrix updates.

M10 excludes:

- no legal tender;
- no forced acceptance of unredeemable bank claims;
- no depositor panic decision model; the run queue is scenario-driven;
- no endogenous bank closure or policy reaction after reserve exhaustion;
- no fiat issuer and no fiat printing in the new scenarios;
- no combined bank+fiat scenario;
- no runtime V2-to-M3 bridge;
- no population scaling or `export-serde`;
- no changes to M8/M9 scenario behavior.

## Domain Semantics

### Demand Claim

A demand claim is a spendable bank note/deposit held by a non-bank agent. In the
current ledger it is represented as:

```rust
AgentMoneyBalance {
    demand_claims: Vec<(BankId, Gold)>,
    ..
}
```

Claims remain spendable in the existing payment order unless a later legal-tender
or market-acceptance milestone changes that. M10 only adds the right to ask the
issuing bank for specie.

### Redemption Under Convertibility

For one agent and one bank:

```text
requested = min(agent_claim_on_bank, max_per_agent_or_all)
honored = min(requested, bank.reserves)
failed = requested - honored
```

If `bank.convertible == true` and `society.regime != SuspendedConvertibility`,
the bank honors `honored` units. Honored redemption must atomically:

- remove `honored` demand claims from the agent for that bank;
- reduce global `ClaimsLedger.demand_claims` by `honored`;
- reduce `BaseLedger.bank_reserves` by `honored`;
- increase the same agent's `public_specie` by `honored`;
- reduce `Bank.demand_deposits` by `honored`;
- reduce `Bank.reserves` by `honored`;
- update/refresh fiduciary counters;
- leave `BaseLedger.commodity_base` unchanged;
- reconcile the agent's cached `Agent.gold` to the new spendable total.

Partial redemption is valid. If a holder requests `Gold(3)` and only `Gold(1)`
reserve remains, record `honored = Gold(1)` and `failed = Gold(2)`.

### Refusal Under Suspension

If `bank.convertible == false` or `society.regime == SuspendedConvertibility`,
redemption is refused before any reserve check:

```text
honored = 0
failed = requested
outcome = Suspended
```

No ledger or bank balance changes. This is the M10 model of suspended
redemption. It is not yet a legal-tender rule.

### Reserve Exhaustion

If the bank is convertible but reserves are insufficient:

```text
honored = bank.reserves
failed = requested - honored
outcome = ReserveExhausted or PartiallyHonored
```

Do not automatically set `bank.convertible = false`. M10 records the failure
and leaves policy reaction to explicit scenario events or later milestones.

### Deterministic Queue

For a bank-run route over all holders:

- collect public holders with positive demand claims on the target bank;
- sort by `AgentId`;
- each holder requests all held claims unless `max_per_agent` is set;
- process one holder at a time in sorted order;
- after reserves hit zero, remaining holders get failed redemption rows.

This gives a reproducible bank run without adding a panic psychology model.

## Data Model And APIs

### Scenario Event

Update `praxsim-core/src/scenario.rs`:

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RedemptionRoute {
    Agents(Vec<AgentId>),
    AllClaimHolders,
}

pub enum EventKind {
    ...
    RedeemDemandClaims {
        bank: BankId,
        route: RedemptionRoute,
        max_per_agent: Option<Gold>,
    },
}
```

Rules:

- `AllClaimHolders` is for built-in bank-run scenarios and should skip agents
  with zero claims.
- `Agents` is for targeted tests/future scenarios; if an agent has no claim,
  record a `NoClaim` row only if the route explicitly named that agent.
- `max_per_agent == None` means request all held claims.
- `max_per_agent == Some(Gold::ZERO)` is valid but should produce no mutation.

### Redemption Audit Record

Add to `praxsim-core/src/record.rs`:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RedemptionOutcome {
    Honored,
    PartiallyHonored,
    ReserveExhausted,
    Suspended,
    NoClaim,
    BankMissing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RedemptionAuditRecord {
    pub tick: u64,
    pub bank: BankId,
    pub agent: AgentId,
    pub requested: Gold,
    pub honored: Gold,
    pub failed: Gold,
    pub outcome: RedemptionOutcome,
}
```

Outcome guidance:

- `Honored`: `requested > 0`, `honored == requested`.
- `PartiallyHonored`: `honored > 0`, `failed > 0`.
- `ReserveExhausted`: `honored == 0`, `failed > 0`, bank was convertible but
  reserves were zero.
- `Suspended`: bank or regime blocked redemption.
- `NoClaim`: explicit named agent had no claim to redeem.
- `BankMissing`: explicit event references a bank not present in the society.

Add `pub redemption_audit: Vec<RedemptionAuditRecord>` to `Society`.

### Ledger API

Add a narrow public method to `MoneySystem`:

```rust
pub fn redeem_demand_claim_for_specie(
    &mut self,
    agent: AgentId,
    bank: BankId,
    amount: Gold,
) -> Result<(), MoneyError>
```

Semantics:

- remove exactly `amount` of that bank's claims from the agent;
- decrement `claims.demand_claims` by `amount`;
- decrement `base.bank_reserves` by `amount`;
- increment the agent's `public_specie` by `amount`;
- refresh fiduciary;
- leave `base.commodity_base` unchanged;
- reject if the agent does not hold enough claim;
- reject if aggregate `base.bank_reserves < amount`;
- be atomic: no partial mutation on error.

Add helper APIs if useful:

```rust
pub fn demand_claim_on(&self, agent: AgentId, bank: BankId) -> Gold
pub fn demand_claim_holders(&self, bank: BankId) -> Vec<(AgentId, Gold)>
```

Do not expose mutable balances directly.

### Society Handler

Add to `Society::apply_event_kind()`:

```rust
EventKind::RedeemDemandClaims {
    bank,
    route,
    max_per_agent,
} => self.apply_redemption_event(bank, &route, max_per_agent),
```

`apply_redemption_event()` should:

1. require an M3 money system; if none, record no mutation;
2. resolve the deterministic requester list;
3. for each requester, compute `requested`;
4. if the bank is missing, emit `BankMissing`;
5. if no claim exists for an explicitly named requester, emit `NoClaim`;
6. if suspended or non-convertible, emit `Suspended` with no mutation;
7. otherwise stage `MoneySystem` and `Bank` mutations for the honored amount;
8. commit staged state only if all money and bank updates succeed;
9. reconcile the requesting agent's cached gold after each committed redemption;
10. push a `RedemptionAuditRecord` for every nonzero request or explicit failure.

Use one-request-at-a-time staging. A later request should see reserves left after
earlier requests.

## Built-In Scenarios

Both scenarios are M3, no issuer, no fiat, and use the M9 reserve-leashed bank.

### Shared Base

Reuse the M9 fractional base:

```rust
emerged_gold_bridge_agents()
organic_credit_pair(100)
project_cluster(120, 6, 7, 6, Gold(2))
reserve_leashed_bank() // Gold(2) reserves
```

The shared tick-0 events are:

```rust
SetRegime(Regime::FractionalConvertible)
SetReserveRatio { bank: BankId(1), ratio: ReserveRatioBps(5_000) }
SetBankCreditPolicy { bank: BankId(1), policy: standard_bank_credit_policy(Gold(1)) }
```

By the end of tick 3, the bank should have:

```text
reserves = Gold(2)
demand_deposits = Gold(4)
reserve cap = Gold(4)
```

Keep this pre-redemption prefix byte-for-byte equal to the M9
`emerged-gold-reserve-leash-control` path through tick 3.

### `emerged-gold-redemption-run`

Purpose: a convertible bank run that exhausts bank reserves.

Required metadata:

- `ScenarioName::EmergedGoldRedemptionRun`;
- CLI name: `emerged-gold-redemption-run`;
- description: "emerged-gold bank run where demand-claim redemption exhausts reserves";
- `ScenarioKind::MarketM3`;
- initial `ScenarioName::regime() == Regime::SoundGold`;
- no issuer;
- `ScenarioProjectLines::BorrowToBuild`;
- `MarketMoneyConfig::Designated(DesignatedMoney { good: GOLD })`;
- periods: at least 5.

Required events:

1. tick 0 fractional setup from the shared base;
2. tick 4:

```rust
EventKind::RedeemDemandClaims {
    bank: BankId(1),
    route: RedemptionRoute::AllClaimHolders,
    max_per_agent: None,
}
```

Required behavior:

- records before tick 4 match the M9 reserve-leash control through tick 3;
- at tick 4, total requested is `Gold(4)`;
- total honored is `Gold(2)`;
- total failed is `Gold(2)`;
- bank reserves fall to `Gold::ZERO`;
- demand claims fall from `Gold(4)` to `Gold(2)`;
- public specie rises by `Gold(2)`;
- `commodity_base` is unchanged;
- public fiat remains zero;
- no issuer exists;
- no new bank credit is issued after reserves are exhausted because convertible
  capacity is zero.

### `emerged-gold-suspended-redemption`

Purpose: the same claim holders request specie after convertibility is suspended.
The bank refuses redemption and keeps reserves.

Required metadata:

- `ScenarioName::EmergedGoldSuspendedRedemption`;
- CLI name: `emerged-gold-suspended-redemption`;
- description: "emerged-gold suspended redemption refuses demand-claim conversion";
- `ScenarioKind::MarketM3`;
- initial `ScenarioName::regime() == Regime::SoundGold`;
- no issuer;
- `ScenarioProjectLines::BorrowToBuild`;
- `MarketMoneyConfig::Designated(DesignatedMoney { good: GOLD })`;
- periods: at least 5.

Required events:

1. tick 0 fractional setup from the shared base;
2. tick 4 `SetRegime(Regime::SuspendedConvertibility)`;
3. tick 4 `SetBankConvertibility { bank: BankId(1), convertible: false }`;
4. tick 4 `StopBankCredit { bank: BankId(1) }`;
5. tick 4 `RedeemDemandClaims { bank: BankId(1), route: RedemptionRoute::AllClaimHolders, max_per_agent: None }`.

The event order above is load-bearing. Stop bank credit before the loan phase so
this scenario isolates redemption refusal rather than adding another M9 credit
expansion.

Required behavior:

- records before tick 4 match `emerged-gold-redemption-run` through tick 3;
- tick 4 record is `Regime::SuspendedConvertibility`;
- all redemption rows at tick 4 have `outcome == Suspended`;
- total requested is `Gold(4)`;
- total honored is `Gold::ZERO`;
- total failed is `Gold(4)`;
- bank reserves remain `Gold(2)`;
- demand claims remain `Gold(4)`;
- public specie does not rise from redemption;
- no bank credit is issued at tick 4;
- public fiat remains zero;
- no issuer exists.

## Implementation Tasks

### 1. Scenario Wiring

Update `praxsim-core/src/scenario.rs`:

- add `RedemptionRoute`;
- add `EventKind::RedeemDemandClaims`;
- add enum variants:
  - `EmergedGoldRedemptionRun`;
  - `EmergedGoldSuspendedRedemption`;
- add `ScenarioInfo` rows for both names;
- include both in `ScenarioName::kind()` as `MarketM3`;
- keep both in `ScenarioName::regime()` as initial `SoundGold`;
- keep both out of `starts_with_fiat_issuer()`;
- map both to `ScenarioProjectLines::BorrowToBuild`;
- wire both through `builtin_scenario()` panic arm and
  `builtin_market_scenario()`.

### 2. Shared Constructors

Add constructors near the M9 constructors:

```rust
fn emerged_gold_redemption_run() -> MarketScenario
fn emerged_gold_suspended_redemption() -> MarketScenario
```

Prefer starting from `emerged_gold_reserve_leash_control()` and changing the
name/scenario/events. Set `periods = 5` unless tests show the tick-4 event needs
one additional record.

Do not clone legacy `suspension_of_convertibility()`.

### 3. Bank Factory

Update `banks_for_scenario()` in `society.rs`:

- return `reserve_leashed_bank()` for:
  - `EmergedGoldRedemptionRun`;
  - `EmergedGoldSuspendedRedemption`.

Keep `issuers_for_scenario()` unchanged.

### 4. Ledger Redemption API

Implement `MoneySystem::redeem_demand_claim_for_specie()` and read-only claim
holder helpers.

Implementation warning:

- do not call `credit_specie()` for redemption;
- do not call `debit_specie()` for bank reserves;
- do not mutate `commodity_base`;
- stage the balance, claims ledger, and base ledger first, then commit.

Add private helpers if needed:

```rust
fn checked_remove_claim(...)
fn claim_amount(...)
```

Prefer structured claim manipulation over ad hoc vector indexing in `society.rs`.

### 5. Society Redemption Handler

Implement `apply_redemption_event()` in `society.rs`.

Keep it independent of the loan market and project logic. It should only touch:

- `self.money_system`;
- `self.banks`;
- `self.agents` cached money total for affected agents;
- `self.redemption_audit`.

Do not add a `run_m3_tick()` special case beyond the event handler.

### 6. Reporting And CLI

Update `praxsim-core/src/report.rs`:

```rust
pub fn render_redemption_tape(records: &[RedemptionAuditRecord]) -> String
```

CSV header:

```text
tick,bank,agent,requested,honored,failed,outcome
```

Outcome strings:

```text
honored
partial
reserve-exhausted
suspended
no-claim
bank-missing
```

Update `praxsim/src/main.rs`:

- add `--redemption-tape`;
- allow it only for M3 scenarios;
- make it mutually exclusive with `--tape`, `--loan-tape`, `--labor-tape`,
  `--spot-tape`, `--money-tape`, `--bank-tape`, `--barter-tape`, and
  `--saleability-tape`;
- print `render_redemption_tape(&society.redemption_audit)`;
- add help examples for both M10 scenarios.

Do not change the main M3 CSV/table headers unless required.

### 7. Shadow Behavior

`credit_disabled_scenario()` should preserve redemption events. With
`AllClaimHolders`, the credit-disabled shadow should have no demand claims and
therefore no redemption rows or only zero/no-claim rows if an explicit route is
used in a test.

Add tests to ensure the shadow:

- disables bank credit;
- does not fabricate demand claims;
- does not move reserves through redemption when no claims exist;
- still preserves `SetRegime(SuspendedConvertibility)` for the suspended
  redemption scenario.

## Tests

Add a new integration test file:

```text
praxsim-core/tests/m10_redemption_run.rs
```

### Ledger Unit Tests

Add in `ledger.rs` tests:

- `redeem_claim_for_specie_preserves_commodity_base`
  - create one agent with a demand claim and one bank reserve;
  - redeem `Gold(1)`;
  - assert public specie rises by 1, demand claims fall by 1, bank reserves fall
    by 1, and commodity base is unchanged.

- `redeem_claim_for_specie_rejects_missing_claim_without_mutation`
  - attempt to redeem a claim the agent does not hold;
  - assert balances, ledgers, and commodity base are unchanged.

- `redeem_claim_for_specie_rejects_insufficient_aggregate_reserves`
  - claim exists but `base.bank_reserves` is zero;
  - assert no mutation.

- `demand_claim_holders_are_agent_id_ordered`
  - create claims across unsorted agents;
  - assert helper returns sorted `AgentId` order.

### Society Unit Tests

Add in `society.rs` tests or the M10 integration file:

- `redemption_event_honors_until_reserves_exhausted`
  - setup a small M3 society with one bank, two claim holders, and one reserve;
  - apply `RedeemDemandClaims(AllClaimHolders)`;
  - assert first holder is honored first by agent id;
  - assert later holder fails once reserves are zero;
  - assert ledgers reconcile.

- `suspended_redemption_event_records_refusal_without_mutation`
  - same setup, but `regime = SuspendedConvertibility` or bank
    `convertible = false`;
  - assert requested > 0, honored == 0, failed == requested;
  - assert reserves and demand claims unchanged.

### Built-In Scenario Tests

- `m10_scenarios_preserve_m6_bridge_prefix`
  - for both M10 scenarios, compare agents 1-10 against
    `emerged_gold_bridge_agents()`;
  - assert bridge gold is `Gold(16)`;
  - assert bridge `stock[GOLD] == 0`;
  - assert all add-on IDs are `> 10`.

- `m10_scenarios_have_bank_no_issuer_no_fiat`
  - one bank;
  - initial bank reserves `Gold(2)`;
  - no issuer;
  - every M3 record has zero public fiat, zero fiat credit, and zero fiscal
    issue.

- `redemption_run_matches_m9_prefix_until_run_tick`
  - run `emerged-gold-reserve-leash-control` and
    `emerged-gold-redemption-run`;
  - compare M3 records through tick 3;
  - compare bank audit rows through tick 3.

- `redemption_run_exhausts_reserves_under_convertibility`
  - enable bank audit;
  - run `emerged-gold-redemption-run`;
  - assert total redemption requested `Gold(4)`;
  - assert total honored `Gold(2)`;
  - assert total failed `Gold(2)`;
  - assert at least one `PartiallyHonored` or `ReserveExhausted` row exists;
  - assert final bank reserves `Gold::ZERO`;
  - assert final demand claims `Gold(2)`;
  - assert final public specie is pre-run public specie + `Gold(2)`;
  - assert money ledgers reconcile every tick.

- `suspended_redemption_refuses_same_requests`
  - run `emerged-gold-suspended-redemption`;
  - assert total requested `Gold(4)`;
  - assert total honored `Gold::ZERO`;
  - assert total failed `Gold(4)`;
  - assert every redemption row outcome is `Suspended`;
  - assert final bank reserves `Gold(2)`;
  - assert final demand claims `Gold(4)`;
  - assert tick 4 regime is `SuspendedConvertibility`;
  - assert bank policy is disabled at tick 4.

- `redemption_and_suspension_diverge_only_at_run_tick`
  - compare the two M10 scenarios through tick 3;
  - at tick 4 assert:
    - redemption-run public specie > suspended public specie;
    - redemption-run bank reserves < suspended bank reserves;
    - redemption-run demand claims < suspended demand claims.

- `redemption_shadow_has_no_claims_to_redeem`
  - run `credit_disabled_scenario()` for both M10 scenarios;
  - assert bank credit is zero;
  - assert demand claims are zero;
  - assert no honored redemption occurs;
  - for suspended redemption, assert the shadow still records suspended regime
    at tick 4.

### Existing Matrix Updates

Update `praxsim-core/tests/m3_ledgers.rs`:

- grow `M3_SCENARIOS` from 12 to 14;
- include both M10 scenarios in the banked/fractional branch;
- expected regimes:
  - `EmergedGoldRedemptionRun`: `FractionalConvertible` after tick 0;
  - `EmergedGoldSuspendedRedemption`: `FractionalConvertible` before tick 4,
    `SuspendedConvertibility` from tick 4 onward.

Update `praxsim-core/tests/m3_invariants.rs`:

- include both M10 scenarios in `money_ledgers_reconcile_every_tick`;
- add a targeted invariant:
  `redemption_run_exposes_reserve_shortfall_without_fiat`.

Do not change `golden_m3_series_is_stable` unless a shared behavior change is
deliberately accepted and documented.

## CLI And Docs

Update `praxsim/src/main.rs` tests:

- `help_text()` includes `--redemption-tape`;
- `help_text()` and `scenarios_text()` include both M10 scenarios;
- `run emerged-gold-redemption-run --redemption-tape` emits the stable
  redemption CSV header and rows with honored plus failed amounts;
- `run emerged-gold-suspended-redemption --redemption-tape` emits rows with
  `outcome=suspended`;
- `run emerged-gold-redemption-run --bank-tape` shows reserves falling to zero;
- `run emerged-gold-suspended-redemption --bank-tape` shows reserves retained;
- `run emerged-gold-redemption-run -f table` still uses the existing M3 table;
- reject `--redemption-tape` for non-M3 scenarios;
- reject `--redemption-tape` combined with any other tape flag.

Update `/home/master/p/praxsim/README.md`:

- add M10 to the milestone list;
- add both M10 scenarios to the M3 scenario table;
- add an "Emerged-gold redemption runs" subsection after the M9 section;
- state:
  - M10 models redemption requests from demand-claim holders;
  - honored redemption transfers bank reserves to public specie without changing
    commodity base;
  - failed redemption exposes reserve exhaustion;
  - suspended redemption refuses conversion but does not yet model legal tender
    or forced acceptance.

Update `/home/master/p/plan.md`:

- mark M10 implemented once code lands;
- move "actual redemption-request queues / bank-run dynamics" out of possible
  later phases;
- keep legal-tender coercion, combined bank+fiat, runtime V2-to-M3 bridge, and
  population/export scaling in possible later phases.

## Acceptance Criteria

M10 is complete when:

- both M10 scenario names appear in `prax scenarios`;
- both run through the M3 path;
- both preserve the exact M6 bridge prefix;
- both use the M9 reserve-leashed bank and have no issuer/fiat;
- `--redemption-tape` exists and is M3-only;
- the convertible redemption-run scenario requests `Gold(4)`, honors `Gold(2)`,
  and fails `Gold(2)`;
- honored redemption moves bank reserves to public specie without changing
  commodity base;
- the suspended redemption scenario requests the same `Gold(4)`, honors zero,
  fails `Gold(4)`, and keeps reserves in the bank;
- ledgers reconcile every tick in both scenarios;
- the credit-disabled shadow does not fabricate redemption;
- all existing M6, M7, M8, and M9 tests remain green;
- the existing M3 golden hash remains unchanged unless explicitly documented.

## Verification Commands

Run from `/home/master/p/praxsim`:

```bash
cargo fmt --all
cargo test
cargo clippy -- -D warnings
cargo run -p praxsim -- scenarios
cargo run -p praxsim -- run emerged-gold-redemption-run -f table
cargo run -p praxsim -- run emerged-gold-redemption-run --bank-tape
cargo run -p praxsim -- run emerged-gold-redemption-run --money-tape
cargo run -p praxsim -- run emerged-gold-redemption-run --redemption-tape
cargo run -p praxsim -- run emerged-gold-suspended-redemption -f table
cargo run -p praxsim -- run emerged-gold-suspended-redemption --bank-tape
cargo run -p praxsim -- run emerged-gold-suspended-redemption --money-tape
cargo run -p praxsim -- run emerged-gold-suspended-redemption --redemption-tape
cargo run -p praxsim -- run emerged-gold-reserve-leash-control --bank-tape
cargo run -p praxsim -- run emerged-gold-suspension-of-convertibility --bank-tape
```

Manual checks:

- redemption run tape totals: requested 4, honored 2, failed 2;
- suspended redemption tape totals: requested 4, honored 0, failed 4;
- redemption run money tape: public specie rises by 2 and demand claims fall by
  2 at the run tick;
- suspended redemption money tape: claims remain claims and reserves remain
  bank reserves;
- no public fiat appears in either scenario.

## Handoff Notes

The main implementation risk is accounting. A redemption is not new gold
production. It must not call `credit_specie()` because that would increase
`commodity_base`. Add a dedicated reserve-to-public transfer in `MoneySystem`
and test it before wiring scenarios.

Keep the scope narrow. M10 should say "the bank could not redeem all claims" or
"the bank refused redemption under suspended convertibility." It should not say
"legal tender forced people to accept claims" or "depositors panicked
endogenously." Those are later milestones.
