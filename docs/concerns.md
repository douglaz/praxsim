# praxsim — open concerns

A living record of known correctness / economic-fidelity concerns in the `praxsim`
implementation (`~/p/praxsim`), with options for resolving them. Distinct from
`plan.md` (architecture) and the `impl-0N.md` milestone specs.

## Current state (as of M3)

- M0–M3 are implemented and committed: M0 `7c1585c`, M1 `58af1ad`, M2 `cf07199`,
  M2 hardening `b54f59d`, M2.5 `6e783ec`, then M3 in five slices — phase 1 `de8a966`
  (ledger foundation), phase 2 `32790be` (ledger-aware transfers, credit source/lender,
  banks + fiduciary), phase 3 `bcbd4be` (issuer, fiat, Cantillon routing, fiscal
  scenarios), phase 4a `5fa1ab0` (shadow counterfactual + the real ABCT boom/bust +
  suspension), phase 4b `09ac06b` (the full 11-invariant suite + M3 docs). 272 tests
  pass; fmt/clippy clean; all purism gates clean (aggregate-formula / HashMap / f64 /
  decision-module incl. `shadow::`/`metrics::`).
- **M3 is the headline result.** `fiat-credit-expansion` produces the whole Austrian
  cycle from realized trades only: cheap issuer fiat credit drives the realized market
  rate below the credit-disabled **shadow** natural rate (the authoritative gap
  `shadow_natural_rate_bps - market_rate_bps` opens positive), capitalists start the
  long `credit_boom_long_line` (structure lengthens above the shadow baseline), then
  `StopIssuerCredit` halts issuance → the rate reasserts → long projects are abandoned
  → real capital (labor) is consumed → bad debt is recorded. Pinned rule: a default
  leaves the money stock unchanged and records bad debt; only repayment retires created
  credit. The shadow is metrics-only and is not imported by any decision module.
- All 11 invariants are green (`praxsim-core/tests/m3_invariants.rs`):
  money_ledgers_reconcile_every_tick, sound_money_has_no_cycle,
  commodity_credit_is_cycle_neutral, fiduciary_expansion_opens_a_rate_gap,
  expansion_then_stop_busts_and_consumes_capital,
  cantillon_early_receivers_gain_real_wealth_vs_late,
  fiat_fiscal_injection_does_not_force_bust, calculation_degrades_under_fiat_credit,
  hard_vs_soft_money, fractional_then_suspension_widens_gap, golden_m3_series_is_stable.
- **M2 hardening (`b54f59d`)** resolved Concerns 1–4; the four acceptance tests
  pass. Status per concern:
  - **Concern 1 — DONE.** `present_value` is lending-only (Option B); face-value
    fallback removed; guarded by
    `present_value_does_not_use_borrowing_capacity_as_lower_bound`. Framing #1
    shipped: a patient saver-capitalist self-funds `BuildFishTrap`; a separate
    non-capitalist borrower supplies commodity credit (test asserts no
    capitalist-borrower loan trade and no defaults). Genuine
    borrow-to-fund-a-valued-project is now handled by the M2.5
    **bundle-appraisal milestone** (Option C), recorded below.
  - **Concern 2 — DONE.** `M2Project.input_cost_basis` set at start from the
    owner's belief; subtracted in `cumulative_project_profit`.
  - **Concern 3 — DONE.** Inputs debited at start only on a feasible next funding
    step; start↔abandon stock invariant guarded (seeded projects can't mint salvage).
  - **Concern 4 — DONE.** `MarketScenario` carries the scenario kind; string-match
    removed from `Society::from_scenario`.
- **M2.5 ordinal project-bundle appraisal is implemented.** The Option-C limitation
  is closed: a cash-poor entrepreneur can appraise the whole borrow/build/sell/repay
  bundle without calling scalar `present_value`, receive actual project-purpose
  commodity credit from savers, reserve that gold for the matching project, sell
  real output, and settle the resulting debt through the generic debt machinery.
  The `borrow-to-build` scenario is the acceptance trace; `roundabout-capital`
  remains the M2 self-funded control.

## Open future work

- **M3 banking/fiat/ABCT — DONE.** Banks, fractional reserves, fiduciary media,
  issuer + fiat, the named-first-receiver Cantillon channel, the
  sound/fractional/suspended/fiat regime ladder, the credit-disabled shadow
  counterfactual, and the ABCT boom/bust benchmark scenarios are all implemented and
  proven by the 11-invariant suite. Note: M3 deliberately has NO central-bank
  rate-targeting — bank/issuer credit enters only as lend ORDERS that a borrower must
  cross; no global rate is ever set.
- **M4 — quantitative instrument — DONE (phase A `e44e9de`, phase B `79c842d`).**
  A read-only measurement layer: Gini/Lorenz real-wealth distribution by Cantillon
  cohort, sectoral price dispersion from realized trades, an idle-labor proxy, parameter
  sweeps, and money/bank audit tapes — `prax metrics`, `prax sweep`, `--money-tape`,
  `--bank-tape`. Metrics never feed decisions (a source gate keeps `metrics`/`sweep`/M4
  records out of every decision module). All 11 M3 invariants still hold and the M3
  golden series is unchanged, proving the capture is read-only. Population scaling and
  `export-serde` JSON remain deferred.
- **Concern 6 (latent, M3) — overflow guard — RESOLVED in `e44e9de`.** Bank/issuer loan
  origination (`apply_bank_fiduciary_loan` / `apply_issuer_fiat_credit_loan`) now
  validates the per-tick policy counter can accept the amount BEFORE staging any
  ledger/bank/issuer mutation, and never releases a policy reservation unless the commit
  will succeed. Guarded by `bank_fiduciary_counter_overflow_does_not_mutate_ledger` and
  `issuer_credit_counter_overflow_does_not_mutate_ledger`.
- Concern 5 (minor/quality) below remains as low-priority cleanup.

## Acceptance tests required before committing the M2 hardening

1. `present_value_does_not_use_borrowing_capacity_as_lower_bound` (Concern 1)
2. project profit subtracts the input cost basis (Concern 2)
3. abandoned seeded projects cannot mint input salvage (Concern 3)
4. M2 step-path selection uses scenario *kind*, not display name (Concern 4)

---

## Concern 1 — M2 project valuation can over-value future revenue (economic) — CORE FIXED (Option B); framing #1

> Status: `present_value` is now lending-only (the borrowing chain is removed) and
> the guard test passes. Scenario framing is decided (#1, below). The
> over-valuation is gone. What follows is the full record of the diagnosis and the
> options for posterity / the bundle-appraisal milestone.

**Severity:** high for a praxeology-faithful model (it embeds a hidden
over-valuation); low operationally (built-ins still run; tests pass).

**Where:** `praxsim-core/src/agio.rs::AgioSchedule::present_value`, consumed by
`praxsim-core/src/society.rs` in `should_abandon`, `ensure_project_started`, and
`project_max_wage`.

**What `present_value` is for.** `present_value(future, horizon)` answers "what is
a future-gold receipt of `future`, arriving `horizon` ticks out, worth to this
agent in present gold?" The entrepreneur uses it to decide whether to start a
project (PV of expected revenue > cost), how much wage to bid, and whether to
abandon. It must be grounded in the agent's *own ordinal time preference* — no
face-value (zero-discount) shortcut.

**The suspect fix (current code).**

```
present_value(F, h) = max present P over {lending ∪ borrowing} quotes
                      where quote.horizon >= h and quote.future <= F
```

- **Lending quotes** `(P, F_l)` mean "I would pay `P` present now to acquire `F_l`
  future." So `F_l` future is worth **≥ `P`** present ⇒ `PV(F_l) ≥ P`, and since PV
  is increasing in the amount, `PV(F ≥ F_l) ≥ P`. **Valid lower bound.** ✓
- **Borrowing quotes** `(P, F_b)` use `F_b = max_future_due_for_borrowing(P)` — the
  *largest* future the agent will promise for `P` present, derived ordinally as the
  most it can promise without un-provisioning a higher-ranked want. **That is a
  financing-capacity boundary, not an indifference point.** It does not say "`F_b`
  future is worth `P` present"; it says "the most I *could* owe for `P` is `F_b`."
  Since the capacity ceiling sits *above* indifference, `PV(F_b) ≤ P` (often
  strictly), so using `P` as a lower bound on `PV(F ≥ F_b)` **overstates** value.

**Why turning it into a ratio does not help.** A "rate-based discount" that takes a
`present/future` ratio from a *borrowing* quote re-imports the same mistake — a
financing-capacity boundary turned into a ratio is still not an indifference curve.

**Consequence.** A cash-poor / impatient agent's project valuation is inflated, so
it can start projects and sustain wage bids it should not — over-investment by an
agent that is not actually patient enough. This is precisely the distortion the
model exists to expose, not embed. It currently lets `roundabout-capital` complete,
but by inflating the capitalist's apparent patience.

**Root tension.** Valuing a multi-period (roundabout) project requires *patience*
(a high present value of future revenue), honestly signaled by the **lending** side
(willingness to give up present gold for future gold), which requires *spare gold*.
But the scenario wanted a *cash-poor capitalist that borrows* — which has no
lending quote. "Values the project ordinally" and "is cash-poor and borrows" pull
against each other; the borrowing-quote lower bound papered over the gap.

### Options

**A. Rate-based discount from borrowing quotes — REJECTED.** Discount the future
amount by a `present/future` ratio taken from the agent's quotes. WRONG when the
ratio comes from borrowing quotes (financing-capacity boundary, not a valuation
lower bound) — it smuggles the same over-valuation back in. **Do not ship.**

**B. Lending-only PV + retune (recommended for M2).** `present_value` uses ONLY
lending quotes (a genuine lower bound) with `horizon >= h`; drop the borrowing
chain entirely. Then retune `roundabout-capital` so the capitalist holds *saved
capital* and borrows only the gap on a larger project. Less flashy than a cash-poor
entrepreneur, but economically clean for a sound-money control.
  - *Known limitation:* scalar lending-only PV is bounded by the agent's lendable
    (spare) gold, so an agent that can *value* a project can largely *self-fund* it.
    Genuine "value a project beyond your cash and borrow to fund it" is not
    expressible with a scalar PV — that is what Option C is for.

**C. Ordinal project-bundle appraisal (best long-term; own milestone).** Replace
scalar PV with a full counterfactual: the entrepreneur simulates the whole bundle —
borrow present gold, pay wages/inputs over the period, receive expected sale
proceeds later, repay the debt — and compares the resulting endowment against its
current one on its ordinal scale. More praxeology-faithful than any discount formula
(no scalar, no ratio, no capacity-as-indifference), but a substantial change
deserving its own milestone.

**Recommendation:** **B** for the M2 milestone; **C** as the proper long-term model.
Do **not** ship A.

**Blocking.** Concern 1 BLOCKS committing the M2 hardening. Either land the Option-B
fix with the guard test below, or *explicitly* record acceptance of the current
borrowing-quote PV as a known approximation before committing.

**Guard test (write before any Concern 1 fix):**
`present_value_does_not_use_borrowing_capacity_as_lower_bound` — build an agent with
only a borrowing quote at some horizon (no lending quote) and assert that
`present_value(large_future, horizon)` does NOT return that borrowing quote's
present as a positive lower bound (an agent that can only *borrow* has no positive
present valuation of future gold; expect `None`/`ZERO`).

---

## Concern 2 — input-good cost is omitted from project profit — FIX NOW

**Where:** `praxsim-core/src/metrics.rs::cumulative_project_profit` (+ `capital.rs`).

`profit = sale proceeds − advanced_gold` only; the value of a project's committed
input goods is never subtracted, so any input-bearing project overstates profit by
the value of those goods. Latent today (built-in M2 lines have empty `input_goods`)
but it should be fixed now, since this pass already touches input commitment.

**Fix (now):** add `input_cost_basis: Gold` to `M2Project`; compute it **at start**
from the owner's price belief for each input good (do **not** recompute it later
from changed beliefs); subtract it in `cumulative_project_profit`. Guard with
acceptance test 2.

---

## Concern 3 — inputs committed at start without a feasible next funding step — FIX NOW (rephrased)

**Where:** `praxsim-core/src/society.rs::ensure_project_started` +
`praxsim-core/src/capital.rs::abandon_project`.

**Rephrased.** The problem is *not* "the owner must hold gold for all labor
upfront" — loan-funded production must not require that. The real requirement is:
**do not debit input goods until the owner has a feasible *next* funding step.**
A feasible next step means either enough free gold for the first hire bid, or a
prior settled loan that funds it. Today, start removes inputs with no such check, so
an owner with the inputs but no path to fund even the first hire can lose the goods
to a project that stalls in `Forming` and is abandoned, recovering only
`salvage_bps`. Relatedly, `abandon_project` returns salvaged inputs to stock under
the implicit invariant that they were removed at start; any future path that seeds a
project with committed inputs *without* a stock removal would mint goods on
abandonment.

**Fix (now):** debit inputs only when a feasible next funding step exists; document/
assert the start↔abandon stock invariant (guard with acceptance test 3).
**Longer-term:** a `Planned` project state (selected but not yet input-committed)
would be cleaner than committing inputs immediately.

---

## Concern 4 — M2 step-path selected by string-matching, not scenario kind — FIX NOW (cheap)

**Where:** `praxsim-core/src/society.rs` (`m2_scenario_name` / `from_scenario`).

Whether the M2 step path runs is decided by string-matching `scenario.name` against
hardcoded names — a second source of truth duplicating `ScenarioName::kind()`. If a
scenario is added to `kind()` but not the string list (or renamed), `Society`
silently runs the M1 path and emits empty M2 records while the CLI still renders an
M2 table. **Fix (now):** carry `ScenarioName`/`ScenarioKind` inside `MarketScenario`
and remove the string matching from `Society::from_scenario` (guard with acceptance
test 4).

---

## Concern 5 — minor / quality — LOW

- `proxy_trades_from_schedules` stamps every proxy trade with `DebtId(0)` — fine for
  measurement, collision hazard only if proxy trades are fed into id-expecting code.
- `aggregate_input_goods` is `O(N²)` (linear `find` in a loop); fine for tiny lines.
- Project planning recomputes per-agent provisioning per candidate line/good; cache
  once per agent per tick.
- `Society::{trades, loan_trades, labor_trades}` grow unbounded over a run (only
  matters for long runs).
- `structure_length_ticks_x100` uses saturating `u128` multiply.
- Assorted dead/`pub` helpers flagged across milestones.

---

## How these were found

Concerns 1–3 and most of 5 came from the reviewer panel on the M2 hardening rb-lite
run; Concern 4 and earlier dead-code items from the M1/M2 review panels. The rb-lite
loops repeatedly exit `max_rounds_hit` via reviewer ratchet (P1/P2 maintainability +
perf opinions), so the Definition of Done — not "review clean" — is the completion
bar; these concerns are the residue worth tracking deliberately. Concern 1's
diagnosis and the corrected recommendation (reject A; B now, C long-term) plus the
four acceptance tests came from the project owner's review of an earlier draft of
this file.
