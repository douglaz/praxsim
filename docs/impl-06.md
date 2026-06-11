# Implementation Spec 06: M4 Quantitative Instrument, Sweeps, and Audit Exports

## Status

This spec is the next milestone after M3. It was written after reviewing the current
docs and code on 2026-06-03.

Current implementation state:

- M0-M3 are implemented in `praxsim/`.
- `concerns2.md` says the post-M3 fiat-credit retirement and credit-receiver tagging
  concerns are resolved in `88dcc10`.
- `concerns.md` names M4 as the next milestone: Gini/Lorenz, sectoral price
  dispersion, idle-factor/unemployment proxy, parameter sweeps, and richer export.
- `concerns.md` also leaves one latent M3 hardening item: bank/issuer loan
  origination near `u64::MAX` needs a checked pre-commit guard before larger sweeps.
- `praxsim-core/src/metrics.rs` already contains pure read-only integer helpers for
  agio, structure length, project profit, forecast error, TMS variance, and basket
  relative-price dispersion.
- `praxsim-core/src/record.rs` has `M3Record`, but no M4 distribution/sweep records.
- `praxsim-core/src/report.rs` renders M0-M3 tables/CSV and spot/loan/labor tapes,
  but no M4 metrics, money snapshot tape, bank tape, or sweep output.
- `praxsim/src/main.rs` exposes only `help`, `scenarios`, and `run`.

M4 is not a new economic-behavior milestone. It is a measurement milestone. It
must expose richer observations about the already implemented society without
letting those observations feed back into agent decisions.

## Review Addenda (patched before implementation, 2026-06-03)

These refine the spec after a code review; they OVERRIDE anything below that conflicts.

1. **Implement in TWO rb-lite phases** (the M3 lesson: a single run over this much
   surface ratchets the reviewer panel to max-rounds). Keep the spec's internal
   `Implementation Order`, but ship it as:
   - **Phase A — the metrics instrument.** Steps 1-5 + the source-gate test (step 8):
     overflow guard (+2 tests), the M4 record structs + `CantillonCohort` +
     `MetricObservation`, the `metrics.rs` read-only helpers, per-tick observation
     capture in the M3 run, `build_m4_records`, `render_m4`, and `prax metrics`
     (table+CSV, M3-only). Plus all overflow-guard / distribution / price / labor /
     source-gate tests. M3 invariants AND the M3 golden constant stay UNCHANGED.
   - **Phase B — audit tapes, sweeps, docs.** Steps 6-7 + 9: `--money-tape` /
     `--bank-tape` (records, `balance_snapshot` accessor, renderers, per-tick capture,
     CLI mutual-exclusion), `sweep.rs` + `prax sweep` + `render_sweep`, their tests, and
     the README/plan.md/concerns.md updates.
2. **`prax metrics` scenario gate uses `ScenarioName::kind() == ScenarioKind::MarketM3`.**
   That is EXACTLY the six listed scenarios. Note `sound-money-100pct` is
   `ScenarioKind::MarketM2` (it runs through the M2 path with an M3 view attached by
   `run_m3_with_shadow`), so it is intentionally OUT of scope for `prax metrics` in M4 —
   do not special-case it in. M0-M2 scenarios return the spec's error string.
3. **Tape flags: `--money-tape` / `--bank-tape` are M3-only and mutually exclusive with
   EVERY other tape flag**, including the existing `--tape` (the M1 spot tape at
   `main.rs:97`), `--spot-tape`, `--loan-tape`, `--labor-tape`, and each other. Requesting
   them on a non-M3 scenario is an error.
4. **Labor accounting is already single-sourced — keep it that way.** `Society`'s private
   `tick_labor_used: Vec<(AgentId,u32)>` is the ONE accumulator; both `allocate_direct_labor`
   (`society.rs:782`) and labor-market trades (`society.rs:1832`) feed it via
   `add_tick_labor_used`, and it is cleared at each tick start. Capture the labor
   observation at the END of `run_m3_tick` (after the labor phase, before the next tick
   clears it). Add a per-tick debug assertion that `labor_used == sum(tick_labor_used)`
   and `labor_used <= labor_capacity`. Do NOT introduce a second labor tally.
5. **M4 must not move M3 output.** Observation capture is read-only and post-decision: it
   must not consume RNG, reorder phases, or change any `M3Record` field. The
   `m3_invariants` golden test must stay at its current constant
   (`0x27c2_820c_7db0_795a`); if it moves, the capture touched live state and the change
   is a bug, not a golden update.

## Goal

Turn `praxsim` into a deterministic quantitative instrument for M3 runs:

1. Produce a per-tick M4 metrics series from live observations.
2. Report real-wealth distribution by named agents and Cantillon receiver cohorts.
3. Report sectoral relative-price dispersion from realized trades only.
4. Report an idle-labor proxy during booms and liquidations.
5. Run deterministic parameter sweeps over a small set of existing scenario knobs.
6. Add richer audit exports for money composition and bank state.
7. Harden bank/issuer credit origination against policy-counter overflow before
   scaling scenarios.

The milestone is complete when `prax metrics` and `prax sweep` exist, the M4 tests
are green, and every M3 invariant still holds.

## Non-Goals

Do not add new agent decision rules.

Do not add central-bank rate targeting, CPI targeting, exogenous price formulas,
aggregate demand curves, or any feedback path from metrics into action.

Do not replace ordinal valuation with utility, floats, ratios from borrowing
capacity, or cardinal welfare.

Do not introduce a broad scenario DSL in M4. Sweeps mutate a small whitelist of
existing built-in scenario fields.

Do not add `clap`, `serde`, `serde_json`, or other dependencies by default. The
workspace remains pure std by default. Optional JSON export may be added only
behind a non-default `export-serde` feature.

Do not scale population size until the overflow guard is in place and tested.

## Economic Semantics

M4 measures consequences. It does not decide.

All M4 calculations must be read-only functions over:

- current named agents,
- current ledgers,
- current banks/issuers,
- current projects/debts,
- realized spot/loan/labor trades,
- the existing credit-disabled shadow series after it has been attached.

M4 must preserve the M3 distinction between:

- base money,
- demand claims,
- fiduciary media,
- fiat fiscal issue,
- fiat credit issue,
- credit retirement,
- commodity credit.

M4 must preserve the M3 rule that the authoritative ABCT gap is:

```text
shadow_natural_rate_bps - market_rate_bps
```

The in-tick natural-rate proxy remains a contaminated live indicator. M4 may render
it if already present, but M4 sweep summaries and assertions must use the shadow
counterfactual fields when judging the ABCT gap.

## Data Model

### New Records

Add M4 records in `praxsim-core/src/record.rs`.

Recommended names:

```rust
pub struct M4Record { ... }
pub struct AgentWealthRecord { ... }
pub struct BankAuditRecord { ... }
pub struct MoneyAuditRecord { ... }
pub struct SweepRecord { ... }
```

`M4Record` is the primary per-tick table/CSV row. It should contain scalar metrics
only, so table and CSV output stay stable. Keep per-agent and per-bank detail in
separate audit records.

Required `M4Record` fields:

```rust
pub struct M4Record {
    pub tick: u64,
    pub regime: Regime,

    // M3 money/cycle fields copied or derived from M3Record.
    pub tms: Gold,
    pub public_specie: Gold,
    pub public_fiat: Gold,
    pub demand_claims: Gold,
    pub fiduciary: Gold,
    pub bank_credit_issued: Gold,
    pub fiat_credit_issued: Gold,
    pub fiat_fiscal_issued: Gold,
    pub credit_retired: Gold,
    pub market_rate_bps: Option<i64>,
    pub shadow_natural_rate_bps: Option<i64>,
    pub shadow_rate_gap_bps: Option<i64>,
    pub structure_length_ticks_x100: u64,

    // Production and liquidation.
    pub active_projects: u32,
    pub waiting_projects: u32,
    pub mature_projects: u32,
    pub sold_projects: u32,
    pub abandoned_projects: u32,
    pub bust_abandoned_projects: u32,
    pub capital_labor_consumed: u32,
    pub capital_goods_consumed: u32,
    pub debts_defaulted: u32,
    pub project_debts_defaulted: u32,

    // Distribution.
    pub agent_count: u32,
    pub early_receiver_count: u32,
    pub late_receiver_count: u32,
    pub non_receiver_count: u32,
    pub real_wealth_gini_bps: Option<u32>,
    pub lorenz_bottom_50_share_bps: Option<u32>,
    pub lorenz_top_10_share_bps: Option<u32>,
    pub early_receiver_mean_real_wealth: i128,
    pub late_receiver_mean_real_wealth: i128,
    pub non_receiver_mean_real_wealth: i128,
    pub early_late_real_wealth_gap: i128,
    pub early_receiver_mean_realized_delta: i128,
    pub late_receiver_mean_realized_delta: i128,

    // Prices.
    pub tick_price_dispersion_bps: Option<u64>,
    pub cumulative_price_dispersion_bps: Option<u64>,
    pub tick_sector_price_dispersion_bps: Option<u64>,
    pub cumulative_sector_price_dispersion_bps: Option<u64>,
    pub unpriced_stock_units: u32,

    // Labor.
    pub labor_capacity: u32,
    pub labor_used: u32,
    pub idle_labor_units: u32,
    pub idle_labor_bps: Option<u32>,
}
```

If implementation pressure requires trimming table columns, keep all fields in the
record and render only the highest-signal subset in table format. CSV must include
every `M4Record` field in a stable order.

### Metric Observations

Do not compute all per-tick metrics from the final `Society`. Final state is not
enough to reconstruct each tick's agent wealth, labor use, or price state.

Add a per-tick observation capture to `Society`, or an equivalent read-only
structure, pushed at the end of each M3 tick:

```rust
pub struct MetricObservation {
    pub tick: u64,
    pub agent_wealth: Vec<AgentWealthRecord>,
    pub labor_capacity: u32,
    pub labor_used: u32,
    pub idle_labor_units: u32,
    pub tick_price_dispersion_bps: Option<u64>,
    pub cumulative_price_dispersion_bps: Option<u64>,
    pub tick_sector_price_dispersion_bps: Option<u64>,
    pub cumulative_sector_price_dispersion_bps: Option<u64>,
    pub unpriced_stock_units: u32,
}
```

`MetricObservation` is data capture only. It must not be imported by planning,
market matching, agio, bundle appraisal, ledger mutation, bank policy, or issuer
policy.

After `run_m3_with_shadow` attaches the shadow series, build `M4Record`s by zipping:

- `society.m3_records`,
- `society.metric_observations`.

If `Society` instead stores `m4_records` directly, `attach_shadow` must update the
matching shadow fields in both `m3_records` and `m4_records`.

### Agent Wealth Records

Use named agents, not aggregate buckets.

```rust
pub enum CantillonCohort {
    EarlyReceiver,
    LateReceiver,
    NonReceiver,
}

pub struct AgentWealthRecord {
    pub tick: u64,
    pub agent: AgentId,
    pub cohort: CantillonCohort,
    pub primary_role: Option<Role>,
    pub spendable_money: Gold,
    pub stock_value: u128,
    pub real_wealth: i128,
    pub realized_delta: i128,
    pub unpriced_stock_units: u32,
}
```

`primary_role` is `agent.roles.first().copied()`. It is a reporting label only.

## Metric Semantics

### Real Wealth

M4 must distinguish current real wealth from realized-basket delta.

Current real wealth is an asset-position measure:

```text
real_wealth = spendable_money + value(current non-money stock at realized prices)
```

Rules:

- In M3 runs, `spendable_money` comes from `MoneySystem::spendable_total(agent.id)`.
  Do not rely on `agent.gold` if a ledger is present except as a reconciled cache.
- In non-ledger runs, use `agent.gold`.
- Exclude the designated money good from stock valuation to avoid double counting.
- Value non-money stock by the last realized spot price for that good up to and
  including the current tick.
- If a good has no realized price yet, value that good at zero and add its quantity
  to `unpriced_stock_units`.
- Use integer arithmetic. Use `u128`/`i128` internally and checked operations where
  products can overflow.

Do not subtract open future debts from `real_wealth` in M4. Doing that honestly
would require a present valuation of future liabilities, which is exactly the kind
of scalar discount rule this project avoids unless it is derived from ordinal
appraisal. Debt burden remains visible through open/defaulted debt records, credit
retirement, and bad-debt metrics.

Realized-basket delta:

The existing M3 `mean_realized_basket_delta` logic is useful because it accounts
for current holdings plus consumed real goods. M4 should expose the same cohort
delta semantics as fields named `*_realized_delta`, not as current wealth.

If helper visibility needs to change, move the valuation helpers into
`metrics.rs` or add narrow `pub(crate)` helper functions. Do not duplicate subtly
different valuation formulas.

### Cantillon Cohorts

Build cohorts from `society.cantillon_receipts`.

Definitions:

- `EarlyReceiver`: an agent that appears on any receipt at the first receipt tick.
- `LateReceiver`: an agent that appears on a later receipt tick and is not early.
- `NonReceiver`: every other agent.

Credit-channel receipts were added in the M3 follow-up. M4 must use all receipt
sources:

- `CreditSource::FiatFiscal`,
- `CreditSource::BankFiduciary`,
- `CreditSource::FiatCredit`.

Commodity credit is not new money and must not create a Cantillon receipt.

### Gini

`real_wealth_gini_bps` is the Gini coefficient over current `real_wealth` values,
scaled by 10,000 basis points.

For M4, all real-wealth values should be non-negative under normal scenarios. If a
future scenario can produce negative net worth, offset all values by
`abs(min_wealth)` before computing Gini and document that offset in the helper name.
For M4 built-ins, prefer an assertion or unit test proving no negative current
wealth occurs.

Definition:

```text
diff_sum = sum_i sum_j abs(wealth_i - wealth_j)
denom = 2 * n * sum_i wealth_i
gini_bps = diff_sum * 10_000 / denom
```

Return `Some(0)` when `n == 0` or total wealth is zero. Return `None` on checked
arithmetic overflow.

### Lorenz Points

M4 does not need a full Lorenz curve file. It needs two compact points:

- `lorenz_bottom_50_share_bps`,
- `lorenz_top_10_share_bps`.

Sort current wealth ascending.

Rules:

- `bottom_50_count = n / 2`.
- `top_10_count = max(1, n.div_ceil(10))` when `n > 0`.
- Share basis points = `group_sum * 10_000 / total_sum`.
- Return `Some(0)` if total wealth is zero.
- Return `None` on checked arithmetic overflow.

### Sectoral Price Dispersion

Existing `basket_relative_price_dispersion(&[Trade])` remains the baseline
good-level price dispersion helper. M4 adds sectoral dispersion.

Sector map for M4:

- `FOOD`: consumer sector.
- `WOOD`, `NET`: capital sector.
- designated money good: excluded.
- unknown goods: other sector.

For a set of spot trades:

1. Group trades by sector.
2. For each sector with positive quantity, compute average realized price as
   `total_gold_paid / total_qty`.
3. Compute a weighted relative dispersion across sector average prices, using
   sector quantities as weights.
4. Return `None` if fewer than two non-money sectors traded.

Produce both:

- tick-only sectoral dispersion from spot trades in that tick,
- cumulative sectoral dispersion from all realized spot trades up through that tick.

No price index may use hypothetical prices, book quotes, beliefs, or shadow prices.
Only executed spot trades count.

### Idle Labor Proxy

`idle_labor_bps` is a proxy, not a macroeconomic unemployment theory.

Per tick:

```text
labor_capacity = sum(agent.labor_capacity)
labor_used = sum(tick_labor_used_by_agent)
idle_labor_units = labor_capacity.saturating_sub(labor_used)
idle_labor_bps = idle_labor_units * 10_000 / labor_capacity
```

If `labor_capacity == 0`, return `None`.

The existing `Society::tick_labor_used` accounting must remain the source of truth.
Do not infer labor use from project counts alone. Labor sold through the labor market
and direct/project labor must both be represented exactly once.

## Overflow Guard

Before implementing sweeps, harden bank/issuer credit origination.

The problem to guard:

- `apply_bank_fiduciary_loan` and `apply_issuer_fiat_credit_loan` stage ledger and
  bank/issuer mutations first.
- `LoanReservations::commit_bank_fiduciary` and
  `LoanReservations::commit_issuer_fiat_credit` then update per-tick policy counters
  with checked addition.
- If the counter addition overflows late, the trade fails. Current scenarios use
  tiny amounts, but M4 sweeps and larger populations should not rely on that.

Required fix:

1. Add a pre-commit check that validates the per-tick policy counter can accept
   `amount` before staging ledger/bank/issuer mutations.
2. Keep the existing capacity checks.
3. Ensure any open policy reservation is not released unless the commit will
   succeed.
4. Add tests proving failed overflow origination leaves all of these unchanged:
   money ledger snapshot, bank/issuer balance sheet, reservation open amount,
   policy counter, agent spendable money, debt count, and loan trade count.

Acceptance test names:

- `bank_fiduciary_counter_overflow_does_not_mutate_ledger`
- `issuer_credit_counter_overflow_does_not_mutate_ledger`

These tests can live in `timemarket.rs` because that is where origination applies.

## CLI

Keep the hand-rolled parser in `praxsim/src/main.rs`.

### `prax metrics`

New command:

```text
prax metrics <scenario> [-p PERIODS] [-s SEED] [-f table|csv] [-o FILE]
```

M4 `metrics` should initially accept M3 scenarios:

- `commodity-credit-neutral`,
- `fractional-reserve`,
- `suspension-of-convertibility`,
- `fiat-credit-expansion`,
- `fiat-fiscal-cantillon`,
- `cantillon-isolation`.

If given M0-M2 scenarios, return a clear error:

```text
metrics is available for M3 scenarios in M4
```

`prax metrics` must call `run_m3_with_shadow`, build M4 records after shadow attach,
and render `M4Record`s.

Table output should be compact. Suggested table columns:

```text
tick regime tms sh_gap len_x100 active bust lost_lab defaults gini bottom50 top10 early late e_l_gap px_disp sec_disp idle_bps
```

CSV output must contain every scalar `M4Record` field in a stable order.

### `prax sweep`

New command:

```text
prax sweep <scenario> --vary KEY=VALUES [--vary KEY=VALUES ...] [-p PERIODS] [-s SEED] [-f table|csv] [-o FILE]
```

`VALUES` is a comma-separated list of unsigned integers.

Support this whitelist in M4:

- `issuer-credit-per-tick`: mutates every `SetIssuerPolicy.policy.max_credit_issue_per_tick`.
- `bank-credit-per-tick`: mutates every `SetBankCreditPolicy.policy.max_new_fiduciary_per_tick`.
- `reserve-ratio-bps`: mutates every `SetReserveRatio.ratio`.
- `fiscal-print`: mutates every `FiatPrint.amount` and any matching fiscal issuer
  policy cap that would otherwise block that amount.

Rules:

- Reject unknown keys.
- Reject empty value lists.
- Reject negative values.
- Reject values that do not fit in the target type.
- Reject `--vary` when the scenario has no matching event to mutate.
- If multiple `--vary` flags are supplied, run the Cartesian product in CLI order.
- The run order must be deterministic and stable.
- Each scenario variant must still call `run_m3_with_shadow`.

`SweepRecord` should summarize each run:

```rust
pub struct SweepRecord {
    pub scenario: &'static str,
    pub seed: u64,
    pub periods: u64,
    pub variables: Vec<(SweepKey, u64)>,
    pub final_tms: Gold,
    pub final_fiduciary: Gold,
    pub final_public_fiat: Gold,
    pub total_bank_credit_issued: Gold,
    pub total_fiat_credit_issued: Gold,
    pub total_fiat_fiscal_issued: Gold,
    pub total_credit_retired: Gold,
    pub max_shadow_rate_gap_bps: Option<i64>,
    pub max_structure_length_ticks_x100: u64,
    pub total_bust_abandoned_projects: u32,
    pub final_abandoned_projects: u32,
    pub final_debts_defaulted: u32,
    pub final_project_debts_defaulted: u32,
    pub final_capital_labor_consumed: u32,
    pub final_capital_goods_consumed: u32,
    pub final_real_wealth_gini_bps: Option<u32>,
    pub final_early_late_real_wealth_gap: i128,
    pub max_idle_labor_bps: Option<u32>,
    pub max_sector_price_dispersion_bps: Option<u64>,
}
```

Table output may render `variables` as `key=value;key=value`. CSV must render a
stable `variables` string with no spaces.

M4 does not require monotonic economic assertions for every sweep knob. It requires
deterministic sweep output and at least one directional test where the existing
scenario supports it robustly.

## Audit Exports

Add richer audit exports to `prax run` for M3 scenarios.

New flags:

```text
--money-tape
--bank-tape
```

These flags are mutually exclusive with `--loan-tape`, `--labor-tape`, and
`--spot-tape`.

### Money Tape

This is a per-agent per-tick money snapshot, not an event log.

`MoneyAuditRecord` fields:

```rust
pub struct MoneyAuditRecord {
    pub tick: u64,
    pub agent: AgentId,
    pub public_specie: Gold,
    pub public_fiat: Gold,
    pub demand_claims: Gold,
    pub spendable_money: Gold,
}
```

Rows must be sorted by `(tick, agent)`.

Current `MoneySystem` exposes `spendable_total`, but reports also need the
composition of each named agent's balance. Add a narrow read-only accessor, for
example:

```rust
pub fn balance_snapshot(&self, agent: AgentId) -> Option<AgentMoneyBalance>
```

or a sorted `agent_balance_snapshots()` method. Do not expose mutable ledger
internals.

Capture money audit rows at the end of each M3 tick. Final ledger state is not
enough to reconstruct per-tick money composition.

CSV header:

```text
tick,agent,public_specie,public_fiat,demand_claims,spendable_money
```

Table output is not required for tapes; existing tapes are CSV-only, so keep these
CSV-only too.

### Bank Tape

This is a per-bank per-tick balance-sheet snapshot.

`BankAuditRecord` fields:

```rust
pub struct BankAuditRecord {
    pub tick: u64,
    pub bank: BankId,
    pub reserves: Gold,
    pub demand_deposits: Gold,
    pub time_deposits: Gold,
    pub loans_outstanding: Gold,
    pub fiduciary_issued: Gold,
    pub reserve_ratio_bps: ReserveRatioBps,
    pub convertible: bool,
    pub policy_enabled: bool,
    pub policy_max_new_fiduciary_per_tick: Gold,
}
```

Rows must be sorted by `(tick, bank)`.

Capture bank audit rows at the end of each M3 tick. Final bank state is not enough
to reconstruct reserve-ratio, convertibility, or policy changes over time.

CSV header:

```text
tick,bank,reserves,demand_deposits,time_deposits,loans_outstanding,fiduciary_issued,reserve_ratio_bps,convertible,policy_enabled,policy_max_new_fiduciary_per_tick
```

## Module Plan

### `praxsim-core/src/metrics.rs`

Add pure helpers:

- `realized_price_table(trades: &[Trade], through_tick: Option<u64>)`.
- `agent_current_real_wealth(...)`.
- `agent_realized_delta(...)` if existing helpers are moved.
- `cantillon_cohorts(receipts: &[CantillonReceipt], agents: &[Agent])`.
- `gini_bps(values: &[i128]) -> Option<u32>`.
- `lorenz_bottom_50_share_bps(values: &[i128]) -> Option<u32>`.
- `lorenz_top_10_share_bps(values: &[i128]) -> Option<u32>`.
- `sector_price_dispersion_bps(trades: &[Trade], money_good: GoodId) -> Option<u64>`.
- `idle_labor_bps(capacity: u32, used: u32) -> Option<u32>`.
- `build_m4_records(society: &Society) -> Vec<M4Record>` or an equivalent function
  that cannot be called until shadow has been attached.

Keep this module read-only. It may inspect records and snapshots. It may not mutate
agents, ledgers, banks, issuers, debts, projects, order books, or reservations.

### `praxsim-core/src/sweep.rs`

Add a new core module for sweep data structures and scenario mutation.

Required public API:

```rust
pub enum SweepKey { ... }
pub struct SweepAxis { pub key: SweepKey, pub values: Vec<u64> }
pub fn apply_sweep_values(scenario: &mut MarketScenario, values: &[(SweepKey, u64)]) -> Result<(), String>;
pub fn run_sweep(scenario: MarketScenario, axes: &[SweepAxis]) -> Result<Vec<SweepRecord>, String>;
```

`sweep.rs` may call `run_m3_with_shadow` and M4 metric builders. It must not be
imported by decision modules.

If adding `sweep.rs`, update `praxsim-core/src/lib.rs`.

### `praxsim-core/src/report.rs`

Add:

- `render_m4(records: &[M4Record], format: OutputFormat) -> String`.
- `render_sweep(records: &[SweepRecord], format: OutputFormat) -> String`.
- `render_money_tape(records: &[MoneyAuditRecord]) -> String`.
- `render_bank_tape(records: &[BankAuditRecord]) -> String`.

Use existing table/CSV style. Keep CSV headers stable and explicit.

### `praxsim/src/main.rs`

Add command dispatch for `metrics` and `sweep`.

Update `help_text()` with:

```text
prax metrics <scenario> [-p PERIODS] [-s SEED] [-f table|csv] [-o FILE]
prax sweep <scenario> --vary KEY=VALUES [--vary KEY=VALUES ...] [-p PERIODS] [-s SEED] [-f table|csv] [-o FILE]
```

Update `run` parsing with `--money-tape` and `--bank-tape`.

Keep all error messages deterministic. CLI tests should assert useful substrings,
not full help text.

### `praxsim/README.md`

Update the README after implementation:

- Add M4 to the milestones list.
- Add `prax metrics` and `prax sweep` examples.
- Add `--money-tape` and `--bank-tape` examples.
- State that M4 metrics are read-only and never feed decisions.

### Parent Docs

After implementation, update:

- `plan.md`: mark M4 implemented and add any exact command examples that shipped.
- `concerns.md`: mark Concern 6 resolved if the overflow guard landed.

Do not rewrite the older concern history.

## Source Gates

Add or extend source-gate tests so decision modules cannot import M4 measurement.

Decision modules that must not import `metrics`, `sweep`, M4 records, or shadow
analysis:

- `agent.rs`,
- `agio.rs`,
- `bundle.rs`,
- `capital.rs`,
- `factor.rs`,
- `market.rs`,
- `timemarket.rs`,
- `bank.rs`,
- `issuer.rs`.

The gate should fail on these patterns in those files:

```text
metrics::
crate::metrics
sweep::
crate::sweep
M4Record
SweepRecord
real_wealth_gini
lorenz
idle_labor_bps
sector_price_dispersion
```

`society.rs` may call metric observation builders at the end of a tick, after all
decisions and trades have happened. It must not use M4 outputs to branch on agent
actions.

## Acceptance Tests

Add tests with these names or very close equivalents.

### Overflow Guard

- `bank_fiduciary_counter_overflow_does_not_mutate_ledger`
- `issuer_credit_counter_overflow_does_not_mutate_ledger`

These must assert no partial mutation on failed origination.

### Distribution

- `gini_is_zero_for_equal_real_wealth`
- `gini_rises_under_fiat_fiscal_cantillon`
- `lorenz_points_are_stable_for_known_distribution`
- `credit_channel_receipts_feed_m4_cohort_metrics`

The credit-channel test should use `fiat-credit-expansion` or a small constructed
credit scenario. It must prove that bank/issuer credit receipts can affect M4
cohort counts or cohort wealth fields. It does not need to assert a large magnitude.

### Prices

- `sector_price_dispersion_uses_realized_trades_only`
- `sector_price_dispersion_returns_none_with_one_sector`
- `sectoral_price_dispersion_peaks_at_or_after_boom`

The boom peak test may assert a directional window rather than an exact tick:
dispersion during/after credit expansion must exceed the initial pre-expansion
baseline for the chosen M3 scenario.

### Labor

- `idle_labor_bps_counts_unused_capacity`
- `idle_labor_proxy_rises_after_credit_stop`

The second test should target `fiat-credit-expansion` if robust. If not robust
without scenario distortion, use a small constructed M3 fixture and document why.

### CLI and Reports

- `metrics_cli_outputs_csv_header`
- `metrics_cli_rejects_non_m3_scenario`
- `run_money_tape_outputs_agent_money_rows`
- `run_bank_tape_outputs_bank_rows`
- `m3_tape_flags_are_mutually_exclusive_with_money_and_bank_tapes`

### Sweeps

- `sweep_rejects_unknown_key`
- `sweep_rejects_empty_values`
- `sweep_rejects_key_without_matching_event`
- `sweep_is_deterministic`
- `sweep_outputs_all_cartesian_rows`
- `sweep_issuer_credit_capacity_changes_fiat_credit_issued`

For determinism, run the same sweep twice and compare the full CSV string.

### Purism / Regression

- Existing M3 invariant suite must remain green.
- Existing golden M3 series must not change unless the implementation intentionally
  changes observable records. M4 should not need to change M3 golden output.
- Add `m4_source_gate_keeps_metrics_out_of_decisions`.

## Verification Commands

Implementation agents must run:

```bash
cd /home/master/p/praxsim
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
cargo run -p praxsim -- metrics fiat-credit-expansion -f table
cargo run -p praxsim -- metrics fiat-fiscal-cantillon -f csv
cargo run -p praxsim -- sweep fiat-credit-expansion --vary issuer-credit-per-tick=0,1,2,3 -f csv
cargo run -p praxsim -- run fiat-credit-expansion --money-tape
cargo run -p praxsim -- run fractional-reserve --bank-tape
```

The final implementation report should include:

- whether M3 invariants still pass,
- whether M3 golden output changed,
- one sample `metrics` command,
- one sample `sweep` command,
- any M4 table columns intentionally omitted from table output but present in CSV.

## Implementation Order

Use this order to keep failures localized:

1. Add the overflow guard and its two tests.
2. Add record structs and metric helper unit tests.
3. Add per-tick metric observation capture in M3 runs.
4. Add `build_m4_records` and report renderers.
5. Add `prax metrics`.
6. Add money and bank tapes.
7. Add `sweep.rs` and `prax sweep`.
8. Add source-gate tests.
9. Update README and parent docs.
10. Run full verification.

Do not proceed to population scaling or broad sweep examples until steps 1-8 are
green.

## Handoff Notes

M4's most important boundary is this: metrics are a window, not a steering wheel.
If an implementation needs a metric inside a decision module, that is a design bug
for this milestone.

The strongest early win is not JSON. It is stable CSV with exact integer fields that
can be plotted externally. Optional `export-serde` can come after table/CSV is
green and guarded behind a non-default feature.

Keep naming honest:

- "real wealth" means current property position valued at realized prices.
- "realized delta" means current holdings plus consumed real goods, matching the
  existing M3 cohort-delta intuition.
- "idle labor" is a proxy for unused factor capacity, not a complete employment
  theory.

The M3 headline scenario must remain the benchmark. M4 should make it easier to see
the distributional and structural effects of credit expansion, not move the story.
