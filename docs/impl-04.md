# Implementation Spec 04: M2.5 Ordinal Project-Bundle Appraisal

## Status

This is the next milestone after `impl-03.md`.

Current source truth:

- `impl-03.md` implemented M2: commodity-credit time markets, roundabout production, project P&L, deterministic reports, and sound-money controls.
- `concerns.md` records the M2 hardening pass as complete in commit `b54f59d`.
- The remaining known limitation is Option C from `concerns.md`: a cash-poor entrepreneur cannot honestly borrow to fund a project it values, because M2 correctly made `present_value` a lending-only lower bound.
- Existing M2 scenarios must remain valid. In particular, `roundabout-capital` stays a self-funded saver-capitalist plus a separate consumer borrower.

This milestone should be implemented before M3 banking/fiat/ABCT. It gives M3 a cleaner entrepreneurial calculation base without reintroducing scalar present-value shortcuts.

## Goal

Add an ordinal project-bundle appraisal mechanism that lets an agent evaluate this whole action bundle:

1. Borrow present gold from an actual saver.
2. Use the borrowed present gold to advance wages and/or inputs into a roundabout project.
3. Wait through the project period.
4. Sell the produced output for actual market gold.
5. Repay the future debt from actual later gold.
6. Compare the resulting temporal endowment against the agent's value scale.

The acceptance test for this milestone is a new sound-money scenario where a cash-poor capitalist starts and completes a roundabout project only because project-purpose commodity credit was advanced by savers. The project loan must be traceable, the debt must be a real payable, the project must sell output for actual gold, and repayment/default must use the existing debt-settlement machinery.

## Non-Goals

Do not add any of these in this milestone:

- Banks.
- Fractional reserves.
- Fiduciary media.
- Fiat money.
- Central-bank policy.
- Exogenous interest-rate targeting.
- Cantillon regime ladders.
- ABCT shadow-counterfactual benchmarks.
- Aggregate metrics that feed back into agent decisions.

M2.5 remains a sound-money, commodity-credit model.

## Design Commitments

### 1. Keep `present_value` Lending-Only

Do not undo the M2 fix in `praxsim-core/src/agio.rs`.

`AgioSchedule::present_value` must remain a lower bound derived only from lending quotes. Borrowing quotes must never be treated as evidence that an agent values a future receipt at that present amount.

Required regression:

- `present_value_does_not_use_borrowing_capacity_as_lower_bound` continues to pass.
- Add or keep a test proving a borrow-only agent has `present_value(...) == None`.

### 2. Appraise Bundles, Not Scalars

The new mechanism must not ask "what is this future receipt worth in present gold?" as a scalar lookup.

It must ask whether a complete action bundle improves the agent's ranked want satisfaction:

- Current endowment.
- Current inputs committed to the project.
- Present gold borrowed for the project.
- Future expected sale proceeds from the project.
- Future debt due from the project loan.
- Existing debts and reservations.
- Existing stock and money wants.

The result is an ordinal accept/reject decision plus a maximum future due the agent is willing to promise for a specific present project-funding advance.

### 3. Project Loans Are Commodity Credit

Every project loan must transfer actual lender gold to the borrower.

No new money stock is created. No claim-money appears. No bank balance sheet appears. Total gold must remain conserved tick by tick.

### 4. Purpose Is an Audit and Reservation Handle

Loan purpose is not a separate kind of money. A project-purpose loan still transfers ordinary gold.

However, the simulator needs the purpose tag to:

- Prove the entrepreneur actually borrowed for the project.
- Prevent project-funding proceeds from being re-lent or spent by unrelated planner paths before the chosen project can use them.
- Link later debt settlement/default to the project-funding story.

### 5. Expected Revenue Is Only a Forecast

Bundle appraisal may use expected future project sale revenue as a forecast.

The ledger must not book expected revenue as actual money or a guaranteed receivable. Actual project profit and debt settlement must still come from real spot trades and real debt settlement.

If the project fails to sell output, the project loan can default.

## Current M2 Limitation

M2 does the right thing for scalar PV:

- `AgioSchedule::present_value` uses lending quotes only.
- A cash-poor agent with only borrowing capacity does not get a fake present-value number.
- `roundabout-capital` demonstrates roundabout production by self-funding the capitalist and demonstrates live commodity credit with a separate borrower.

The limitation is that a project the capitalist can value through lending-only PV is also one it can self-fund. A cash-poor entrepreneur cannot yet say:

"I do not have enough present gold, but if I borrow present gold, build this project, sell output later, and repay the debt, the resulting bundle satisfies a higher-ranked set of wants than my no-project path."

That is what M2.5 adds.

## Data Model

### Debt and Loan Purpose

Extend the time-market data structures with purpose metadata.

Suggested types in `praxsim-core/src/timemarket.rs`:

```rust
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct ProjectPlanId(pub u64);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LoanPurpose {
    Consumption,
    ProjectFunding(ProjectPlanId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DebtPurpose {
    Consumption,
    ProjectFunding {
        plan: ProjectPlanId,
        project: Option<M2ProjectId>,
    },
}
```

Apply the purpose to:

- `LoanOrder`.
- `LoanTrade`.
- `DebtContract`.

Default all existing non-project loans to `Consumption`.

When a project plan becomes a real `M2Project`, update any matching open project-funding debts from `project: None` to `project: Some(project_id)`.

If importing `M2ProjectId` into `timemarket.rs` creates an ownership cycle, put the shared IDs and purpose enums in a small neutral module, for example `praxsim-core/src/ids.rs` or `praxsim-core/src/purpose.rs`.

### Project Funding Plans

Add a pending project-plan layer outside `M2Project`.

Do not overload `M2ProjectState::Forming` for unfunded plans. The current capital invariant is useful: a started project has committed inputs debited and can be abandoned/salvaged cleanly.

Suggested type in `praxsim-core/src/capital.rs` or a new `praxsim-core/src/project_plan.rs`:

```rust
#[derive(Clone, Debug)]
pub struct ProjectFundingPlan {
    pub id: ProjectPlanId,
    pub owner: AgentId,
    pub line: ProjectLineId,
    pub created_tick: Tick,
    pub expires_tick: Tick,
    pub expected_revenue: Gold,
    pub input_cost_basis: Gold,
    pub required_labor: Labor,
    pub funding_horizon: u32,
    pub borrowed_gold: Gold,
    pub future_due_committed: Gold,
    pub reserved_gold: Gold,
    pub started_project: Option<M2ProjectId>,
}
```

The plan exists only to coordinate appraisal, loan posting, reservations, and eventual project start. Once it starts a real project, the real project remains the source of truth for production state and P&L.

### Project Funding Reservations

Project-purpose loan proceeds must be reserved until one of these happens:

- They are spent on the chosen project's inputs or labor.
- The project plan expires.
- The project becomes impossible and is cancelled.
- The project starts, later becomes unviable, and the reserved remainder is released or used according to the abandonment logic.

The reservation must be included in all existing "free gold" calculations:

- It must reduce spot-market bids.
- It must reduce ordinary consumption borrow/lend decisions.
- It must reduce unrelated project-start decisions.
- It must not reduce project-hire bids for the matching plan/project.

This may be implemented as a field on `ProjectFundingPlan` rather than a separate ledger, but it must be auditable in tests.

## Bundle Appraisal Semantics

Add a pure appraisal helper before wiring it into `Society`.

Recommended file:

- `praxsim-core/src/bundle.rs`

Recommended public surface:

```rust
pub struct ProjectBundleCandidate {
    pub owner: AgentId,
    pub line: ProjectLineId,
    pub present_advance: Gold,
    pub expected_revenue: Gold,
    pub input_cost_basis: Gold,
    pub required_labor: Labor,
    pub project_period: u32,
    pub loan_horizon: u32,
}

pub struct ProjectBundleQuote {
    pub purpose: LoanPurpose,
    pub present_advance: Gold,
    pub max_future_due: Gold,
    pub loan_horizon: u32,
    pub target_rank: usize,
}

pub fn appraise_project_bundle(/* explicit domain inputs */) -> Option<ProjectBundleQuote>;
```

Keep the function inputs explicit rather than letting the helper read all of `Society`. It should be unit-testable without running a full tick.

### Candidate Construction

A project bundle candidate is valid only if all of these hold:

- The line exists and is enabled for the current scenario.
- The owner has no active project and no active project plan for the same line.
- Required input goods are currently available or can be acquired by already-modeled planner paths. For this milestone, prefer the narrower rule: required input goods must already be in stock.
- The expected project revenue is derived from the owner's existing market expectations, as M2 already does for `expected_revenue`.
- The expected revenue is greater than zero.
- The candidate present advance is actual gold, normally `Gold(1)` per loan order.
- The candidate loan horizon is at least the project period, unless the scenario explicitly tests pre-sale refinancing/default. The default should be repayment after the project can mature and sell.

### Ordinal Acceptance Rule

The helper must compare temporal endowments, not scalar PV.

Build two hypothetical states for the owner:

1. Baseline: current stock, current gold, current debts, current reservations, and no new project bundle.
2. Bundle: baseline plus the candidate project action:
   - Present borrowed gold is available only for the project plan.
   - Required project inputs are removed from available stock if the plan is accepted and starts.
   - Expected future sale gold is added only as a forecasted future receipt for appraisal.
   - Future debt due is added as a payable at the chosen horizon.
   - Existing debts and reservations are still honored.

Then walk the owner's value scale in rank order.

Accept the bundle only if:

- It newly provides at least one want that baseline does not provide.
- The newly provided want is ultimately provided by the project's expected net future receipt, not merely by the borrowed present gold sitting idle.
- No higher-ranked want that baseline provided becomes unprovided.
- Any want made unprovided by the future debt due is lower-ranked than the newly provided project-backed want.
- Existing debt settlement obligations are respected before lower-ranked discretionary wants.

The returned `max_future_due` is the highest future due that still passes this ordinal test for the fixed `present_advance` and `loan_horizon`.

Important: the search for `max_future_due` may be numeric over integer gold units, but each candidate due must be accepted/rejected by the ordinal bundle rule. Do not compute it by calling `present_value`.

### Recommended construction (reuse the temporal provisioning predicate)

Do NOT re-derive temporal accounting. Build the two hypothetical states as
`agio::TemporalEndowment`s and reuse `agio::want_provisioned_temporally` — the same
predicate M2 already uses for receivables/payables:

- **Baseline** = the owner's current `(stock, gold, receivables, payables, tick)`.
- **Bundle** = baseline with:
  - `stock` MINUS the project's `input_goods` (committed/consumed by the project),
  - a HYPOTHETICAL receivable of `expected_revenue` due at the maturity tick
    (`tick + project_period`) — a forecast for appraisal only, never booked,
  - a HYPOTHETICAL payable of the candidate `future_due` at the loan-horizon tick,
  - `gold` UNCHANGED: the project loan is a wash for the owner (borrow present gold,
    immediately advance it as wages), so the borrowed present gold must NOT be left
    able to provision present consumption wants in the appraisal — it is committed to
    the project. The newly provided want must be a FUTURE (`Later`) want backed by
    the net `expected_revenue - future_due`, never by idle borrowed gold.

Accept iff the Bundle provisions a want that Baseline did not, that want is a future
want reachable only via the net project receipt, and no higher-ranked
baseline-provisioned want loses provisioning. `max_future_due` is the largest
`future_due` for which this still holds (integer search; each step judged by this
predicate, never by `present_value`). This construction structurally cannot call
`present_value` and is unit-testable on frozen inputs.

### Reach Rules

Reuse the M0/M1 "reach" idea carefully:

- Present borrowed gold can provision present gold wants only if the project plan is still considered the chosen means to a higher-ranked future want.
- Expected project sale proceeds can provision future gold wants at or after the project maturity tick.
- Expected project sale proceeds cannot provision current wants.
- Stockpiled output cannot be treated as future gold unless the spot-sale expectation exists.
- Debt due consumes future gold capacity at its due tick before lower-ranked discretionary future wants.

### Forecast Failure

The bundle appraisal is allowed to be wrong.

If expected revenue fails to realize:

- No ledger correction should pretend it did.
- The debt remains due.
- Existing default handling must apply.
- Metrics should show the loss/default.

This is required for M3, where distorted credit conditions must be able to make entrepreneurs wrong.

## Tick Integration

Preserve the M2 tick shape as much as possible.

Current M2 order:

1. Events and debt settlement.
2. Direct consumption/production.
3. Project maturation.
4. Schedules and abandonment.
5. Project planning/hiring and labor asks.
6. Spot market.
7. Loan market.
8. Record.

M2.5 should add project funding without letting same-tick loans bypass time.

Recommended integration:

### A. Maintain Existing Projects

Keep existing project maturation, abandonment, hiring, sales, P&L, and debt settlement behavior.

Do not make existing self-funded M2 projects depend on the new bundle path.

### B. Evaluate Project Funding Plans Before Loan Orders

During the loan-order phase, evaluate project-bundle candidates ONLY for eligible
entrepreneurs that did NOT already start or self-fund a project for the same line via
the existing M2 path this tick. This self-fund-vs-bundle gate is load-bearing:
`roundabout-capital`'s capitalist CAN self-fund (it holds capital), so it must never
reach the bundle path and never take a project-purpose loan — the
`roundabout_capital_remains_m2_self_funded` test guards exactly this. An entrepreneur
is bundle-eligible only when it cannot fund the next feasible funding step from its
own free (non-reserved) gold.

For each accepted candidate:

- Create or refresh a `ProjectFundingPlan`.
- Post one or more project-purpose borrow orders.
- Use `LoanPurpose::ProjectFunding(plan_id)`.
- Set `future_due <= quote.max_future_due`.

Prefer one-unit present advances for the first implementation. Multiple units can be acquired across ticks.

### C. Apply Filled Project Loans as Reserved Gold

When a project-purpose loan clears:

- Transfer gold from lender to borrower through the existing `apply_loan_trade`.
- Create the debt through the existing debt ledger.
- Increment the matching plan's `borrowed_gold`.
- Increment the matching plan's `reserved_gold`.
- Increment the matching plan's `future_due_committed`.

If the matching plan is missing or expired, the order should not have been posted. Add a defensive check anyway.

### D. Start Project on a Later Tick

Do not let a loan filled at the end of tick `t` fund labor earlier in the same tick.

At the next project-planning phase:

- If the plan has enough reserved/free project gold to pay the first feasible hire step and has required input goods, start the real `M2Project`.
- Debit input goods at start, as M2 does now.
- Set the project's `input_cost_basis` from the owner's belief at start.
- Link the plan's project-purpose debts to the new `M2ProjectId`.
- Keep remaining reserved project gold attached to that project for future wage advances.

The project may start before all labor is funded, as long as at least the next funding step is feasible.

### E. Spend Reserved Gold Only on the Project

Project hire bids for the matching project may use matching reserved gold.

Other bids may not.

Once the project is mature, sold, abandoned, or impossible:

- Release unused reserved gold back to ordinary owner gold only after all plan/project cleanup has happened.
- Keep existing debt due unchanged.

### F. Debt Settlement Remains Generic

Do not add special repayment code for project loans except for purpose-aware metrics.

At due tick:

- If the borrower has enough actual gold, debt settles.
- If not, existing default handling applies.

The desired scenario should tune project maturity, sale, and debt due so repayment is possible in the sound-money case.

## Scenario: `borrow-to-build`

Add a new built-in scenario:

```text
borrow-to-build
```

Purpose:

- Demonstrate a cash-poor capitalist borrowing actual gold from patient savers to fund a roundabout project.
- Prove this is not M2's self-funded shortcut.
- Stay under sound commodity money.

Suggested setup:

- Scenario kind can remain `MarketM2` if feature-gating is done by `ScenarioName`, or add `MarketM25` if that makes branch logic cleaner.
- Periods: 18-24 ticks.
- Seed: fixed.
- Goods: reuse the existing M2 goods (see the `good.rs` note below).
- Project line: prefer existing `BuildFishTrap` if it can be tuned; otherwise add one small project line whose required labor is greater than the capitalist's initial gold.
- Savers: at least two agents with high future-gold wants and spare present gold, so they post lending quotes.
- Capitalist: one agent with:
  - Initial gold less than the total wage advance required by the project.
  - A value scale that ranks the project-backed future outcome above the debt burden.
  - Market expectations sufficient to forecast sale revenue.
  - No spare gold sufficient to self-fund the project.
- Workers: enough labor sellers with wage asks the borrowed gold can cover.
- Consumers: enough output buyers that the project can actually sell output before debt due.
- Goods: reuse the M2 goods as defined in `good.rs` (`FOOD`, `WOOD`, `NET`);
  `BuildFishTrap` outputs `FOOD`. (`required_labor` is `u32` in the code — there is
  no `Labor` newtype; match the existing types.) Keep the scenario kind
  `ScenarioKind::MarketM2` — the bundle path is gated by agent capacity, not kind.

Scenario sizing (REQUIRED — the M0–M2 lesson). Give every agent an EXACT value scale
(kind, horizon, qty, rank order), exact gold, and exact beliefs, then RUN and TUNE
until the full Required-trace below actually holds — do NOT weaken the trace
assertions to match a thin run (M1 and M2 each needed several tuning passes). This
scenario is a multi-tick choreography — appraise -> post project-purpose borrow ->
loan clears (reserved) -> next-tick project start -> fund labor from reserved gold ->
mature -> sell output for gold -> settle the debt from sale proceeds with no default
— so size it carefully: the capitalist's scale must rank the project-backed future
bundle above both its no-project path and the future debt burden; savers must hold
spare gold and future-gold wants so they post lending quotes at the loan horizon;
the loan horizon must be >= the project period so the sale precedes the due tick;
and consumers must absorb ALL project output (the M2 absorption lesson) so the
capitalist actually has gold to repay.

Required trace:

- First project-purpose loan to the capitalist occurs before any labor trade for that project.
- The project owner is the borrower on at least one project-purpose loan.
- The project advances using gold that exceeds the capitalist's initial gold.
- The project matures.
- The output sells for actual gold.
- At least one project-purpose debt settles after the sale.
- No default occurs in the base `borrow-to-build` run.
- Total gold is conserved on every tick.

Do not modify `roundabout-capital` to satisfy these assertions. That scenario should continue to document the M2 framing: self-funded project plus separate borrower.

## Reports and Tapes

Extend records only as much as needed to audit the new behavior.

Recommended additions to M2 record/report types:

- `project_loan_trades`: number of loan trades whose purpose is project funding.
- `project_borrowed_gold`: cumulative present gold borrowed for project funding.
- `project_debts_open`: open project-purpose debts.
- `project_debts_settled`: cumulative settled project-purpose debts.
- `project_debts_defaulted`: cumulative defaulted project-purpose debts.
- `project_funding_reserved_gold`: currently reserved project-funding gold.

If `--loan-tape` is extended, append fields rather than replacing the existing columns:

```text
tick,lender,borrower,present,future_due,horizon,debt,purpose,project
```

For consumption loans:

```text
...,Consumption,
```

For project loans before project start:

```text
...,ProjectFunding(plan=3),
```

For project loans after project linkage:

```text
...,ProjectFunding(plan=3),7
```

Keep table and CSV deterministic. If golden hashes include new fields, update the documented expected hashes after verifying deterministic output.

## Invariants

Add or extend invariant checks for M2.5:

1. Total physical gold is conserved tick by tick.
2. Project-purpose loan principal is actual lender gold transferred to the borrower.
3. `project_funding_reserved_gold <= borrower_gold`.
4. Reserved project gold is excluded from non-project free-gold calculations.
5. A project-purpose debt has a valid plan id.
6. A linked project-purpose debt has a valid project id.
7. A project cannot spend another plan's reserved project gold.
8. A project plan cannot start a project unless required inputs are present and the first funding step is feasible.
9. `input_cost_basis` is set from the owner's belief at project start and is included in profit.
10. No decision module imports or consumes aggregate metrics.
11. `AgioSchedule::present_value` does not inspect borrowing quotes.
12. No M2.5 code path creates bank claims, fiduciary media, or fiat balances.

## Tests

Use small, direct tests first, then scenario-level tests.

### Unit Tests

Add tests around the pure bundle appraisal helper:

- `bundle_appraisal_accepts_project_backed_borrowing`
  - A cash-poor agent cannot satisfy a high-ranked future gold want in baseline.
  - Borrow + project + sale + repay satisfies it.
  - The helper returns a quote.

- `bundle_appraisal_rejects_due_that_breaks_higher_ranked_want`
  - Increase future due until it consumes a higher-ranked want.
  - The helper rejects that due.

- `bundle_appraisal_rejects_project_with_no_expected_sale`
  - Expected revenue is zero or unavailable.
  - No quote is returned.

- `bundle_appraisal_does_not_call_present_value`
  - Construct an agent with no lending quotes and only borrowing capacity.
  - Bundle appraisal can still accept a real project-backed borrow.
  - `present_value` remains `None`.

- `project_funding_reserve_blocks_non_project_spend`
  - A borrower receives project-purpose gold.
  - That gold is not available for spot bids, ordinary lending, or unrelated projects.

- `project_funding_reserve_can_pay_matching_project_labor`
  - The matching project can use reserved gold for labor bids.

### Integration Tests

Add a new integration file if useful:

- `praxsim-core/tests/m25_bundle.rs`

Required tests:

- `borrow_to_build_uses_project_purpose_commodity_credit`
  - Runs `borrow-to-build`.
  - Finds at least one project-purpose loan trade.
  - Verifies lender gold decreases and borrower gold increases on the trade tick.
  - Verifies total gold is unchanged.

- `cash_poor_capitalist_does_not_self_fund`
  - Capitalist initial gold is less than total project wage/input cost.
  - Project advanced gold plus input cost exceeds capitalist initial gold.
  - At least one project-purpose loan borrower is the capitalist.

- `project_loan_precedes_project_labor`
  - First project-purpose loan tick for the plan is less than the first labor trade tick for the linked project.

- `project_debt_settles_after_actual_sale`
  - Project output sale occurs before or on the tick that makes repayment possible.
  - At least one project-purpose debt settles.
  - No project-purpose default occurs.

- `roundabout_capital_remains_m2_self_funded`
  - Existing `roundabout-capital` still has no project-purpose loan to the capitalist.
  - It may still have separate consumer loans, as today.

- `sound_money_100pct_still_conserves_gold`
  - Existing sound-money scenario remains green under the new purpose/reservation fields.

### CLI Tests

Extend CLI/golden tests if the project has exact-output coverage.

At minimum, verify these commands:

```sh
cargo run -p praxsim -- scenarios
cargo run -p praxsim -- run borrow-to-build -f table
cargo run -p praxsim -- run borrow-to-build -f csv
cargo run -p praxsim -- run borrow-to-build --loan-tape
cargo run -p praxsim -- run borrow-to-build --labor-tape
```

The loan tape must make the project-purpose loan auditable.

## Implementation Order

### Step 1: Add Purpose Metadata

Files likely touched:

- `praxsim-core/src/timemarket.rs`
- `praxsim-core/src/lib.rs`
- Any report/tape rendering files in `praxsim/src`

Tasks:

- Add `ProjectPlanId`, `LoanPurpose`, and `DebtPurpose`.
- Thread purpose through `LoanOrder`, `LoanTrade`, and `DebtContract`.
- Default existing loan orders to `Consumption`.
- Keep all existing M2 tests green before adding bundle appraisal.

### Step 2: Add Project Funding Plans and Reservations

Files likely touched:

- `praxsim-core/src/capital.rs` or new `project_plan.rs`
- `praxsim-core/src/society.rs`
- `praxsim-core/src/lib.rs`

Tasks:

- Add the pending plan type.
- Store active plans in `Society`.
- Add helper methods:
  - `owner_has_active_project_plan(owner)`.
  - `reserved_project_gold(owner)`.
  - `reserved_project_gold_for_plan(plan)`.
  - `free_gold_excluding_project_reserves(owner)`.
  - `free_gold_for_project_plan(owner, plan)`.
- Include project reserves in all relevant free-gold calculations.

### Step 3: Add Pure Bundle Appraisal

Files likely touched:

- `praxsim-core/src/bundle.rs`
- `praxsim-core/src/lib.rs`
- `praxsim-core/src/agio.rs` tests, only if adding regression coverage there

Tasks:

- Implement candidate appraisal as a pure helper.
- Add focused unit tests before integrating into the tick loop.
- Ensure the helper does not call `AgioSchedule::present_value`.

### Step 4: Wire Project Funding Into Loan Phase

Files likely touched:

- `praxsim-core/src/society.rs`
- `praxsim-core/src/timemarket.rs`

Tasks:

- Evaluate bundle candidates for eligible entrepreneurs before posting loan orders.
- Create or refresh project plans.
- Post project-purpose borrow orders.
- Apply filled project loans to plan reservations.
- Link debts to projects when plans start.
- Preserve the rule that loans made at tick `t` can fund project labor no earlier than tick `t + 1`.

### Step 5: Start and Fund Projects From Plans

Files likely touched:

- `praxsim-core/src/society.rs`
- `praxsim-core/src/capital.rs`

Tasks:

- Start a real `M2Project` from a funded plan when the first funding step is feasible.
- Debit inputs only at real project start.
- Set `input_cost_basis` at real project start.
- Allow matching reserved gold to fund labor bids.
- Release or retain unused project reserves according to project lifecycle.

### Step 6: Add `borrow-to-build`

Files likely touched:

- `praxsim-core/src/scenario.rs`
- CLI scenario listing tests/docs

Tasks:

- Add the scenario name.
- Add deterministic agents and expectations.
- Tune the scenario until the required trace is stable.
- Do not weaken existing M2 scenarios to make this pass.

### Step 7: Reports, Tapes, and Docs

Files likely touched:

- `praxsim-core/src/metrics.rs`
- `praxsim-core/src/report.rs` or equivalent record module
- `praxsim/src/main.rs` or renderer modules
- `plan.md`
- `concerns.md`
- `README.md` if present

Tasks:

- Add minimal project-loan metrics.
- Extend loan tape if needed.
- Document that M2.5 solves the Option C limitation.
- Keep `plan.md` clear that banking/fiat begins in the next milestone, not here.

## Definition of Done

All of these must pass:

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo run -p praxsim -- scenarios
cargo run -p praxsim -- run borrow-to-build -f table
cargo run -p praxsim -- run borrow-to-build -f csv
cargo run -p praxsim -- run borrow-to-build --loan-tape
cargo run -p praxsim -- run roundabout-capital -f table
cargo run -p praxsim -- run roundabout-capital --loan-tape
cargo run -p praxsim -- run sound-money-100pct -f table
```

Add these source checks. Reuse the established M2 purism gates — do NOT use a bare
`reserve`/`bank` pattern: the legitimate gold-reservation system (`Reservations`,
`reserved_gold`, `LoanReservations`, and the new project reserves) would
false-positive, and `society.rs` legitimately builds records.

```sh
# general purism (must print nothing):
rg "sigmoid|bisect|saving_fraction|investment_fraction|equation" praxsim-core/src
rg "HashMap" praxsim-core/src
rg "Bank|Fiat|ClaimsLedger|BaseLedger|fiduciary|reserve_ratio|Cantillon|Issuer" praxsim-core/src
# decision modules must not read aggregate metrics (must print nothing):
rg "metrics::|natural_rate|market_rate|rate_gap|structure_length" \
   praxsim-core/src/agent.rs praxsim-core/src/capital.rs \
   praxsim-core/src/factor.rs praxsim-core/src/timemarket.rs praxsim-core/src/bundle.rs
# bundle appraisal must NOT use scalar present_value (manual review — expect none):
rg "present_value" praxsim-core/src/bundle.rs
```

Expected interpretation:

- `present_value(` may appear in M2 self-funded project code and tests, but it must
  NOT appear in `bundle.rs` as a borrower's project valuation (the last check should
  find none).
- Decision modules (including the new `bundle.rs`) must not consume aggregate metrics.
- Banking/fiat terms must not appear at all (general gate); the gold-reservation
  system is M2.5's own machinery and is expected throughout.

## Acceptance Criteria

The milestone is complete when a reviewer can say all of the following from code, tests, and CLI traces:

- A cash-poor capitalist can start a roundabout project only after receiving actual project-purpose gold from savers.
- The project-purpose loan is real commodity credit, not created money.
- The project is appraised by an ordinal bundle counterfactual, not scalar `present_value`.
- The borrowed gold is not available for unrelated spending while reserved for the chosen project.
- The project sells actual output for actual gold.
- At least one project-purpose debt settles from later actual gold.
- A failed forecast would be able to default through existing debt logic.
- Existing M2 sound-money scenarios still behave as before.
- The next milestone can introduce banks/fiat on top of this without first fixing entrepreneurial project borrowing.

## Handoff Notes

- Keep the first implementation narrow. One-unit project loans across ticks are acceptable if they produce the required trace.
- Prefer explicit helper methods over clever generic accounting abstractions. This code is becoming a teaching model; auditability matters.
- Do not try to make every project line borrow-funded. Start with one deterministic scenario and one project line.
- Do not remove the self-funded M2 path. It remains useful as a control.
- If the bundle appraisal gets complicated, freeze the data passed into the pure helper and test that first. Most bugs should be caught before the tick loop is involved.
- The important conceptual line is this: borrowing capacity is not present value, but an action bundle that includes production, sale, and repayment can be ordinally preferred.
