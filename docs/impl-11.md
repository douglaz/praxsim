# Implementation Spec 11: M9 Emerged-Gold Suspension And Reserve Leash

## Purpose

M8 connected the M6 emerged-gold bridge to bank fiduciary credit and fiat-credit
ABCT. The next useful milestone is the missing middle of the historical ladder:
fractional banking while redemption still leashes credit, followed by suspension
of convertibility where that leash is cut and bank credit widens.

M9 should add an emerged-gold suspension-of-convertibility scenario, but not as a
thin clone of the legacy `suspension-of-convertibility`. The legacy scenario
widens bank credit at tick 4, but it starts from arbitrary gold, uses
zero-reserve-ratio credit, and does not prove that convertibility/reserves were
the binding constraint before suspension.

M9 should therefore add two scenarios:

1. `emerged-gold-reserve-leash-control`
2. `emerged-gold-suspension-of-convertibility`

The control proves a reserve-ratio/convertibility leash on an emerged-gold base.
The suspension scenario starts from the same bridge, add-on cohort, bank reserves,
and fractional policy, then suspends convertibility and widens bank credit. The
claim becomes testable:

> Under convertible fractional banking, bank-created demand claims are capped by
> the bank's reserve-ratio capacity. After suspension, the same bank can expand
> beyond that convertible cap, opening a wider shadow rate gap and increasing
> spendable demand claims without fiat.

This is not yet a depositor bank-run model. M9 models the reserve/leverage leash
already present in `Bank::fiduciary_lend_capacity`; actual redemption requests,
bank runs, legal tender, and coercive refusal to redeem remain later work.

## Review Addenda (patched before implementation, 2026-06-08)

These refine the spec after a code review; they OVERRIDE anything below that conflicts.

1. **Single rb-lite phase.** This is M8-shaped: same M8 fractional cohort
   (`organic_credit_pair(100)` + `project_cluster(120, 6, 7, 6, Gold(2))`), a leashed
   bank, and a suspension event. Every referenced API exists and is verified
   (`fiduciary_lend_capacity_after_tick_issuance` = full-reserve→0; `!convertible ||
   SuspendedConvertibility`→policy capacity; else `min(policy, convertible_deposit_capacity)`;
   `SetBankConvertibility` handled at society.rs:940; `BankAuditRecord` carries
   `convertible`/`reserve_ratio_bps`/`demand_deposits`/`reserves`).
2. **The cap arithmetic, and the one tuning risk.** With `reserves = Gold(2)` and
   `ReserveRatioBps(5_000)` (50%), the convertible cap is `2*10000/5000 = 4` demand
   deposits. The control must visibly HIT that cap by/before tick 4 (the M8 fractional
   cohort drove demand claims to a peak of 7 against a zero-reserve bank, so there IS
   enough borrower demand to bind at 4 — tune periods/borrower demand, not the bank
   mechanics). The suspension's wider tick-4 policy (`Gold(3)`/tick) must then push
   `demand_deposits` strictly above 4. Assert the control stays `<= 4` while convertible
   and the suspension exceeds the would-have-applied cap only after `convertible == false`.
3. **Bank reserve specie is an institutional layer, NOT emerged gold.** Account it
   separately everywhere: `commodity_base = bridge(16) + addon + initial_bank_reserves`;
   tests/docs name it `bank_reserves`/`initial_bank_reserves`, never "emerged" specie.
   Note `MoneyStock::tms()` EXCLUDES bank reserves, so `tms` at construction is
   `public_specie (= total agent gold) + 0 fiat + 0 claims`, while `commodity_base`
   includes the reserves.
4. **Matrix updates (mechanical, exhaustive).** `m3_ledgers.rs` `M3_SCENARIOS` grows
   10→12; `expected_regime_for_tick` gets arms — `EmergedGoldReserveLeashControl =>
   FractionalConvertible` (post tick-0), and `EmergedGoldSuspensionOfConvertibility`
   mirroring the legacy `SuspensionOfConvertibility` (FractionalConvertible, then
   `SuspendedConvertibility` for `tick >= 4`); both join the fractional/suspended bank
   branch conditionals and `m3_invariants.rs::money_ledgers_reconcile_every_tick`.
5. **No M8 regressions, no debit_plan/run_m3_tick/shadow special-cases**, and the M3
   golden constant `0x27c2_820c_7db0_795a` stays put. The leash is the EXISTING
   `convertible_deposit_capacity` rule made visible by the bank audit tape — add no new
   bank logic.

## Current Code Review

The current M8 code provides the right seams:

- `praxsim-core/src/scenario.rs`
  - M8 added `EmergedGoldFractionalReserve` and
    `EmergedGoldFiatCreditExpansion`.
  - Both start as `Regime::SoundGold` and switch regime through tick-0 events.
  - `emerged_gold_credit_ladder_agents()` starts from
    `emerged_gold_bridge_agents()` and appends deterministic add-on cohorts.
  - `emerged_gold_fractional_reserve()` uses the fractional profile:
    `organic_credit_pair(100)` plus `project_cluster(120, 6, 7, 6, Gold(2))`.
  - `emerged_gold_fiat_credit_expansion()` uses the proven fiat-credit cohort,
    re-ID'd into M8 ranges.
  - `suspension_of_convertibility()` exists, but it clones the legacy
    `fractional_reserve()` scenario and is not tied to the emerged-gold bridge.

- `praxsim-core/src/bank.rs`
  - `Bank::fiduciary_lend_capacity_after_tick_issuance()` already contains the
    required reserve leash:
    - if policy/regime/full-reserve blocks credit, capacity is zero;
    - if `!bank.convertible` or regime is `SuspendedConvertibility`, capacity is
      the remaining policy capacity;
    - otherwise capacity is `min(policy_capacity, convertible_deposit_capacity())`.
  - `convertible_deposit_capacity()` uses:
    `reserves * 10_000 / reserve_ratio_bps - demand_deposits`.
  - If `reserve_ratio_bps == 0`, capacity is effectively unlimited. M9 must not
    use a zero reserve ratio for the reserve-leash phase.

- `praxsim-core/src/ledger.rs`
  - `MoneySystem::from_agents_with_banks()` can initialize bank reserves from
    `Bank.reserves`.
  - `MoneyStock::tms()` excludes bank reserves and includes public specie,
    public fiat, and non-bank demand claims.
  - `ClaimsLedger::fiduciary` is derived as demand claims above bank reserves.
  - If a bank starts with reserves but no deposits, early demand claims can be
    fully reserve-covered; ledger fiduciary appears once claims exceed reserves.

- `praxsim-core/src/society.rs`
  - `banks_for_scenario()` is scenario-name based and currently gives M8
    fractional one zero-reserve bank.
  - `apply_event_kind()` already supports `SetRegime`,
    `SetReserveRatio`, `SetBankConvertibility`, and
    `SetBankCreditPolicy`.
  - `enable_bank_audit()` records per-tick bank reserves, deposits,
    reserve ratio, convertibility, and policy capacity. M9 tests should use it
    for the reserve-leash assertions.

- `praxsim-core/src/shadow.rs`
  - The credit-disabled shadow neutralizes bank credit policy and reserve ratio,
    while preserving non-credit events such as `SetRegime` and
    `SetBankConvertibility`.
  - That means the M9 shadow can still pass through the suspension event while
    proving no bank credit is emitted.

- Current docs
  - `plan.md` lists `emerged-gold-suspension-of-convertibility` and
    `redemption/leverage mechanics` as open possible later phases.
  - `README.md` documents M8's add-on specie caveat and should get an M9 section
    with the same honesty.

## Milestone Boundary

M9 includes:

- two new built-in M3 scenarios:
  - `emerged-gold-reserve-leash-control`;
  - `emerged-gold-suspension-of-convertibility`;
- a reserve-leashed bank profile with nonzero bank reserves and nonzero reserve
  ratio;
- reuse of the exact M6 bridge prefix and the M8 fractional add-on cohort;
- tests proving the convertible cap is respected in the control;
- tests proving suspension cuts that cap and widens credit/gap versus the
  control;
- shadow and no-credit falsification tests;
- README, `plan.md`, CLI help, scenario listing, metrics, tape, and sweep
  updates.

M9 excludes:

- no depositor redemption request event;
- no bank-run queue;
- no forced legal-tender acceptance;
- no fiat issuer in the new scenarios;
- no `emerged-gold-fiat-suspension` or combined bank+fiat scenario;
- no runtime V2-to-M3 bridge;
- no changes to M8 scenario behavior;
- no change to the legacy `suspension-of-convertibility` scenario unless a
  generic bug fix requires it.

## Domain Semantics

### Reserve Leash

The reserve leash is the existing convertible-capacity rule in `Bank`:

```text
max_deposits = bank.reserves * 10_000 / reserve_ratio_bps
convertible_capacity = max_deposits - bank.demand_deposits
lend_capacity = min(policy_capacity, convertible_capacity)
```

While the bank is convertible and the regime is `FractionalConvertible`, M9
must assert:

```text
bank.demand_deposits <= bank.reserves * 10_000 / reserve_ratio_bps
```

After `Regime::SuspendedConvertibility` or `bank.convertible == false`, that cap
no longer binds; bank lend capacity is constrained by policy capacity only.

### Accounting Boundaries

The M6 bridge remains the first ten agents from `emerged_gold_bridge_agents()`.
Those agents must remain exact at scenario construction.

M9 may introduce bank reserve specie in addition to the M8 add-on cohort. That
must be separately accounted:

- `bridge_agent_specie = Gold(16)`;
- `addon_agent_specie = total_agent_gold.saturating_sub(Gold(16))`;
- `initial_bank_reserves = sum(bank.reserves)`;
- `commodity_base = bridge_agent_specie + addon_agent_specie + initial_bank_reserves`.

Do not describe bank reserve specie as part of the M6 emerged 16 units. It is an
institutional balance-sheet layer added after gold has emerged as money.

### Suspension Is Not Fiat

Both M9 scenarios must remain non-fiat:

- no issuer;
- no `FiatPrint`;
- `public_fiat == Gold::ZERO` every tick;
- `fiat_credit_issued == Gold::ZERO` every tick;
- `fiat_fiscal_issued == Gold::ZERO` every tick.

Suspension widens bank circulation credit; it does not print fiat.

### No Bank-Run Claim Yet

M9 should avoid saying "depositors demanded redemption and were refused."

What M9 proves:

- convertible fractional banking is reserve-cap constrained;
- suspension removes that capacity cap;
- bank credit then expands further and widens the shadow gap.

What M9 does not prove:

- a panic or bank run;
- individual redemption requests;
- legal tender coercion;
- confiscation;
- political default on a promised redemption contract.

## Scenario Requirements

### Shared Agent Cohort

Both scenarios should reuse the M8 fractional profile:

```rust
emerged_gold_bridge_agents()
organic_credit_pair(100)
project_cluster(120, 6, 7, 6, Gold(2))
```

If the existing `emerged_gold_credit_ladder_agents()` helper remains private in
`scenario.rs`, extend its profile enum with a reserve-leash profile or add a
small wrapper that calls the same fractional composition. Do not duplicate agent
tables by hand.

ID hygiene:

- agents 1 through 10 are the bridge;
- `organic_credit_pair(100)` creates agents 100 and 101;
- `project_cluster(120, ...)` creates agents 120 through 131;
- do not add any agent with ID `<= 10`;
- avoid synthetic order-agent ID space near `u32::MAX`.

### Shared Bank Profile

Add a helper for M9's leashed bank profile, for example:

```rust
fn reserve_leashed_bank() -> Bank
```

Recommended initial bank state:

```rust
Bank {
    id: BankId(1),
    name: "reserve-leashed bank",
    reserves: Gold(2),
    demand_deposits: Gold::ZERO,
    time_deposits: Gold::ZERO,
    loans_outstanding: Gold::ZERO,
    fiduciary_issued: Gold::ZERO,
    reserve_ratio_bps: ReserveRatioBps::FULL,
    convertible: true,
    policy: BankPolicy::default(),
}
```

Then use tick-0 events to make the fractional policy explicit:

```rust
EventKind::SetReserveRatio {
    bank: BankId(1),
    ratio: ReserveRatioBps(5_000),
}
EventKind::SetBankCreditPolicy {
    bank: BankId(1),
    policy: BankPolicy {
        max_new_fiduciary_per_tick: Gold(1),
        loan_present: Gold(1),
        loan_horizon: 7,
        loan_future_due: Gold(1),
        enabled: true,
    },
}
```

The constants may be tuned, but the control must visibly hit a reserve-ratio
capacity before or by the suspension tick used in the shock scenario. Prefer
tuning seed/periods/add-on counts before changing core mechanics.

### `emerged-gold-reserve-leash-control`

Purpose: emerged-gold bridge plus a reserve-leashed convertible bank, with no
suspension. This is the counterfactual for M9.

Required metadata:

- `ScenarioName::EmergedGoldReserveLeashControl`;
- CLI name: `emerged-gold-reserve-leash-control`;
- `ScenarioKind::MarketM3`;
- initial `ScenarioName::regime() == Regime::SoundGold`;
- tick 0 switches to `Regime::FractionalConvertible`;
- one bank from `banks_for_scenario()`;
- no issuer;
- `ScenarioProjectLines::BorrowToBuild`;
- `MarketMoneyConfig::Designated(DesignatedMoney { good: GOLD })`;
- enough periods to show the cap binding and later no further expansion.

Required events:

1. tick 0 `SetRegime(Regime::FractionalConvertible)`;
2. tick 0 `SetReserveRatio { bank: BankId(1), ratio: ReserveRatioBps(nonzero) }`;
3. tick 0 `SetBankCreditPolicy { bank: BankId(1), enabled policy }`.

Required behavior:

- bank credit appears while capacity remains;
- all convertible ticks obey the reserve-ratio cap;
- once the cap binds, demand claims do not exceed the convertible cap;
- public fiat remains zero;
- no suspension event occurs;
- shadow disables bank credit and preserves the scenario length.

### `emerged-gold-suspension-of-convertibility`

Purpose: same bridge, add-on cohort, and leashed bank as the control, but at tick
4 the regime suspends convertibility, the bank becomes non-convertible, and the
bank policy widens.

Required metadata:

- `ScenarioName::EmergedGoldSuspensionOfConvertibility`;
- CLI name: `emerged-gold-suspension-of-convertibility`;
- `ScenarioKind::MarketM3`;
- initial `ScenarioName::regime() == Regime::SoundGold`;
- tick 0 switches to `Regime::FractionalConvertible`;
- tick 4 switches to `Regime::SuspendedConvertibility`;
- one bank from `banks_for_scenario()`;
- no issuer;
- `ScenarioProjectLines::BorrowToBuild`;
- `MarketMoneyConfig::Designated(DesignatedMoney { good: GOLD })`.

Required events:

1. tick 0 `SetRegime(Regime::FractionalConvertible)`;
2. tick 0 `SetReserveRatio { bank: BankId(1), ratio: ReserveRatioBps(nonzero) }`;
3. tick 0 `SetBankCreditPolicy` with conservative policy, recommended
   `max_new_fiduciary_per_tick = Gold(1)`;
4. tick 4 `SetRegime(Regime::SuspendedConvertibility)`;
5. tick 4 `SetBankConvertibility { bank: BankId(1), convertible: false }`;
6. tick 4 `SetBankCreditPolicy` with wider policy, recommended
   `max_new_fiduciary_per_tick = Gold(3)`.

Required behavior:

- pre-suspension bank audit rows obey the reserve-ratio cap;
- post-suspension bank audit rows show `convertible == false`;
- post-suspension demand claims exceed the control's comparable path;
- post-suspension fiduciary media exceed the control's comparable path;
- peak post-suspension shadow gap exceeds the control's post-tick-4 peak;
- no fiat exists;
- shadow replay disables all bank credit while preserving the suspension regime
  transition.

## Implementation Tasks

### 1. Scenario Wiring

Update `praxsim-core/src/scenario.rs`:

- add enum variants:
  - `EmergedGoldReserveLeashControl`;
  - `EmergedGoldSuspensionOfConvertibility`;
- add `ScenarioInfo` rows:
  - `emerged-gold-reserve-leash-control`: "emerged-gold bridge with a
    reserve-ratio-constrained convertible bank";
  - `emerged-gold-suspension-of-convertibility`: "emerged-gold bridge where
    suspended redemption widens bank credit";
- include both in `ScenarioName::kind()` as `MarketM3`;
- keep both in `ScenarioName::regime()` as initial `SoundGold`;
- keep both out of `starts_with_fiat_issuer()`;
- map both to `ScenarioProjectLines::BorrowToBuild`;
- wire both through `builtin_scenario()` panic arm and `builtin_market_scenario()`.

### 2. Shared Constructors

Add constructors near the M7/M8 emerged-gold constructors:

```rust
fn emerged_gold_reserve_leash_control() -> MarketScenario
fn emerged_gold_suspension_of_convertibility() -> MarketScenario
```

Prefer constructing the suspension scenario by starting from the control and
then replacing name/scenario/periods/events if that keeps the shared setup
obvious.

Do not clone legacy `suspension_of_convertibility()`; it does not use the
emerged-gold bridge or the M9 reserve-leash bank.

### 3. Bank Factory

Update `banks_for_scenario()` in `society.rs`:

- keep current banks for existing scenarios unchanged;
- return the reserve-leashed bank profile for:
  - `EmergedGoldReserveLeashControl`;
  - `EmergedGoldSuspensionOfConvertibility`.

If the match is getting noisy, add small helper constructors:

```rust
fn default_fractional_bank() -> Bank
fn reserve_leashed_bank() -> Bank
```

Keep `issuers_for_scenario()` unchanged for M9; these scenarios must have no
issuer.

### 4. Ledger And Bank Behavior

No new ledger behavior should be necessary.

M9 should use:

- `MoneySystem::from_agents_with_banks()` for bank reserves;
- `Bank::fiduciary_lend_capacity_after_tick_issuance()` for the leash;
- existing `SetBankConvertibility` and `SetRegime` events for suspension;
- existing bank audit rows for proof.

Do not add a runtime special case in `run_m3_tick()`.

### 5. Shadow Behavior

The existing `credit_disabled_scenario()` should be enough. Tests should prove:

- bank credit is zero in the shadow;
- demand claims and fiduciary media remain zero if there are no initial demand
  deposits;
- the shadow still records the suspension regime after tick 4 for the suspension
  scenario;
- shadow series length matches actual records when attached.

If a test fails because `credit_disabled_scenario()` neutralizes too much,
fix the generic shadow transformation. Do not add an M9-only shadow branch.

## Tests

Add a new integration test file:

```text
praxsim-core/tests/m9_emerged_gold_suspension.rs
```

### Bridge And Bank Setup

- `m9_scenarios_preserve_m6_bridge_prefix`
  - for both M9 scenarios, compare agents 1-10 against
    `emerged_gold_bridge_agents()`;
  - assert bridge gold is `Gold(16)`;
  - assert bridge `stock[GOLD] == 0`;
  - assert all add-on IDs are `> 10`.

- `m9_scenarios_account_bank_reserve_specie_separately`
  - build each scenario and `Society::from_scenario`;
  - assert `society.banks.len() == 1`;
  - assert initial bank reserves are positive;
  - assert no issuer exists;
  - assert money snapshot:
    - `public_fiat == Gold::ZERO`;
    - `demand_claims == Gold::ZERO`;
    - `bank_reserves == initial_bank_reserves`;
    - `public_specie == total_agent_gold`;
    - `public_specie + bank_reserves == commodity_base`.

### Reserve-Leash Control

- `reserve_leash_control_starts_sound_then_fractional`
  - scenario kind is `MarketM3`;
  - initial `ScenarioName::regime() == Regime::SoundGold`;
  - before first step, `society.regime() == Regime::SoundGold`;
  - after first step, first M3 record is `Regime::FractionalConvertible`;
  - bank remains convertible.

- `reserve_leash_control_obeys_convertible_capacity`
  - enable bank audit;
  - run full control scenario;
  - for every bank audit row where `convertible == true` and
    `reserve_ratio_bps > 0`, assert:
    `demand_deposits <= reserves * 10_000 / reserve_ratio_bps`;
  - assert at least one bank-credit loan trade occurs;
  - assert the final bank audit row is at or near the convertible cap. Prefer an
    exact cap assertion if the chosen constants are stable.

- `reserve_leash_control_has_no_fiat`
  - all records have zero public fiat, zero fiat credit, and zero fiscal issue;
  - `issuers.is_empty()`.

### Suspension Scenario

- `emerged_gold_suspension_starts_sound_then_fractional_then_suspended`
  - before first step: `SoundGold`;
  - records before tick 4 are `FractionalConvertible`;
  - records at and after tick 4 are `SuspendedConvertibility`;
  - bank audit rows before tick 4 have `convertible == true`;
  - bank audit rows at and after tick 4 have `convertible == false`.

- `emerged_gold_suspension_expands_beyond_control_after_suspension`
  - run both control and suspension scenarios with bank audit and shadow;
  - compare records at matching ticks after tick 4;
  - assert suspension final `demand_claims > control final demand_claims`;
  - assert suspension final `fiduciary > control final fiduciary`;
  - assert suspension total bank credit issued > control total bank credit
    issued;
  - assert suspension post-tick-4 peak shadow gap > control post-tick-4 peak
    shadow gap.

- `emerged_gold_suspension_cuts_the_reserve_leash`
  - in pre-suspension audit rows, demand deposits obey the convertible cap;
  - in at least one post-suspension row, demand deposits exceed the cap that
    would have applied if convertibility had remained true:
    `demand_deposits > reserves * 10_000 / reserve_ratio_bps`;
  - assert this happens only after `convertible == false`.

- `emerged_gold_suspension_has_no_fiat_or_issuer`
  - no issuer;
  - no `FiatPrint`;
  - every M3 record has public fiat, fiat credit, and fiscal issue equal to zero.

### Shadow And Falsification

- `emerged_gold_suspension_shadow_disables_bank_credit`
  - run `credit_disabled_scenario()` for the suspension scenario;
  - assert bank credit, bank loan trades, demand claims, and fiduciary media are
    zero in every record;
  - assert the shadow still transitions to `SuspendedConvertibility` at the
    suspension tick.

- `emerged_gold_suspension_no_credit_no_widening`
  - use `apply_sweep_values(&mut scenario, &[(SweepKey::BankCreditPerTick, 0)])`
    or directly disable the bank policy;
  - assert bank credit issued is zero;
  - assert demand claims and fiduciary remain zero;
  - assert no positive bank-credit-driven post-suspension shadow gap appears
    against the credit-disabled replay;
  - assert no credit-induced abandonment or capital consumption is attributed to
    this scenario.

### Existing Matrix Updates

Update `praxsim-core/tests/m3_ledgers.rs`:

- grow `M3_SCENARIOS` from 10 to 12;
- include both M9 scenarios in the fractional/suspended bank branch;
- expected regimes:
  - `EmergedGoldReserveLeashControl`: `FractionalConvertible` after tick 0;
  - `EmergedGoldSuspensionOfConvertibility`: `FractionalConvertible` before tick
    4, `SuspendedConvertibility` from tick 4 onward.

Update `praxsim-core/tests/m3_invariants.rs`:

- include both M9 scenarios in `money_ledgers_reconcile_every_tick`;
- add a targeted invariant, for example:
  `emerged_gold_suspension_widens_gap_against_reserve_leash_control`.

Do not change the existing `golden_m3_series_is_stable` hash unless a shared
behavior change is deliberately accepted and documented.

## CLI And Docs

Update `praxsim/src/main.rs` tests:

- `help_text()` includes both M9 scenarios;
- `scenarios_text()` includes both names and descriptions;
- `run emerged-gold-reserve-leash-control -f csv` has the M3 CSV header;
- `run emerged-gold-reserve-leash-control --bank-tape` shows a convertible bank
  with nonzero reserves and nonzero reserve ratio after tick 0;
- `run emerged-gold-suspension-of-convertibility -f table` shows `suspended`
  from tick 4 onward;
- `run emerged-gold-suspension-of-convertibility --bank-tape` shows
  `convertible=false` from tick 4 onward;
- `metrics emerged-gold-suspension-of-convertibility -f table` works;
- `sweep emerged-gold-suspension-of-convertibility --vary bank-credit-per-tick=0,1,3 -f csv`
  works and shows zero bank credit for the zero row.

Update `/home/master/p/praxsim/README.md`:

- add M9 to the milestone list;
- add both M9 scenarios to the M3 scenario table;
- add an "Emerged-gold suspension" subsection after the M8 section;
- state the reserve-leash caveat explicitly:
  - M9 models capacity constrained by reserves and reserve ratio;
  - M9 does not model depositor redemption requests or bank runs;
  - bank reserve specie is accounted separately from the 16-unit M6 bridge.

Update `/home/master/p/plan.md`:

- mark M9 as implemented once code lands;
- move `emerged-gold-suspension-of-convertibility` out of possible later phases;
- leave actual redemption queues, legal tender, runtime V2-to-M3 bridge, and
  population/export scaling in possible later phases.

## Acceptance Criteria

M9 is complete when:

- both M9 scenario names appear in `prax scenarios`;
- both run through the M3 path;
- both preserve the exact M6 bridge prefix;
- both have one bank, no issuer, no fiat;
- initial bank reserves are positive and separately accounted;
- the reserve-leash control obeys the convertible reserve-ratio cap throughout;
- the suspension scenario obeys the cap before tick 4 and exceeds the
  would-have-applied cap only after convertibility is suspended;
- suspension final demand claims, fiduciary media, total bank credit, and
  post-suspension peak shadow gap exceed the reserve-leash control;
- the zero-bank-credit falsification row has no claims, no fiduciary media, no
  positive post-suspension gap, and no capital consumption attributed to credit;
- all existing M6, M7, and M8 tests remain green;
- existing M3 golden hash remains unchanged unless explicitly documented.

## Verification Commands

Run from `/home/master/p/praxsim`:

```bash
cargo fmt --all
cargo test
cargo clippy -- -D warnings
cargo run -p praxsim -- scenarios
cargo run -p praxsim -- run emerged-gold-reserve-leash-control -f table
cargo run -p praxsim -- run emerged-gold-reserve-leash-control --bank-tape
cargo run -p praxsim -- metrics emerged-gold-reserve-leash-control -f table
cargo run -p praxsim -- run emerged-gold-suspension-of-convertibility -f table
cargo run -p praxsim -- run emerged-gold-suspension-of-convertibility --bank-tape
cargo run -p praxsim -- run emerged-gold-suspension-of-convertibility --loan-tape
cargo run -p praxsim -- metrics emerged-gold-suspension-of-convertibility -f table
cargo run -p praxsim -- sweep emerged-gold-suspension-of-convertibility --vary bank-credit-per-tick=0,1,3 -f csv
cargo run -p praxsim -- run emerged-gold-fractional-reserve -f table
cargo run -p praxsim -- run emerged-gold-fiat-credit-expansion -f table
cargo run -p praxsim -- run menger-gold-money -f csv
```

The key manual check is the bank tape:

- control: `convertible=true`, nonzero reserves, nonzero reserve ratio, demand
  deposits never above the convertible cap;
- suspension: same before tick 4, then `convertible=false`, suspended regime,
  and demand deposits above the would-have-applied cap.

## Handoff Notes

The hard part is tuning the bank reserve/leash constants so the cap visibly
binds before suspension and the widened post-suspension policy visibly expands
credit afterward. Start with the recommended `Gold(2)` reserves,
`ReserveRatioBps(5_000)`, tick-0 policy `Gold(1)`, and tick-4 suspended policy
`Gold(3)`. If the cap does not bind, lower reserves or raise early borrower
demand; if suspension does not widen, increase post-suspension policy capacity
before touching shared bank logic.

Keep the language honest. M9 is a reserve/leverage suspension milestone, not a
bank-run or legal-tender milestone. It should make the existing "redemption
leash cut" claim economically defensible while leaving actual redemption
requests for a later spec.
