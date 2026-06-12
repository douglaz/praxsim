# Implementation Spec 23: M21 Tax Receivability

## Purpose

M11–M17 made acceptance law explicit on seven voluntary-exchange surfaces.
M21 adds the state's counter-lever — the EIGHTH surface and the chartalist
experiment the lab's open list has carried since M3: **a tax liability,
payable only in media the state names, levied on agents who never agreed to
anything**. The question it answers, falsification-shaped:

> Can a tax liability ALONE create demand for fiat — pulling labor into
> fiat-wage work and making fiat circulate — in an economy whose spot
> markets refuse fiat outright?

The headline scenario closes a complete chartalist circuit using only
policy gates that already exist plus the new one: the issuer prints fiat to
a named employer (M7 machinery), spot tender refuses fiat everywhere (M11
`SpecieOnly`), wages may settle in fiat (M17 `ParAll`/`FiatAndSpecie`), and
a fiat-only tax falls due on a worker who would otherwise stay leisured.
The worker's EXISTING payable-accounting labor behavior (M2.5) pulls them
into wage work; the employer's fiat pays the wage; the wage pays the tax;
the fiat returns to the issuer and leaves circulation. Remove the tax and
the worker never works — the falsification twin. This is the colonial
hut-tax mechanism, produced by composition of already-proven parts.

This is tax receivability. It is not endogenous fiat acceptance (the worker
never *chooses* fiat — the wage debit order delivers it; see the Known Seam
below), not broad/sectoral levies, not tax-funded spending (receipts retire
or vault; fiscal recycling is future work), not bank-claim receivability,
not legal tender on any other surface, and not a change to any M0–M20
behavior.

## Verified Base Facts (2026-06-12, post-M20 tree, 687 tests green)

These were verified against the committed code and OVERRIDE anything below
that conflicts.

1. **A tax liability fits `DebtContract` exactly.** timemarket.rs:29-41:
   `{id, lender: CreditLender, borrower, opened_tick, due_tick, principal,
   due, paid, state, purpose, funding}`. `CreditLender::Issuer(IssuerId)`
   exists (purpose.rs:23-26). A tax is a debt with `principal = ZERO` (no
   loan was made), `due = the levy`. `CreditSource` (purpose.rs:15-19:
   Commodity / BankFiduciary / FiatFiscal / FiatCredit) and `DebtPurpose`
   (purpose.rs:36) each need one new variant; both are matched exhaustively
   so the compiler finds every site.

2. **The demand mechanism already exists.** `Society::agent_debt_views`
   (society.rs:2394-2423) collects every debt where the agent is borrower
   into `payables`; labor-ask posting consumes them (society.rs:2385 →
   factor.rs `wage_needed_for_money_rank` :743 and `debt_capacity_due_by`
   :781, unit-locked by `labor_ask_accounts_for_future_payables` :856). A
   tax entered into `Society::debts` with the taxed agent as borrower
   feeds the existing earn-to-cover-payables behavior with NO new decision
   logic.

3. **Settlement routing is the M12–M16 pattern.** `settle_due_debts_m3`
   (timemarket.rs:1330) destructures a context carrying the three tender
   policies and three audit sinks, and routes by `debt.funding` —
   Commodity → `settle_commodity_debt_m3`, BankFiduciary →
   `settle_bank_debt_m3`, FiatCredit → `settle_fiat_debt_m3`. A new
   funding variant gets its own arm and its own settlement function.

4. **The receipt side exists.** `Issuer::record_fiat_retirement`
   (issuer.rs:119) records returned fiat WITHOUT touching
   `fiat_credit_outstanding` (built for exactly this class of flow — the
   impl-18 review notes call it out); `absorb_issuer_payment`
   (ledger.rs:782) absorbs fiat and routes specie to `issuer_gold_vault`
   (M16 used both). `credit_retired` is the concerns2 Option-A honest
   money-contraction metric and MUST NOT move on tax receipts.

5. **The policy composition for the headline scenario exists end to end.**
   M11 `PublicSpotTender::SpecieOnly` blocks fiat from spot settlement
   while fiat-holders retain it; M17 `LaborWageTender` gates wages
   independently of spot (its `ParAll` default admits fiat); the
   fiat-first ledger debit order makes a fiat-only employer's wage
   necessarily fiat (the M8/M17 verified dynamics); `project_worker`-style
   casts (scenario.rs:2463) give workers whose labor supply is marginal on
   one or two wants — the fixture pattern for a worker who works ONLY when
   a payable forces it.

6. **Fixture-event precedents.** `SeedCommodityDebt` (M12) seeds a debt by
   event with no money movement; `SetDebtDueTick` (M15) mutates only a due
   tick; `SetIssuerRepaymentTender` (M16) is the policy-event template
   (M0-ignored, shadow-preserved). `LevyTax` + `SetTaxReceivability`
   follow these exactly.

## Known Seam (declared, not hidden)

The payable-accounting labor behavior is AMOUNT-based; media enter only at
settlement. A taxed worker works to cover the liability's amount, and pays
the tax in whatever accepted media they hold. The headline scenario is
therefore constructed so the wage income IS fiat (the employer holds
nothing else) — the demand-for-fiat effect is real but flows through cast
construction plus the debit order, not through media-aware planning. An
agent earning specie wages against a fiat-only tax will default. That is
honest (and historically resonant), but media-targeted acquisition — an
agent SEEKING the tax medium specifically — is endogenous-acceptance
territory and explicitly out of scope (it is the lab's named
endogenous-panic/acceptance milestone). Document this seam in README and
the test comments; one acceptance test pins the default it produces.

## Milestone Boundary

M21 includes:

- `TaxReceivability` policy enum + `SetTaxReceivability` event;
- `LevyTax { agent, amount, due_tick }` event creating a tax liability as
  a `DebtContract` (new `CreditSource` and `DebtPurpose` variants);
- a `settle_tax_debt_m3` settlement arm gated by the receivability policy;
- issuer tax counters + a `TaxAuditRecord` and `--tax-tape` (M3-only,
  one-tape exclusion);
- four built-in scenarios (below) including the falsification twin;
- acceptance tests in `praxsim-core/tests/m21_tax_receivability.rs`;
- README, `plan.md` (Phase 2P), CLI help; a `docs/game-spec.md` touch-up
  (§5.9/§13: the lab mechanism the funding ladder waits on now exists).

M21 excludes:

- no endogenous media-targeted acquisition (the Known Seam);
- no broad/sectoral/helicopter levies — `LevyTax` is per-agent (the
  controlled-experiment form; broad levies are a later convenience);
- no tax-funded spending: fiat receipts retire (leave circulation), specie
  receipts vault; the treasury-spending loop is the game's G8 / a later
  lab milestone;
- no bank-claim tax receivability (`TaxReceivability` ships
  `SpecieOnly | FiatOnly | FiatAndSpecie` only);
- no enforcement mechanics beyond the debt default state (no seizure,
  no penalties, no jail — a defaulted tax is recorded and nothing else
  happens, which is itself a measurable policy-weakness result);
- no changes to any existing tender surface, scenario, tape, golden, or
  the `credit_retired` semantics;
- no M0/M1/M2 taxes (M3-family scenarios only; `LevyTax` is M0-ignored).

## Domain Semantics

### Policy and events

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TaxReceivability {
    #[default]
    SpecieOnly,
    FiatOnly,
    FiatAndSpecie,
}
```

`SpecieOnly` is the default (a commodity-money state taxes in the money of
the realm; no existing scenario levies taxes, so the default is inert for
all goldens). Formatter: `tax_receivability_name` → "specie-only",
"fiat-only", "fiat-and-specie". `accepted_media()` mirrors the sibling
enums (bank claims always false).

Events (both M0-ignored, shadow-preserved):

- `SetTaxReceivability(TaxReceivability)` — sets
  `Society::tax_receivability`; mutates nothing else.
- `LevyTax { agent: AgentId, amount: Gold, due_tick: Tick }` — pushes a
  `DebtContract` with `lender: CreditLender::Issuer(issuer)` (the
  scenario's single issuer; if no issuer exists the event is a no-op —
  unit-tested), `borrower: agent`, `principal: Gold::ZERO`,
  `due: amount`, `opened_tick: now`, the new purpose/funding variants, and
  a fresh `DebtId` from the existing counter. NO money moves at levy time.
  The liability appears in `agent_debt_views().payables` immediately
  (fact 2) — that is the entire demand mechanism.

### Settlement (`settle_tax_debt_m3`)

Routed from `settle_due_debts_m3` by the new funding variant; context
gains `tax_receivability` + `tax_audit`. At the due tick:

- `payment = owed.min(accepted-media spendable)` per
  `TaxReceivability::accepted_media()`, drawn with the media-gated debit
  helpers (never claims);
- fiat portion → `absorb_issuer_payment` + `Issuer::record_fiat_retirement`
  (public fiat ↓, TMS ↓, fiat leaves circulation; `fiat_credit_outstanding`
  and `credit_retired` UNTOUCHED — fact 4);
- specie portion → `issuer_gold_vault` (public specie ↓, TMS ↓,
  `commodity_base` conserved);
- full payment → `Settled`; partial/none → `Defaulted` with the unpaid
  remainder recorded; default mutates no money;
- issuer counters: `taxes_levied`, `tax_receipts_fiat`,
  `tax_receipts_specie`, `taxes_defaulted`;
- audit row per due tax:

```text
tick,debt,agent,issuer,owed,paid,remaining,paid_fiat,paid_specie,receivability,state
```

(`TaxAuditRecord` + `render_tax_tape` + `--tax-tape`, M3-only, mutually
exclusive with all other tapes.)

### Built-in scenarios

All four build on the M7 `emerged-gold-fiat-displacement` family (issuer 1
exists; Gold(8) printed to receivers 7/8 at tick 0; ten-agent bridge with
specie). Exact casts, ticks, and amounts are implementer-verified against
real runs (the impl-19/20 pattern) and pinned by the tests; the
OBLIGATIONS below are fixed.

1. `emerged-gold-tax-specie-control` — `SpecieOnly` receivability;
   `LevyTax` on a specie-holding bridge agent. PROOF: tax settles in
   specie at due; `issuer_gold_vault` +amount; public specie and TMS fall
   by exactly the amount; `commodity_base` unchanged; zero fiat movement.
2. `emerged-gold-tax-fiat-unpayable-defaults` — spot tender `SpecieOnly`
   (fiat cannot be acquired in markets), `FiatOnly` receivability,
   `LevyTax` on a specie-rich, fiat-less agent with no fiat income path.
   PROOF: the agent is WEALTHY and still `Defaulted` — receivability, not
   ability to pay, gates discharge; no money moves; the audit row shows
   paid 0 against positive specie holdings.
3. `emerged-gold-tax-drives-fiat-labor` (the headline) — spot tender
   `SpecieOnly`; wage tender admits fiat; a fixture employer holding ONLY
   printed fiat with an open hire path (M8-cluster pattern); a fixture
   worker whose scale keeps them leisured absent a payable; `FiatOnly`
   receivability; `LevyTax` on the worker due after enough ticks to earn.
   PROOF: the worker takes fiat-wage work (labor trade present), pays the
   tax in fiat, tax `Settled`; the fiat returns to the issuer
   (`tax_receipts_fiat` +, public fiat ↓, TMS ↓); spot trades never settle
   in fiat anywhere in the run; `credit_retired` never moves.
4. `emerged-gold-no-tax-idle-control` (the falsification twin) — scenario
   3 with the `LevyTax` event removed and NOTHING else changed. PROOF:
   the worker never works (zero labor trades for that agent), holds zero
   fiat throughout, and the employer's fiat sits idle — the tax is the
   only difference between labor and leisure.

## Implementation Tasks

1. `TaxReceivability` + `accepted_media()` + formatter (+ unit tests:
   default, names, media table).
2. New `CreditSource` and `DebtPurpose` variants; fix every exhaustive
   match the compiler surfaces (settlement routing, tapes, displays,
   shadow) — each new arm minimal and tested.
3. `Society::tax_receivability` + `Society::tax_audit`;
   `EventKind::SetTaxReceivability` + `EventKind::LevyTax` (apply, M0
   ignore, shadow preserve; `LevyTax` no-op without an issuer).
4. `settle_tax_debt_m3` + context threading (policy + audit sink), per
   Domain Semantics; issuer counters.
5. `TaxAuditRecord`, `render_tax_tape`, `--tax-tape` CLI (parser,
   one-tape exclusion, M3-only gate, help, CLI tests).
6. Four scenarios + registration (ScenarioName, BUILTIN_SCENARIOS,
   kind(), regime helpers, M3 matrices in m3_invariants/m3_ledgers,
   builtin_market_scenario, CLI lists).
7. Tests (below).
8. Docs: README section (the chartalist circuit, the Known Seam, scenario
   table rows, tape example), `plan.md` Phase 2P, CLI help examples,
   `docs/game-spec.md` §5.9/§13 touch-up.

## Acceptance Tests

`praxsim-core/tests/m21_tax_receivability.rs`:

1. `levy_creates_a_liability_and_a_payable` — `LevyTax` produces the
   debt (zero principal, correct lender/due/purpose/funding), moves no
   money, and the liability appears in the taxed agent's payables view.
2. `levy_without_issuer_is_a_noop` — no issuer, no debt, no panic.
3. `specie_tax_settles_into_the_vault` — scenario 1 proof row +
   conservation (vault +, public specie −, TMS −, commodity_base
   unchanged).
4. `fiat_tax_on_the_fiatless_defaults_despite_wealth` — scenario 2 proof:
   `Defaulted`, paid 0, agent's specie untouched, no money mutation.
5. `tax_drives_fiat_labor` — scenario 3 proof: the labor trade exists and
   settles in fiat; the tax settles in fiat; `tax_receipts_fiat` and TMS
   move by exactly the amount; no spot trade in the run settles fiat.
6. `no_tax_no_labor` — scenario 4: zero labor trades for the worker, zero
   worker fiat, employer fiat unchanged — pinned against scenario 3 as a
   paired falsification (identical event lists except `LevyTax`).
7. `tax_receipts_never_touch_credit_retired` — across scenarios 1/3 and a
   unit settlement: `credit_retired` stays exactly where the base leaves
   it; `fiat_credit_outstanding` unchanged by tax receipts.
8. `partial_payment_defaults_with_remainder` — unit: owed 2, holds 1
   accepted unit → paid 1, remaining 1, `Defaulted`, counters exact.
9. `receivability_gates_media_not_amounts` — unit settlements: fiat+specie
   holder under each of the three policies pays only from accepted media;
   bank claims never accepted.
10. `shadow_levies_the_same_taxes` — the credit-disabled shadow preserves
    `SetTaxReceivability`/`LevyTax` and settles/defaults them identically
    in the no-credit world (taxes are policy, not credit).
11. `m0_ignores_tax_events` + tape exclusivity/M3-only CLI tests.
12. Existing suites untouched: full `cargo test`, all four series goldens,
    the M18/M20 emergence goldens, M5/M6 anchors, clippy
    `--workspace --all-targets -- -D warnings`, `fmt --check`.

Manual checks:

```bash
cargo run -q -p praxsim -- run emerged-gold-tax-specie-control --tax-tape
cargo run -q -p praxsim -- run emerged-gold-tax-fiat-unpayable-defaults --tax-tape
cargo run -q -p praxsim -- run emerged-gold-tax-drives-fiat-labor --tax-tape
cargo run -q -p praxsim -- run emerged-gold-tax-drives-fiat-labor --labor-tape
cargo run -q -p praxsim -- run emerged-gold-no-tax-idle-control --labor-tape
cargo run -q -p praxsim -- run emerged-gold-tax-drives-fiat-labor --money-tape
```

## Handoff Notes

- The tax is a `DebtContract`; do NOT build a parallel liability system.
  The payables view is the demand mechanism — if the labor pull does not
  fire, fix the CAST (scale margins, due-tick spacing), never the
  payable-accounting logic.
- `credit_retired` is untouchable by taxes (concerns2 Option-A); use
  `record_fiat_retirement`, never `retire_credit_principal`.
- Defaults move no money and trigger no enforcement — measurable policy
  weakness is a feature, not a TODO.
- The headline scenario's sharpness depends on spot `SpecieOnly` + wage
  fiat + employer holding only fiat; verify each leg against tapes before
  pinning numbers (the impl-19 verified-facts pattern).
- Scenario 4 must differ from scenario 3 by exactly the `LevyTax` event —
  assert the event-list diff in test 6.
- The Known Seam is documented, not engineered around: no media-aware
  planning sneaks in.
- New enum variants will fan out through exhaustive matches — keep each
  new arm minimal; the compiler is the checklist.
- `git add` new files so the diff-scoped reviewer sees them.
