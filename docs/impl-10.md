# Implementation Spec 10: M8 Emerged-Gold Credit Ladder

## Purpose

M7 proved the narrow bridge: M3 can start from the exact M6 gold-promotion
endowment, and a fiat fiscal event can displace specie in ordinary payments
because the existing ledger debit order spends fiat before claims before specie.

M8 should connect that bridge to the already implemented M3 credit-cycle
machinery. The milestone adds two new scenarios:

1. `emerged-gold-fractional-reserve`
2. `emerged-gold-fiat-credit-expansion`

Together they replay the bank-fiduciary and fiat-credit parts of the existing
M3 ladder on top of the emerged-gold bridge. This is the first milestone where
the simulator says: market exchange selected gold, the economy enters a credit
institutional layer, created media enter loan markets, the measured rate gap
opens against the credit-disabled shadow, and roundabout production is distorted.

M8 is not a new money-emergence kernel. It must reuse the M6/M7 bridge, the M3
ledger, the existing bank/issuer credit order flow, the shadow counterfactual,
and the M4 measurement layer.

## Review Addenda (patched before implementation, 2026-06-07)

These refine the spec after a code review; they OVERRIDE anything below that conflicts.

1. **Single rb-lite phase**, but the fiat-credit bust is the heavy tuning sub-target
   (M3-grade: boom AND bust). Use the PROVEN cohort template: the existing
   `fiat_credit_expansion()` builds `organic_credit_pair(1)` +
   `organic_credit_pair_with_horizon(70, 1)` + `project_cluster(10, 8, 13, 30, Gold(2))`
   + `project_worker(40..56)`. Adapt exactly that composition (re-ID'd into the M8
   ranges, parameterizing the helpers' id offsets as needed) on top of the bridge
   agents, rather than inventing a new cohort shape. Likewise base the fractional
   profile on `fractional_reserve()`'s borrower/consumer shape.
2. **Falsification check is REQUIRED, not optional** (from §Verification): running the
   fiat-credit scenario with issuer credit capacity zero (the
   `--vary issuer-credit-per-tick=0` sweep row, or a test that disables the credit
   policy) must produce NO bust — zero abandonment-driven capital consumption. The
   ABCT claim must depend on circulation credit entering the loan/project channel.
   Add it as a test (e.g. `emerged_gold_fiat_credit_no_bust_without_credit`).
3. **ID hygiene**: `organic_credit_pair(offset)` / `project_cluster(..)` /
   `project_worker(id)` derive agent ids from their offsets — when re-using them for
   the add-on cohort, choose offsets that land in the suggested M8 ranges and cannot
   collide with bridge ids 1..=10.
4. **Matrix updates are mechanical but exhaustive**: `m3_ledgers.rs` `M3_SCENARIOS`
   grows from 8 to 10 and `expected_regime_for_tick` needs arms
   (`EmergedGoldFractionalReserve -> FractionalConvertible`,
   `EmergedGoldFiatCreditExpansion -> Fiat`, both post-tick-0); the fractional branch
   and fiat branch conditionals there must include the new names;
   `m3_invariants.rs::money_ledgers_reconcile_every_tick` adds both.
5. **Keep `starts_with_fiat_issuer()` as-is** (extend the match; the rename is churn).
   `Society::regime()` is a method, not a field — tests use `society.regime()`.

## Current Code Review

The current code already has the pieces needed for this milestone:

- `praxsim-core/src/scenario.rs`
  - `ScenarioName::EmergedGoldSoundControl` and
    `ScenarioName::EmergedGoldFiatDisplacement` are M3 scenarios.
  - `emerged_gold_bridge_agents()` statically encodes the M6 gold-promotion
    state and is tested against an actual `menger-gold-money` promotion run.
  - `emerged_gold_sound_control()` starts M3 from those agents with designated
    `GOLD`, no banks, no issuers, no events, and `Gold(16)` public specie.
  - `emerged_gold_fiat_displacement()` starts from the same scenario, then
    applies tick-0 `SetRegime(Fiat)`, `SetIssuerPolicy`, and `FiatPrint`.
  - Existing M3 credit examples are `fractional_reserve()` and
    `fiat_credit_expansion()`.
  - `ScenarioProjectLines` already selects `BorrowToBuild` and
    `CreditBoomLong` project lines.

- `praxsim-core/src/society.rs`
  - `banks_for_scenario()` currently creates a bank only for
    `FractionalReserve` and `SuspensionOfConvertibility`.
  - `issuers_for_scenario()` creates one issuer for scenarios listed by
    `ScenarioName::starts_with_fiat_issuer()`. The name is imperfect because
    M7 starts in `SoundGold`, but the helper is already used as "scenario has a
    fiat issuer".
  - `run_m3_tick()` already applies events before settlement/trading/orders and
    records M3 ledger composition after the tick's credit activity.
  - Bank and issuer lend orders enter the loan market before project funding
    borrows, and their loan trades are tagged with `CreditSource`.
  - The M3 record already reports `bank_credit_issued`,
    `fiat_credit_issued`, `fiat_fiscal_issued`, `tms`,
    `shadow_natural_rate_bps`, `shadow_rate_gap_bps`, project starts,
    abandonments, and capital consumed.

- `praxsim-core/src/shadow.rs`
  - The shadow replay disables bank and issuer credit while preserving the same
    seed and non-credit scenario structure.
  - It strips fiscal `FiatPrint` and replaces credit policies with disabled
    policies.
  - The M8 scenarios should work through this existing path with only scenario
    ID plumbing.

- Existing tests
  - `m7_emerged_gold_bridge.rs` proves the bridge seed and fiat-first payment
    displacement.
  - `m3_invariants.rs` proves bank fiduciary credit opens a shadow rate gap,
    fiat credit expands then stops then busts, and fiscal fiat alone does not
    force a bust.
  - `m3_ledgers.rs` proves per-tick ledger reconciliation across M3 scenarios.
  - CLI tests already cover scenarios/help, M3 tapes, metrics, and sweeps.

The main limitation is economic, not mechanical: the exact M6 bridge agents are
a post-promotion trading society, not yet a broad labor/project credit-cycle
economy. Agents 1-10 should remain exact, but M8 may add a separate
credit-cycle production cohort to exercise bank and fiat credit. That cohort
must be explicitly audited as an add-on; do not pretend its initial specie is
part of the 16 units selected in M6.

## Milestone Boundary

M8 includes:

- two new built-in M3 scenarios;
- one reusable helper for "emerged-gold bridge plus credit-cycle cohort";
- bank wiring for the emerged-gold fractional scenario;
- issuer wiring for the emerged-gold fiat-credit scenario;
- project-line selection for the two scenarios;
- M3 invariant and ledger tests for the new scenarios;
- M7 bridge regression tests kept intact;
- CLI, README, and `plan.md` updates.

M8 excludes:

- no new V2/M6 endogenous money-emergence logic;
- no runtime bridge from a live V2 society into M3;
- no legal tender, redemption refusal, confiscation, taxation, or bank holiday
  mechanics;
- no suspension-of-convertibility emerged-gold scenario yet;
- no fractional-reserve bank reserves funded by deposits unless existing code
  already does it naturally;
- no change to `MoneySystem::debit_plan` order;
- no change to the existing `fiat-credit-expansion` golden hash unless a bug in
  shared code genuinely requires it.

## Domain Semantics

### Bridge Base Versus Credit-Cycle Add-On

The 16 units from `emerged_gold_bridge_agents()` are the emerged-gold base. M8
must keep these agents exact.

The credit-cycle scenarios may append additional agents to produce stable loan,
labor, and project demand. This is acceptable only if tests and docs distinguish:

- `bridge_public_specie = Gold(16)`;
- `addon_public_specie = total_initial_gold.saturating_sub(Gold(16))`;
- `total_initial_specie = bridge_public_specie + addon_public_specie`.

If the add-on cohort includes extra initial gold, the docs must say so plainly.
The claim is not "every unit of specie in the enlarged M8 society emerged in
M6". The claim is "the M6 emerged-gold bridge remains intact, and the credit
layer is introduced on top of that bridge".

Prefer the smallest add-on cohort that makes the causal chain deterministic.
Use existing helper patterns such as `project_cluster()` where possible, but do
not append a large `organic_credit_pair()` blindly if a smaller rate-anchor
cohort is enough.

### Credit Is Not Money Emergence

Bank demand claims and fiat balances in M8 do not emerge from barter
saleability. They are institutional credit instruments introduced after gold has
already emerged as the money good.

The scenarios must preserve this distinction:

- M6/M7: money good selected by realized barter saleability.
- M8 fractional reserve: created bank demand claims appear through bank loans.
- M8 fiat credit: fiat appears through issuer loans, not through a fiscal print.

### Shadow Counterfactual

The authoritative ABCT benchmark remains the shadow replay:

- same scenario seed;
- same bridge agents;
- same add-on agents;
- same project lines and non-credit behavior;
- bank and issuer credit disabled;
- fiscal printing removed if present.

M8 assertions about the rate gap must use `shadow_rate_gap_bps`, not only the
live in-tick proxy.

## Scenario Requirements

### `emerged-gold-fractional-reserve`

Purpose: start from the emerged-gold bridge, add a credit-cycle cohort, then
introduce a convertible fractional bank at tick 0. The bank creates fiduciary
demand claims by lending into actual borrower/project demand.

Required metadata:

- `ScenarioName::EmergedGoldFractionalReserve`
- CLI name: `emerged-gold-fractional-reserve`
- `ScenarioKind::MarketM3`
- `ScenarioName::regime()` returns `Regime::SoundGold`
- tick 0 event switches records to `Regime::FractionalConvertible`
- money config: `MarketMoneyConfig::Designated(DesignatedMoney { good: GOLD })`
- one bank from `banks_for_scenario`
- no issuer
- project lines: `ScenarioProjectLines::BorrowToBuild`

Recommended construction:

```rust
fn emerged_gold_fractional_reserve() -> MarketScenario {
    let agents = emerged_gold_credit_ladder_agents(/* fractional profile */);
    MarketScenario {
        name: scenario_info(ScenarioName::EmergedGoldFractionalReserve).name,
        scenario: ScenarioName::EmergedGoldFractionalReserve,
        seed: 53,
        periods: 28,
        agents,
        recipes: Vec::new(),
        events: vec![
            Event {
                tick: Tick(0),
                kind: EventKind::SetRegime(Regime::FractionalConvertible),
            },
            Event {
                tick: Tick(0),
                kind: EventKind::SetReserveRatio {
                    bank: BankId(1),
                    ratio: ReserveRatioBps(0),
                },
            },
            Event {
                tick: Tick(0),
                kind: EventKind::SetBankCreditPolicy {
                    bank: BankId(1),
                    policy: BankPolicy {
                        max_new_fiduciary_per_tick: Gold(1),
                        loan_present: Gold(1),
                        loan_horizon: 7,
                        loan_future_due: Gold(1),
                        enabled: true,
                    },
                },
            },
        ],
        money: MarketMoneyConfig::Designated(DesignatedMoney { good: GOLD }),
    }
}
```

The exact policy constants may be tuned, but keep the direction stable:

- bank fiduciary credit must appear;
- demand claims must appear;
- public fiat must remain zero;
- the shadow rate gap must be positive during active bank-credit ticks;
- at least one bank-credit first receiver must be tagged on the Cantillon tape.

Do not add a `FiatPrint` or issuer to this scenario.

### `emerged-gold-fiat-credit-expansion`

Purpose: start from the emerged-gold bridge, add a credit-cycle cohort, then
introduce fiat credit at tick 0 and stop net issuer credit later. This should
replay the existing `fiat-credit-expansion` causal chain against the bridge:
credit issuance, positive shadow gap, lengthened production structure, credit
stop, project abandonment, and capital consumption.

Required metadata:

- `ScenarioName::EmergedGoldFiatCreditExpansion`
- CLI name: `emerged-gold-fiat-credit-expansion`
- `ScenarioKind::MarketM3`
- `ScenarioName::regime()` returns `Regime::SoundGold`
- tick 0 event switches records to `Regime::Fiat`
- money config: `MarketMoneyConfig::Designated(DesignatedMoney { good: GOLD })`
- no banks unless a later spec adds the bank-to-fiat combined scenario
- one issuer from `issuers_for_scenario`
- project lines: `ScenarioProjectLines::CreditBoomLong`

Recommended construction:

```rust
fn emerged_gold_fiat_credit_expansion() -> MarketScenario {
    let agents = emerged_gold_credit_ladder_agents(/* fiat-credit profile */);
    MarketScenario {
        name: scenario_info(ScenarioName::EmergedGoldFiatCreditExpansion).name,
        scenario: ScenarioName::EmergedGoldFiatCreditExpansion,
        seed: 54,
        periods: 30,
        agents,
        recipes: Vec::new(),
        events: vec![
            Event {
                tick: Tick(0),
                kind: EventKind::SetRegime(Regime::Fiat),
            },
            Event {
                tick: Tick(0),
                kind: EventKind::SetIssuerPolicy {
                    issuer: IssuerId(1),
                    policy: IssuerPolicy {
                        fiscal_enabled: false,
                        credit_enabled: true,
                        max_fiscal_issue_per_tick: Gold::ZERO,
                        max_credit_issue_per_tick: Gold(3),
                        loan_present: Gold(1),
                        loan_horizon: 13,
                        loan_future_due: Gold(1),
                    },
                },
            },
            Event {
                tick: Tick(4),
                kind: EventKind::StopIssuerCredit {
                    issuer: IssuerId(1),
                },
            },
        ],
        money: MarketMoneyConfig::Designated(DesignatedMoney { good: GOLD }),
    }
}
```

The exact seed, periods, credit capacity, and project cohort may be tuned, but
the testable story must remain:

- fiat appears by `CreditSource::FiatCredit`, not by `FiatPrint`;
- `fiat_fiscal_issued == Gold::ZERO` for every tick;
- `fiat_credit_issued > Gold::ZERO` during the boom;
- at least one fiat-credit first receiver is tagged on the Cantillon tape;
- the shadow rate gap is positive before the stop event;
- structure length rises above the shadow run before the stop event;
- after the stop event, net new fiat credit remains zero;
- after the stop event, at least one long project is abandoned;
- capital labor or capital goods are consumed;
- repayment retirement or bad debt occurs.

## Credit-Cycle Cohort

Add one helper in `scenario.rs` instead of scattering agent construction across
both new scenarios. The exact signature is flexible, but it should make the
bridge/add-on distinction obvious. Examples:

```rust
fn emerged_gold_credit_ladder_agents(profile: CreditLadderProfile) -> Vec<Agent>
```

or:

```rust
fn emerged_gold_credit_cycle_agents(project_profile: ProjectProfile) -> Vec<Agent>
```

Requirements:

- start with `emerged_gold_bridge_agents()`;
- append only agents with IDs outside `1..=10`;
- avoid synthetic order-agent ID space near `u32::MAX`;
- keep all bridge rows exactly unchanged;
- make the add-on cohort deterministic;
- prefer existing helpers like `project_cluster()` and `project_worker()`;
- if a new rate-anchor pair is needed, make it small and local to M8;
- include a test helper that can compute bridge specie and add-on specie
  separately.

Suggested ID ranges:

- `1..=10`: exact M6/M7 bridge agents;
- `100..=119`: optional organic rate-anchor savers/borrowers;
- `120..=179`: fractional-reserve project cluster;
- `200..=279`: fiat-credit long-project cluster;
- `300..=339`: extra workers if the long-project scenario needs more labor.

Do not reuse IDs from existing built-in scenarios inside the same scenario if
that makes test failures hard to read.

### Tuning Protocol

The implementation agent should tune only constants and M8 add-on agents until
the required signs are stable. Do not change shared M0-M7 behavior to make M8
pass.

Allowed tuning:

- M8 seed and periods;
- M8 add-on agent counts;
- M8 add-on value scales;
- M8 add-on initial stocks and gold;
- M8 bank/issuer credit policy capacities and horizons;
- M8 project profile choice between existing `BorrowToBuild` and
  `CreditBoomLong`.

Not allowed without a documented bug fix:

- changing `emerged_gold_bridge_agents()`;
- changing M6 Mengerian promotion thresholds;
- changing `MoneySystem::debit_plan`;
- changing `run_m3_tick()` phase order;
- changing shadow gap tests to use the live proxy instead of the shadow replay;
- weakening existing M3/M7 invariant tests.

## Implementation Tasks

### 1. Scenario Enum And Metadata

Update `praxsim-core/src/scenario.rs`:

- add `ScenarioName::EmergedGoldFractionalReserve`;
- add `ScenarioName::EmergedGoldFiatCreditExpansion`;
- add `ScenarioInfo` rows:
  - `emerged-gold-fractional-reserve`: "emerged-gold bridge with convertible
    bank fiduciary credit";
  - `emerged-gold-fiat-credit-expansion`: "emerged-gold bridge with fiat credit
    boom, stop, bust, and capital consumption";
- include both in `ScenarioName::kind()` as `ScenarioKind::MarketM3`;
- keep both initial regimes as `Regime::SoundGold`;
- include `EmergedGoldFiatCreditExpansion` in the issuer helper;
- map project lines:
  - `EmergedGoldFractionalReserve -> ScenarioProjectLines::BorrowToBuild`;
  - `EmergedGoldFiatCreditExpansion -> ScenarioProjectLines::CreditBoomLong`;
- wire both through `builtin_scenario()` panic arm and
  `builtin_market_scenario()`.

If renaming `starts_with_fiat_issuer()` to `has_fiat_issuer()` is cheap, do it
as a small mechanical cleanup. If it creates churn, leave the name and extend
the match.

### 2. Bank And Issuer Factories

Update `praxsim-core/src/society.rs`:

- `banks_for_scenario()` returns one default bank for
  `EmergedGoldFractionalReserve`;
- `issuers_for_scenario()` returns one default issuer for
  `EmergedGoldFiatCreditExpansion`;
- do not add a bank to `EmergedGoldFiatCreditExpansion`;
- do not add an issuer to `EmergedGoldFractionalReserve`.

Use the same default bank fields as `FractionalReserve` unless a test exposes a
real difference.

### 3. Scenario Constructors

Add two constructors near the M7 bridge constructors:

- `emerged_gold_fractional_reserve()`;
- `emerged_gold_fiat_credit_expansion()`.

Prefer building them from shared helpers:

- `emerged_gold_bridge_agents()`;
- the new credit-cycle cohort helper;
- existing project/labor helpers.

Do not build them by cloning `fractional_reserve()` or
`fiat_credit_expansion()` and then replacing names. That risks losing the bridge
base and hiding add-on specie. Start from the bridge and append the cohort.

### 4. Shadow Compatibility

The existing `shadow.rs` should mostly work after scenario wiring. Add tests if
needed, but keep the production behavior generic.

Required behavior:

- the fractional scenario's shadow retains the bridge and add-on cohort, but
  disables bank fiduciary credit;
- the fiat-credit scenario's shadow retains the bridge and add-on cohort, but
  disables issuer credit;
- the fiat-credit shadow contains no `FiatPrint`;
- shadow series length equals the actual M3 record length;
- actual records receive `shadow_natural_rate_bps` and `shadow_rate_gap_bps`
  where the shadow has a clearing natural rate.

Do not special-case M8 inside the runner.

### 5. CLI And Rendering

The existing CLI should work once the scenarios are registered. Update tests and
examples to include:

```bash
cargo run -p praxsim -- run emerged-gold-fractional-reserve -f table
cargo run -p praxsim -- run emerged-gold-fractional-reserve --bank-tape
cargo run -p praxsim -- run emerged-gold-fractional-reserve --loan-tape
cargo run -p praxsim -- metrics emerged-gold-fractional-reserve -f table
cargo run -p praxsim -- run emerged-gold-fiat-credit-expansion -f table
cargo run -p praxsim -- run emerged-gold-fiat-credit-expansion --money-tape
cargo run -p praxsim -- run emerged-gold-fiat-credit-expansion --loan-tape
cargo run -p praxsim -- metrics emerged-gold-fiat-credit-expansion -f table
cargo run -p praxsim -- sweep emerged-gold-fiat-credit-expansion --vary issuer-credit-per-tick=0,1,2,3 -f csv
```

If the fractional scenario has a bank-credit policy event, this sweep should
also work:

```bash
cargo run -p praxsim -- sweep emerged-gold-fractional-reserve --vary bank-credit-per-tick=0,1,2 -f csv
```

If it does not work, fix the generic sweep/event plumbing rather than adding an
M8-only CLI branch.

## Tests

Add a new integration test file:

```text
praxsim-core/tests/m8_emerged_gold_credit_ladder.rs
```

Keep the tests directional and causal. Exact magnitudes are allowed only for
bridge base constants and event shape.

### Bridge And Add-On Tests

- `m8_credit_scenarios_preserve_m6_bridge_prefix`
  - for both new scenarios, extract agents 1-10;
  - compare sorted `(agent, gold, positive stock, scale signature)` against
    `emerged_gold_bridge_agents()`;
  - assert bridge gold is exactly `Gold(16)`;
  - assert bridge `stock[GOLD] == 0`.

- `m8_credit_scenarios_report_addon_specie_honestly`
  - compute `total_initial_gold`;
  - assert `total_initial_gold >= Gold(16)`;
  - compute `addon_gold = total_initial_gold.saturating_sub(Gold(16))`;
  - assertion messages and helper names should call this `addon_gold` or
    `addon_specie`, not emerged-gold specie.

### Fractional-Reserve Tests

- `emerged_gold_fractional_reserve_starts_sound_then_switches_to_fractional`
  - `scenario.scenario.kind() == ScenarioKind::MarketM3`;
  - `scenario.scenario.regime() == Regime::SoundGold`;
  - before `step()`, `society.regime() == Regime::SoundGold`;
  - tick 0 events include `SetRegime(Regime::FractionalConvertible)`,
    `SetReserveRatio`, and `SetBankCreditPolicy`;
  - after one `step()`, first M3 record has
    `regime == Regime::FractionalConvertible`;
  - `society.banks.len() == 1`;
  - `society.issuers.is_empty()`.

- `emerged_gold_fractional_reserve_issues_fiduciary_claims`
  - run full scenario with shadow;
  - assert at least one `LoanTrade` has
    `CreditSource::BankFiduciary(BankId(1))`;
  - assert some record has `bank_credit_issued > Gold::ZERO`;
  - assert some record has `demand_claims > Gold::ZERO`;
  - assert some record has `fiduciary > Gold::ZERO`;
  - assert all records have `public_fiat == Gold::ZERO`;
  - assert every record reconciles
    `tms == public_specie + demand_claims`;
  - assert `fiduciary <= demand_claims` every tick.

- `emerged_gold_fractional_reserve_opens_shadow_gap_on_bank_credit`
  - run full scenario with shadow;
  - count records where `bank_credit_issued > Gold::ZERO` and
    `shadow_rate_gap_bps.unwrap_or(0) > 0`;
  - assert the count is at least 2;
  - assert the sound bridge control has no sustained positive shadow gap.

- `emerged_gold_fractional_bank_credit_first_receivers_are_tagged`
  - run full scenario;
  - assert `cantillon_receipts` contains at least one receipt with
    `CreditSource::BankFiduciary(_)`;
  - assert all such receipt amounts are positive.

### Fiat-Credit Tests

- `emerged_gold_fiat_credit_starts_sound_then_switches_to_fiat`
  - `scenario.scenario.kind() == ScenarioKind::MarketM3`;
  - `scenario.scenario.regime() == Regime::SoundGold`;
  - before `step()`, `society.regime() == Regime::SoundGold`;
  - tick 0 events include `SetRegime(Regime::Fiat)` and credit-enabled
    `SetIssuerPolicy`;
  - no event is `FiatPrint`;
  - after one `step()`, first M3 record has `regime == Regime::Fiat`;
  - `society.banks.is_empty()`;
  - `society.issuers.len() == 1`.

- `emerged_gold_fiat_credit_is_credit_not_fiscal_printing`
  - run full scenario with shadow;
  - assert at least one `LoanTrade` has `CreditSource::FiatCredit(IssuerId(1))`;
  - assert some record has `fiat_credit_issued > Gold::ZERO`;
  - assert some record has `public_fiat > Gold::ZERO`;
  - assert every record has `fiat_fiscal_issued == Gold::ZERO`;
  - assert every record has `demand_claims == Gold::ZERO`;
  - assert every record has `fiduciary == Gold::ZERO`;
  - assert every record reconciles
    `tms == public_specie + public_fiat`;
  - assert public specie plus bank reserves equals initial gold every tick.

- `emerged_gold_fiat_credit_first_receivers_are_tagged`
  - run full scenario;
  - assert `cantillon_receipts` contains at least one receipt with
    `CreditSource::FiatCredit(_)`;
  - assert all such receipt amounts are positive.

- `emerged_gold_fiat_credit_expands_then_stops_then_busts`
  - mirror the existing `expansion_then_stop_busts_and_consumes_capital` test,
    but use `ScenarioName::EmergedGoldFiatCreditExpansion`;
  - identify the `StopIssuerCredit` tick from scenario events;
  - assert:
    - credit appears before or at the first positive gap tick;
    - a positive shadow gap appears before the stop tick;
    - structure length exceeds the shadow before the stop tick;
    - after the stop tick, `fiat_credit_issued == Gold::ZERO`;
    - a bust abandonment occurs after the stop tick;
    - capital labor or goods are consumed after abandonment;
    - credit retirement or debt default occurs after the stop tick.

- `emerged_gold_fiat_credit_shadow_disables_issuer_credit`
  - place this in `shadow.rs` unit tests if private helpers are needed;
  - build `credit_disabled_scenario(&scenario)`;
  - assert `FiatPrint` is absent;
  - assert `SetIssuerPolicy` events in the neutralized scenario have
    `credit_enabled == false` and `fiscal_enabled == false`;
  - run the neutralized scenario and assert all records have zero
    `fiat_credit_issued`, zero `fiat_fiscal_issued`, and zero fiat loan trades.

### Existing Matrix Updates

Update `praxsim-core/tests/m3_ledgers.rs`:

- add both new scenarios to `M3_SCENARIOS`;
- add expected post-tick regimes:
  - `EmergedGoldFractionalReserve -> FractionalConvertible`;
  - `EmergedGoldFiatCreditExpansion -> Fiat`;
- include `EmergedGoldFractionalReserve` in the fractional bank branch;
- include `EmergedGoldFiatCreditExpansion` in the fiat branch.

Update `praxsim-core/tests/m3_invariants.rs`:

- include both scenarios in `money_ledgers_reconcile_every_tick`;
- add targeted invariant wrappers for the M8 versions of:
  - fiduciary expansion opens a rate gap;
  - fiat credit expands then stops then busts.

Do not change `golden_m3_series_is_stable` unless a shared-code behavior change
is deliberately accepted. Adding new scenarios should not change the existing
`fiat-credit-expansion` hash.

Update CLI tests in `praxsim/src/main.rs`:

- help text lists both new scenario names;
- `scenarios` output includes both names and descriptions;
- `run emerged-gold-fractional-reserve -f csv` has the M3 CSV header;
- `run emerged-gold-fractional-reserve --bank-tape` has bank audit rows;
- `run emerged-gold-fiat-credit-expansion -f table` includes `fiat` regime and
  positive fiat credit issuance;
- `run emerged-gold-fiat-credit-expansion --money-tape` has the money-tape
  header;
- `metrics emerged-gold-fiat-credit-expansion -f table` includes regime/TMS rows;
- sweep by `issuer-credit-per-tick` changes total fiat credit issued for the new
  scenario.

## Documentation Updates

Update `/home/master/p/praxsim/README.md`:

- add M8 to the milestones list;
- add both new scenarios to the M3 scenario table;
- extend the "Emerged-gold M3 bridge" section with an "Emerged-gold credit
  ladder" subsection;
- state clearly that M8 may append a credit-cycle cohort and that add-on specie
  is accounted separately from the 16-unit bridge base;
- add example commands from the CLI section above.

Update `/home/master/p/plan.md`:

- mark Phase 2C/M8 as implemented once code and tests land;
- summarize the two scenarios and their causal claims;
- preserve the M7 caveat that fiat-first displacement was not yet ABCT;
- add a new caveat for M8 if add-on specie exists.

## Acceptance Criteria

The implementation is complete when all of the following are true:

- `emerged-gold-fractional-reserve` and
  `emerged-gold-fiat-credit-expansion` appear in `prax scenarios`;
- both run through the M3 path, not V2;
- agents 1-10 in both scenarios exactly match `emerged_gold_bridge_agents()`;
- the bridge contributes exactly `Gold(16)` specie and `stock[GOLD] == 0`;
- any add-on specie is separately measured and documented;
- the fractional scenario has bank credit, demand claims, fiduciary media, no
  public fiat, and a positive shadow gap on active bank-credit ticks;
- the fiat-credit scenario has fiat credit, no fiscal issuance, no bank
  fiduciary claims, a positive shadow gap, structure lengthening above shadow,
  a stop event, later abandonment, and capital consumption;
- credit first receivers are tagged for both bank and issuer credit;
- M3 ledger reconciliation holds for every tick of both scenarios;
- M4 metrics and sweeps work without M8-only rendering branches;
- M6/M7 bridge tests stay green;
- the existing M3 golden hash is unchanged unless the PR explicitly documents a
  shared behavior change.

## Verification Commands

Run from `/home/master/p/praxsim`:

```bash
cargo fmt --all
cargo test
cargo run -p praxsim -- scenarios
cargo run -p praxsim -- run emerged-gold-fractional-reserve -f table
cargo run -p praxsim -- run emerged-gold-fractional-reserve --bank-tape
cargo run -p praxsim -- run emerged-gold-fractional-reserve --loan-tape
cargo run -p praxsim -- metrics emerged-gold-fractional-reserve -f table
cargo run -p praxsim -- sweep emerged-gold-fractional-reserve --vary bank-credit-per-tick=0,1,2 -f csv
cargo run -p praxsim -- run emerged-gold-fiat-credit-expansion -f table
cargo run -p praxsim -- run emerged-gold-fiat-credit-expansion --money-tape
cargo run -p praxsim -- run emerged-gold-fiat-credit-expansion --loan-tape
cargo run -p praxsim -- metrics emerged-gold-fiat-credit-expansion -f table
cargo run -p praxsim -- sweep emerged-gold-fiat-credit-expansion --vary issuer-credit-per-tick=0,1,2,3 -f csv
cargo run -p praxsim -- run emerged-gold-sound-control -f table
cargo run -p praxsim -- run emerged-gold-fiat-displacement -f table
cargo run -p praxsim -- run menger-gold-money -f csv
```

If the sweep commands reveal that zero credit still produces a bust, the
scenario is overfitted or the assertion is wrong. Base/fiscal money and ordinary
commodity credit may redistribute and reprice, but the ABCT bust claim in M8
must depend on circulation credit entering the loan/project channel.

## Handoff Notes

The critical design choice is honesty about the add-on cohort. A pure 10-agent
bridge is too small to carry the full M3 boom/bust chain without either
retuning the bridge or smuggling in a rate anchor. Preserve the bridge exactly,
append only the minimum extra credit-cycle agents needed, and expose the split
in tests.

The tests should prove causal ordering, not particular magnitudes. If a future
refactor changes exact trade counts but the bridge remains exact and the credit
chain still runs in the same order, M8 should remain green.

The next milestone after M8 can decide whether to add
`emerged-gold-suspension-of-convertibility`, redemption/leverage mechanics, or a
runtime V2-to-M3 bridge. Do not pull those into M8.
