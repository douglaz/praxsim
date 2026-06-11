# Implementation Spec 14: M12 Debt-Discharge Legal Tender For Commodity Debts

## Purpose

M11 made public spot-good tender acceptance explicit. It proved that fiat does
not displace emerged-gold specie in spot payments merely because fiat was
printed; displacement requires an acceptance rule at the exchange surface.

The next missing surface is debt discharge. Historically, legal tender matters
most sharply when a debtor can extinguish a money debt with a medium the
creditor would otherwise refuse. The current M3 debt path still uses the legacy
aggregate spendable rule for ordinary agent-to-agent commodity debts:

```text
public fiat + demand claims + public specie
```

and pays in the legacy order:

```text
fiat -> demand claims -> specie
```

That is the same ambiguity M11 removed from spot exchange. M12 removes it from
one deliberately narrow debt surface: **public commodity debts owed by one
agent to another agent**.

Add two built-in emerged-gold M3 scenarios:

1. `emerged-gold-fiat-debt-refusal-control`
2. `emerged-gold-fiat-debt-legal-tender`

Both start from the M7 emerged-gold fiat-print base:

```text
M6 bridge public specie: Gold(16)
tick 0 public fiat print: Gold(8) to agents 7 and 8
public spot tender: SpecieOnly
seeded commodity debt: agent 7 owes agent 1 Gold(4), due at tick 0
```

The only difference is the **commodity-debt discharge policy**:

```text
refusal-control: SpecieOnly
legal-tender:   FiatAndSpecie
```

The claim becomes testable:

> The same debtor, holding the same fiat and specie balances, settles the same
> commodity debt with specie under a specie-only discharge rule, but settles it
> with fiat under a fiat-and-specie legal-tender rule. Legal tender changes the
> payment composition of debt discharge; it does not create money, does not
> redeem bank claims, and does not alter spot-market acceptance.

This is a debt-discharge legal-tender milestone, not a bank-note legal-tender
milestone and not a combined crisis scenario.

## Review Addenda (patched before implementation, 2026-06-09)

These refine the spec after a code review; they OVERRIDE anything below that conflicts.

1. **Single rb-lite phase**, M11-shaped and well-seamed: M11 already built
   `accepted_spendable_total` / `transfer_spendable_with_media`. Verified:
   `settle_commodity_debt_m3` (timemarket.rs:1325) currently does
   `payment = spendable_total(borrower).min(owed)` + `transfer_spendable(borrower,
   lender, payment)` + `finish_settlement` — the exact ParAll path M12 generalizes;
   `settle_bank_debt_m3` (1349) and `settle_fiat_debt_m3` (1414) stay untouched;
   `settle_due_debts_m3` (1284, called at society.rs:682); Society has `next_debt_id`
   (init 1), `public_spot_tender`, `payment_audit`. M3_SCENARIOS = 16.
2. **THE regression risk: ParAll commodity settlement must be byte-identical.** Only the
   `settle_commodity_debt_m3` branch threads the policy; the `settle_due_debts_m3`
   dispatch and the bank/fiat/fiscal branches are unchanged. `commodity-credit-neutral`
   is the LIVE M3 scenario whose commodity debts flow through this path — it AND the M3
   golden (`0x27c2_820c_7db0_795a`, fiat-credit-expansion, whose debts are FiatCredit)
   AND all M8/M9/M10 bank/issuer-repayment tests MUST stay byte-stable. If the golden
   moves, the ParAll path leaked — fix the leak, never the constant.
3. **The arithmetic and tick-0 order.** Agent 7 holds `Gold(4)` printed fiat (half of
   the 8 split across 7,8) plus `Gold(4)` bridge specie; the seeded debt is `Gold(4)`.
   Events apply at tick-0 start in order (FiatPrint, SetPublicSpotTender(SpecieOnly),
   SetPublicDebtTender(scenario), SeedCommodityDebt) BEFORE `settle_due_debts_m3`, so the
   due-tick-0 debt settles immediately: `SpecieOnly` → 4 specie / 0 fiat; `FiatAndSpecie`
   → 4 fiat / 0 specie (fiat first). **Spot tender stays `SpecieOnly` in BOTH** scenarios
   — the new policy is debt-only. Prove via the debt-payment tape composition, NOT agent
   7's end-of-tick specie (the later SpecieOnly spot market perturbs it, per the spec's
   own test note).
4. **`SeedCommodityDebt` is a pure fixture**: append one `DebtContract`
   (CreditSource::Commodity, CreditLender::Agent) and bump `next_debt_id` — no money
   transfer, no future-money reservation, no `LoanTrade`, no loan-book touch, no
   money-stock/TMS change.
5. **Record a debt-payment row for EVERY due M3 COMMODITY debt** attempted (incl.
   zero-payment defaults, and incl. `commodity-credit-neutral`'s debts) — never for
   bank/issuer/fiscal repayment. A SEPARATE `DebtPaymentAuditRecord` + `--debt-payment-tape`
   (do NOT reuse M11's `--payment-tape`); it joins the existing "only one tape" set and
   the M3-only gate. **Matrix**: M3_SCENARIOS 16→18, both new scenarios Fiat after tick 0,
   `money_ledgers_reconcile_every_tick` adds both. Golden constant stays put.

## Current Code Review

The M11 implementation left a clean seam for M12.

- `praxsim-core/src/money.rs`
  - `PublicSpotTender` already maps tender policy to `AcceptedMedia`.
  - The mapping is useful, but the type name is spot-specific. M12 should add a
    separate debt-discharge policy instead of reusing `PublicSpotTender` for a
    debt surface.

- `praxsim-core/src/ledger.rs`
  - `transfer_spendable()` delegates to
    `transfer_spendable_with_media(..., ParAll.accepted_media())`.
  - `accepted_spendable_total()` and `transfer_spendable_with_media()` are the
    exact primitives needed for commodity-debt discharge.
  - Do not change the debit order inside an accepted set. Fiat remains spent
    before demand claims before specie whenever fiat is accepted.

- `praxsim-core/src/timemarket.rs`
  - `settle_due_debts_m3()` dispatches by `DebtContract.funding`.
  - `settle_commodity_debt_m3()` currently uses
    `money_system.spendable_total()` and `transfer_spendable()`, which means it
    is implicitly `ParAll`.
  - `settle_bank_debt_m3()` and `settle_fiat_debt_m3()` have special repayment
    accounting:
    - bank-credit repayment can absorb claims and retire fiduciary principal;
    - fiat-credit repayment draws fiat only and retires issuer credit.
  - M12 must not thread legal tender into those two special paths.

- `praxsim-core/src/society.rs`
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

  - This is ideal for M12: a tick-0 debt-tender event and a tick-0 seeded debt
    are both visible before debt settlement in the same tick.
  - `Society` already stores `public_spot_tender`. M12 should add a separate
    `public_debt_tender` field with a `ParAll` default.

- `praxsim-core/src/scenario.rs`
  - `emerged_gold_fiat_displacement()` is still the right base: it preserves the
    M6 bridge and performs the exact M7 fiat print to agents 7 and 8.
  - There is currently no `MarketScenario.initial_debts` field and no event for
    seeding an already-existing debt. M12 should add a narrow event rather than
    depending on endogenous loan-order matching for the proof.

- `praxsim-core/src/record.rs` and `report.rs`
  - `PaymentAuditRecord` is spot-payment shaped and stores
    `PublicSpotTender`.
  - M12 should add a separate debt-payment audit record and tape instead of
    changing the M11 `--payment-tape` header or semantics.

- `praxsim-core/src/shadow.rs`
  - The credit-disabled shadow strips `FiatPrint` and preserves other events by
    default.
  - M12 debt-tender and debt-seed events should be preserved. In the shadow,
    there will be no printed fiat, so legal tender cannot fabricate a fiat debt
    payment.

## Milestone Boundary

M12 includes:

- an explicit public commodity-debt discharge tender policy;
- media-filtered repayment for `CreditSource::Commodity` debts whose lender is
  `CreditLender::Agent`;
- a scenario event that seeds an already-existing commodity debt without
  creating a loan trade or transferring present money;
- a debt-payment audit record and `--debt-payment-tape`;
- two new built-in M3 scenarios:
  - `emerged-gold-fiat-debt-refusal-control`;
  - `emerged-gold-fiat-debt-legal-tender`;
- tests proving both scenarios share the same bridge, fiat print, spot policy,
  and seeded debt;
- tests proving the refusal control uses zero fiat in commodity-debt settlement;
- tests proving the legal-tender scenario uses fiat before specie to settle the
  same debt;
- tests proving spot tender remains specie-only in both new scenarios, so the
  new policy is debt-only;
- README, `plan.md`, CLI help, scenario list, tape, M3 matrix, and invariant
  updates.

M12 excludes:

- no bank demand-claim legal tender;
- no legal tender for `CreditSource::BankFiduciary` repayment;
- no legal tender for `CreditSource::FiatCredit` repayment;
- no labor-market forced tender;
- no tax receivability or state demand for fiat;
- no endogenous creditor psychology;
- no price controls, dual exchange rates, court process, or enforcement costs;
- no bank closure, capital controls, or specie confiscation;
- no combined bank+fiat crisis scenario;
- no changes to M7/M8/M9/M10/M11 built-in scenario behavior.

The exclusion of bank and issuer repayment is load-bearing. Those paths retire
or clear credit instruments. Letting arbitrary legal-tender media enter them
would change money-retirement semantics and should be a later, separate
milestone.

## Domain Semantics

### Debt Discharge Tender

Add a debt-specific policy:

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PublicDebtTender {
    #[default]
    ParAll,
    SpecieOnly,
    FiatAndSpecie,
}
```

The mapping mirrors M11 but applies only to commodity-debt settlement:

```text
ParAll         -> accept fiat, demand claims, specie
SpecieOnly     -> accept specie only
FiatAndSpecie  -> accept fiat and specie only
```

Use a separate formatter:

```rust
pub fn public_debt_tender_name(tender: PublicDebtTender) -> &'static str
```

Use the same `AcceptedMedia` struct already used by spot settlement. If useful,
factor a tiny shared helper so both tender enums can return accepted media
without duplicating fragile logic.

### Commodity Debt Only

M12 applies only when:

```rust
debt.funding == CreditSource::Commodity
debt.lender == CreditLender::Agent(_)
```

For that path, settlement becomes:

```text
accepted = society.public_debt_tender.accepted_media()
payment = min(owed, borrower.accepted_spendable_total(accepted))
transfer_spendable_with_media(borrower, lender, payment, accepted)
```

Then use the existing `finish_settlement()` rule:

```text
paid >= due -> Settled
paid < due  -> Defaulted
```

This preserves the existing partial-payment/default semantics.

Under `ParAll`, this must be byte-identical to the current implementation:

```text
accepted_spendable_total(ParAll) == spendable_total()
transfer_spendable_with_media(ParAll) == transfer_spendable()
```

### Bank And Issuer Debts Stay Special

Do not apply `PublicDebtTender` to:

```rust
CreditSource::BankFiduciary(_)
CreditSource::FiatCredit(_)
CreditSource::FiatFiscal(_)
```

Existing rules remain:

- bank-credit repayment uses bank absorption, reserve movement, and fiduciary
  retirement;
- issuer-credit repayment accepts fiat only and retires fiat principal;
- fiscal pseudo-debt remains defaulted.

This preserves M8-M10 semantics and keeps the M3 golden stable.

### Seeded Commodity Debt Event

Add a scenario event:

```rust
SeedCommodityDebt {
    lender: AgentId,
    borrower: AgentId,
    principal: Gold,
    due: Gold,
    due_tick: Tick,
    purpose: DebtPurpose,
}
```

When applied, append a `DebtContract`:

```rust
DebtContract {
    id: self.next_debt_id,
    lender: CreditLender::Agent(lender),
    borrower,
    opened_tick: self.tick,
    due_tick,
    principal,
    due,
    paid: Gold::ZERO,
    state: DebtState::Open,
    purpose,
    funding: CreditSource::Commodity,
}
```

Then increment `self.next_debt_id`.

This event represents an already-existing contract for scenario isolation. It
must not:

- transfer present money;
- reserve future money;
- append a `LoanTrade`;
- touch the loan order book;
- change money stock or TMS.

### New Built-In Scenarios

Add:

```text
emerged-gold-fiat-debt-refusal-control
emerged-gold-fiat-debt-legal-tender
```

Both should be built from `emerged_gold_fiat_displacement()` and then append
three tick-0 events:

```text
SetPublicSpotTender(SpecieOnly)
SetPublicDebtTender(<scenario policy>)
SeedCommodityDebt {
    lender: AgentId(1),
    borrower: AgentId(7),
    principal: Gold(4),
    due: Gold(4),
    due_tick: Tick(0),
    purpose: DebtPurpose::Consumption,
}
```

The debt amount is intentionally `Gold(4)`: agent 7 receives `Gold(4)` fiat and
already holds `Gold(4)` emerged-gold specie in the bridge. Therefore:

```text
SpecieOnly debt tender:
  debt payment = 4 specie, 0 fiat

FiatAndSpecie debt tender:
  debt payment = 4 fiat, 0 specie
```

Both scenarios should keep public spot tender at `SpecieOnly` so fiat debt
discharge does not imply fiat spot-sale acceptance.

## Audit Surface

Add:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebtPaymentState {
    Settled,
    Defaulted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebtPaymentAuditRecord {
    pub tick: u64,
    pub debt: u64,
    pub from: AgentId,
    pub to: AgentId,
    pub owed: Gold,
    pub paid: Gold,
    pub remaining: Gold,
    pub public_fiat: Gold,
    pub demand_claims: Gold,
    pub public_specie: Gold,
    pub tender: PublicDebtTender,
    pub state: DebtPaymentState,
}
```

Record one row for every due commodity debt attempted in M3, including
zero-payment defaults. Do not record bank-credit or issuer-credit repayment rows
in M12.

Add:

```rust
pub fn render_debt_payment_tape(records: &[DebtPaymentAuditRecord]) -> String
```

CSV header:

```text
tick,debt,from,to,owed,paid,remaining,public_fiat,demand_claims,public_specie,tender,state
```

CLI flag:

```text
--debt-payment-tape
```

It joins the existing one-tape exclusion set and is M3-only.

## Implementation Tasks

1. Add `PublicDebtTender` and `public_debt_tender_name()` in
   `praxsim-core/src/money.rs`.
2. Add `public_debt_tender: PublicDebtTender` to `Society`, defaulting to
   `ParAll`.
3. Add `EventKind::SetPublicDebtTender(PublicDebtTender)` and apply it in
   `Society::apply_event_kind()`.
4. Add `EventKind::SeedCommodityDebt { ... }` and an `apply_seed_commodity_debt`
   helper in `Society`.
5. Thread `PublicDebtTender` into `settle_due_debts_m3()` and only into
   `settle_commodity_debt_m3()`.
6. Keep `settle_bank_debt_m3()` and `settle_fiat_debt_m3()` unchanged.
7. Add `DebtPaymentAuditRecord` and render support.
8. Add `Society.debt_payment_audit: Vec<DebtPaymentAuditRecord>`.
9. Add `--debt-payment-tape` to the CLI parse, help text, one-tape validation,
   M3-only validation, and tape rendering branch.
10. Add the two M12 scenarios to `ScenarioName`, `BUILTIN_SCENARIOS`,
    `builtin_market_scenario()`, kind/regime helpers, scenario lists, and docs.
11. Update M3 test matrices from 16 to 18 scenarios.
12. Preserve the existing M3 golden hash:

    ```text
    0x27c2_820c_7db0_795a
    ```

    If it changes, the `ParAll` regression path leaked.

## Acceptance Tests

Add `praxsim-core/tests/m12_debt_tender.rs`.

Required tests:

1. `m12_scenarios_preserve_m6_bridge_prefix`
   - both new scenarios start with the exact `emerged_gold_bridge_agents()`
     prefix;
   - bridge public specie remains `Gold(16)`;
   - bridge agents have zero `stock[GOLD]`.

2. `m12_scenarios_share_same_fiat_print_and_seeded_debt`
   - both scenarios print `Gold(8)` to agents 7 and 8;
   - both set `PublicSpotTender::SpecieOnly`;
   - refusal sets `PublicDebtTender::SpecieOnly`;
   - legal sets `PublicDebtTender::FiatAndSpecie`;
   - both seed the same commodity debt:

     ```text
     lender 1, borrower 7, principal 4, due 4, due_tick 0
     ```

3. `refusal_control_discharges_debt_with_specie_only`
   - debt-payment tape has exactly one row for the seeded debt;
   - row has `public_fiat == Gold(0)`;
   - row has `demand_claims == Gold(0)`;
   - row has `public_specie == Gold(4)`;
   - row has `tender == PublicDebtTender::SpecieOnly`;
   - row state is `Settled`;
   - all spot payment rows, if any, have zero fiat because spot tender is
     specie-only.

4. `legal_tender_discharges_debt_with_fiat_before_specie`
   - debt-payment tape has exactly one row for the seeded debt;
   - row has `public_fiat == Gold(4)`;
   - row has `demand_claims == Gold(0)`;
   - row has `public_specie == Gold(0)`;
   - row has `tender == PublicDebtTender::FiatAndSpecie`;
   - row state is `Settled`;
   - the debt audit composition proves the debt settlement did not debit
     specie. Do not assert agent 7's final end-of-tick specie balance unless the
     test isolates settlement from later spot-market activity.

5. `legal_tender_differs_from_refusal_only_by_debt_discharge_policy`
   - same bridge prefix;
   - same fiat issue;
   - same public spot tender;
   - same seeded debt;
   - same aggregate public fiat `Gold(8)`;
   - same demand claims `Gold(0)`;
   - different debt-payment composition.

6. `m12_shadow_strips_fiat_print_but_preserves_debt_policy_and_seeded_debt`
   - shadow keeps `SetPublicDebtTender` and `SeedCommodityDebt`;
   - shadow removes `FiatPrint`;
   - legal-tender shadow has zero fiat debt-payment volume.

7. `par_all_commodity_debt_settlement_stays_legacy`
   - unit-level test in `timemarket.rs` or `ledger.rs`;
   - construct a borrower with fiat, claims, and specie;
   - settle a commodity debt under `PublicDebtTender::ParAll`;
   - assert the composition matches the old order: fiat, then claims, then
     specie.

8. Existing tests continue passing:
   - `cargo test -p praxsim-core golden_m3_series_is_stable`;
   - all M8-M10 bank/issuer repayment tests;
   - all M11 payment-tender tests.

CLI tests:

- `--debt-payment-tape` works for both M12 scenarios;
- `--debt-payment-tape` is rejected for M0/M1/M2/V2 scenarios;
- selecting `--debt-payment-tape` with another tape errors via the existing
  one-tape rule.

Manual tape checks:

```bash
cargo run -q -p praxsim -- run emerged-gold-fiat-debt-refusal-control --debt-payment-tape
cargo run -q -p praxsim -- run emerged-gold-fiat-debt-legal-tender --debt-payment-tape
```

Expected debt-payment rows:

```text
refusal: tick 0, debt 1, from 7, to 1, paid 4, fiat 0, claims 0, specie 4, tender specie-only, settled
legal:   tick 0, debt 1, from 7, to 1, paid 4, fiat 4, claims 0, specie 0, tender fiat-and-specie, settled
```

## Documentation Updates

Update `plan.md` after Phase 2F with:

```text
Phase 2G (M12) — debt-discharge legal tender for commodity debts — IMPLEMENTED (...)
```

The phase text should emphasize:

- M12 uses the same emerged-gold fiat-print base as M11;
- public spot tender remains specie-only in both scenarios;
- legal tender applies only to commodity debt discharge;
- fiat payment of the debt changes money composition, not aggregate money
  stock;
- bank claims, bank repayment, issuer repayment, labor wages, tax receivability,
  and combined crisis behavior remain out of scope.

Update the README:

- milestone bullet for M12;
- M3 scenario table rows;
- a short `### Emerged-gold debt-discharge tender` subsection with commands.

Update CLI help examples with one `--debt-payment-tape` command.

## Handoff Notes

- Keep the default `PublicDebtTender::ParAll` boring. Existing scenarios should
  not know this milestone exists.
- Do not rename `PublicSpotTender` during M12. A broad tender abstraction can
  come later if spot, debt, labor, and bank-note tender all converge.
- Do not reuse `--payment-tape` for debt rows in this milestone. Keeping a
  separate debt-payment tape avoids changing the M11 audit contract.
- Do not seed the M12 debt through loan-order matching. The milestone tests a
  discharge rule, not time-market order formation.
- The debt seed is a scenario fixture. It should create a `DebtContract` and
  nothing else.
- Preserve deterministic event order. At tick 0, apply fiat print, spot tender,
  debt tender, and debt seed before settlement.
- Any change to the M3 golden hash means the legacy `ParAll` path changed.
  Revert the behavior change, not the constant.
