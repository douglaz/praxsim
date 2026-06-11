# Implementation Spec 15: M13 Bank-Claim Debt Tender After Suspended Redemption

## Purpose

M10 proved that fractional demand claims are not specie: under suspended
convertibility, holders can request redemption and every request is refused.
Those claims remain outstanding, but they are not convertible into bank
reserves.

M11 made fiat spot acceptance explicit. M12 made fiat commodity-debt discharge
explicit. The remaining ambiguity is bank claims. The current `ParAll` default
still accepts demand claims in ordinary settlement paths for legacy
compatibility, but no scenario yet distinguishes:

1. a creditor refusing an unredeemable bank claim; from
2. a debt-discharge rule that forces bank claims to settle at par.

M13 adds that distinction for one narrow surface:

```text
public agent-to-agent commodity debts after suspended redemption
```

Add two built-in M3 scenarios:

1. `emerged-gold-bank-claim-debt-refusal-control`
2. `emerged-gold-bank-claim-debt-legal-tender`

Both start from the M10 suspended-redemption base. By tick 4, the bank is
non-convertible, bank credit is stopped, four claim holders request redemption,
and all four requests are refused. Then a commodity debt owed by one claim
holder comes due in the same tick:

```text
borrower:  AgentId(121)
lender:    AgentId(1)
due:       Gold(1)
due_tick:  Tick(4)
```

Agent 121 is a deterministic suspended-redemption claim holder: at the start of
tick 4 it has one demand claim, zero public fiat, and zero public specie. The
claim therefore becomes cleanly testable:

> Under `SpecieOnly` debt tender, agent 121 cannot discharge the commodity debt
> with an unredeemable bank claim and defaults. Under explicit
> `BankClaimsAndSpecie` debt tender, the same unredeemable claim discharges the
> same debt at par. The aggregate demand-claim stock does not change; only the
> holder changes.

This is bank-claim debt legal tender. It is not spot-market bank-note tender,
not bank-debt repayment, not issuer repayment, not redemption, and not a
combined fiat/bank crisis.

## Review Addenda (patched before implementation, 2026-06-09)

These refine the spec after a code review; they OVERRIDE anything below that conflicts.

1. **Single rb-lite phase, smallest milestone yet:** one new `PublicDebtTender` variant
   + two scenarios. The claim-transfer machinery already exists.
2. **THE load-bearing rule is already satisfied by M11/M12 machinery — do not reinvent
   it.** `transfer_spendable_with_media` (ledger.rs) does a true public-to-public
   transfer: `debit_balance(from, composition)` then `credited_balance(to, composition)`.
   So settling a commodity debt with `BankClaimsAndSpecie` debits the borrower's demand
   claim and CREDITS the agent-lender's demand claim — the claim is TRANSFERRED, not
   retired; aggregate demand claims, bank reserves, TMS, and commodity_base are all
   unchanged, and no redemption helper is touched. Route the commodity-debt path exactly
   as M12 does (`accepted_spendable_total` + `transfer_spendable_with_media` +
   `finish_settlement` + the existing `DebtPaymentAuditRecord`); add NO new ledger logic.
3. **`accepted_media()` helper must be restructured.** The current
   `tender_media(par_all, specie_only)` is a 2-bool encoding that can't express the 4th
   variant. Match `PublicDebtTender` directly: ParAll → fiat+claims+specie; SpecieOnly →
   specie; FiatAndSpecie → fiat+specie; `BankClaimsAndSpecie → claims+specie` (fiat
   FALSE). `public_debt_tender_name(BankClaimsAndSpecie) == "bank-claims-and-specie"`.
   Do NOT add a `PublicSpotTender` variant.
4. **The arithmetic (verified).** Agent 121 is the first of four refused
   suspended-redemption claim holders: at tick-4 start it holds exactly 1 demand claim,
   0 fiat, 0 specie. The seeded debt is `Gold(1)`. `SpecieOnly` → 0 paid, Defaulted;
   `BankClaimsAndSpecie` → 1 claim paid, Settled (the claim moves 121→agent 1; aggregate
   claims stay `Gold(4)`, reserves stay `Gold(2)`, fiat stays 0). Spot tender stays
   `SpecieOnly` in both. Find the seeded row by `(tick 4, from 121, to 1, owed 1)` — the
   base scenario may add other commodity-debt rows.
5. **Reuse `--debt-payment-tape` (no new flag). Matrix**: M3_SCENARIOS 18→20, both new
   scenarios SuspendedConvertibility for `tick >= 4` (mirroring suspended-redemption),
   `money_ledgers_reconcile_every_tick` adds both. The M3 golden
   (`0x27c2_820c_7db0_795a`) stays put — the new variant must not touch ParAll or any
   existing scenario path.

## Current Code Review

The current working tree is post-M12.

- `praxsim-core/src/money.rs`
  - `PublicDebtTender` currently has `ParAll`, `SpecieOnly`, and
    `FiatAndSpecie`.
  - `ParAll` already accepts demand claims, but it is a legacy compatibility
    policy. M13 needs an explicit demand-claim tender mode rather than using
    `ParAll` as the proof.
  - `PublicSpotTender` intentionally excludes bank claims from `FiatAndSpecie`.
    M13 should not add spot bank-claim tender.

- `praxsim-core/src/timemarket.rs`
  - `settle_due_debts_m3()` now threads `PublicDebtTender` only into
    `settle_commodity_debt_m3()`.
  - `settle_commodity_debt_m3()` already records `DebtPaymentAuditRecord` rows
    for every due commodity debt, including defaults.
  - `settle_bank_debt_m3()` and `settle_fiat_debt_m3()` still have special
    credit-retirement semantics. M13 must leave them untouched.

- `praxsim-core/src/scenario.rs`
  - `emerged_gold_suspended_redemption()` is the correct base:
    - it preserves the M6 bridge prefix;
    - it uses the M9 reserve-leashed bank;
    - it suspends convertibility at tick 4;
    - it stops bank credit before redemption;
    - it records four suspended redemption refusals.
  - M12 added `SeedCommodityDebt`, which is the right way to add the M13 fixture
    without depending on loan-order formation.

- `praxsim-core/src/report.rs`
  - `--debt-payment-tape` already reports payment composition by medium and
    tender policy.
  - Reuse it. Do not add another tape for M13.

- `praxsim-core/src/shadow.rs`
  - The credit-disabled shadow disables bank credit but preserves non-credit
    events.
  - `SetPublicDebtTender` and `SeedCommodityDebt` should continue to be
    preserved. In the shadow there are no bank-created demand claims, so
    `BankClaimsAndSpecie` cannot fabricate settlement.

- Docs
  - `README.md` already has M12 content in the current working tree.
  - `plan.md` still stops at M11 in the inspected copy. M13 implementation
    should update `plan.md` to mark M12 implemented and add the new M13 phase.

## Milestone Boundary

M13 includes:

- a new explicit debt tender mode for demand claims:
  - `PublicDebtTender::BankClaimsAndSpecie`;
- media-filtered commodity-debt settlement using that mode;
- two new built-in M3 scenarios:
  - `emerged-gold-bank-claim-debt-refusal-control`;
  - `emerged-gold-bank-claim-debt-legal-tender`;
- reuse of M12's `SeedCommodityDebt` and `--debt-payment-tape`;
- tests proving the M10 suspended-redemption prefix is preserved;
- tests proving all redemption requests are refused before the bank-claim debt
  settles;
- tests proving the refusal control defaults with zero payment;
- tests proving the legal-tender scenario settles with demand claims and no
  specie;
- tests proving aggregate demand claims, TMS, and bank reserves are unchanged by
  the legal-tender debt payment;
- README, `plan.md`, CLI help, scenario list, M3 matrix, and invariant updates.

M13 excludes:

- no bank-claim spot tender;
- no bank-claim tender for labor wages;
- no bank-claim tender for bank-loan repayment;
- no bank-claim tender for issuer-loan repayment;
- no redemption change and no reserve transfer;
- no bank closure, holiday, or capital control;
- no depositor panic model;
- no fiat issuer and no fiat printing in the new scenarios;
- no combined bank+fiat crisis scenario;
- no changes to M10/M11/M12 built-in scenario behavior.

The exclusion of bank-debt repayment is load-bearing. A borrower repaying a bank
with bank claims can retire or clear credit instruments. That is a different
accounting problem from a public commodity creditor being forced to accept a
bank claim.

## Domain Semantics

### New Debt Tender Mode

Extend only `PublicDebtTender`:

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PublicDebtTender {
    #[default]
    ParAll,
    SpecieOnly,
    FiatAndSpecie,
    BankClaimsAndSpecie,
}
```

Accepted media:

```text
ParAll              -> fiat, demand claims, specie
SpecieOnly          -> specie only
FiatAndSpecie       -> fiat and specie
BankClaimsAndSpecie -> demand claims and specie
```

Formatter:

```rust
PublicDebtTender::BankClaimsAndSpecie -> "bank-claims-and-specie"
```

Do not add a matching `PublicSpotTender` variant in M13. Public spot exchange
remains governed by M11's existing three modes.

### Debit Order

Keep the existing debit order inside `MoneySystem::debit_plan_with_media()`:

```text
fiat -> demand claims -> specie
```

For `BankClaimsAndSpecie`, fiat is not accepted, so the effective order is:

```text
demand claims -> specie
```

That order is intentional: if a debtor holds both demand claims and specie, the
legal-tender claim is spent before specie.

### No Money Creation Or Redemption

A bank-claim debt payment is a transfer of a claim between public holders:

```text
borrower demand claims -= paid
lender demand claims += paid
aggregate demand claims unchanged
bank reserves unchanged
TMS unchanged
commodity base unchanged
```

Do not call redemption helpers. Do not credit public specie. Do not debit bank
reserves. Do not retire claims when the payee is an ordinary agent.

## New Built-In Scenarios

Add:

```text
emerged-gold-bank-claim-debt-refusal-control
emerged-gold-bank-claim-debt-legal-tender
```

Both should be built from `emerged_gold_suspended_redemption()` and keep its
existing tick-4 event order:

```text
SetRegime(SuspendedConvertibility)
SetBankConvertibility(bank 1, false)
StopBankCredit(bank 1)
RedeemDemandClaims(bank 1, AllClaimHolders)
```

Then append tick-4 events:

```text
SetPublicSpotTender(SpecieOnly)
SetPublicDebtTender(<scenario policy>)
SeedCommodityDebt {
    lender: AgentId(1),
    borrower: AgentId(121),
    principal: Gold(1),
    due: Gold(1),
    due_tick: Tick(4),
    purpose: DebtPurpose::Consumption,
}
```

Policies:

```text
refusal-control -> PublicDebtTender::SpecieOnly
legal-tender    -> PublicDebtTender::BankClaimsAndSpecie
```

The public spot tender is `SpecieOnly` in both scenarios. This keeps the proof
limited to debt discharge. It also prevents any later same-tick spot activity
from making bank-claim circulation look like spot acceptance.

The new scenarios should use the same bank and no issuer:

```text
bank reserves at tick 4: Gold(2)
demand claims at tick 4 before debt settlement: Gold(4)
public fiat: Gold(0)
```

Expected seeded debt payment:

```text
SpecieOnly:
  paid 0, remaining 1, fiat 0, demand_claims 0, specie 0, state defaulted

BankClaimsAndSpecie:
  paid 1, remaining 0, fiat 0, demand_claims 1, specie 0, state settled
```

The debt-payment tape may contain other due commodity debts from the base
scenario. Tests must identify the seeded row by tick, borrower, lender, and
amount rather than assuming the tape has exactly one row.

## Implementation Tasks

1. Extend `PublicDebtTender` with `BankClaimsAndSpecie`.
2. Extend `PublicDebtTender::accepted_media()` and
   `public_debt_tender_name()`.
3. Add a focused unit test proving `BankClaimsAndSpecie` accepts demand claims
   and specie but rejects fiat.
4. Add `ScenarioName` variants:
   - `EmergedGoldBankClaimDebtRefusalControl`
   - `EmergedGoldBankClaimDebtLegalTender`
5. Add scenario info rows and README/CLI scenario listings.
6. Add scenario constructors built from `emerged_gold_suspended_redemption()`.
7. Add both new scenarios to M3 matrices:
   - `M3_SCENARIOS` 18 -> 20;
   - ledger reconciliation list;
   - expected regime helper: `SuspendedConvertibility` for ticks `>= 4`, same
     as the M10 suspended-redemption scenario.
8. Reuse `--debt-payment-tape`; no new CLI flag.
9. Update `README.md`.
10. Update `plan.md`:
    - add Phase 2G for implemented M12 if still missing;
    - add Phase 2H for M13 after implementation;
    - remove debt-discharge legal tender from "possible later phases" once M12
      is documented.
11. Preserve the M3 golden hash:

    ```text
    0x27c2_820c_7db0_795a
    ```

    The new enum variant must not affect `ParAll`, existing scenario behavior,
    or the fiat-credit-expansion golden path.

## Acceptance Tests

Add `praxsim-core/tests/m13_bank_claim_tender.rs`.

Required tests:

1. `m13_scenarios_preserve_m6_bridge_prefix`
   - both scenarios start with the exact `emerged_gold_bridge_agents()` prefix;
   - bridge public specie remains `Gold(16)`;
   - bridge agents have zero `stock[GOLD]`;
   - add-on agent IDs remain above 10.

2. `m13_scenarios_match_suspended_redemption_prefix`
   - compare both new scenarios with `emerged-gold-suspended-redemption`;
   - M3 and bank-audit records match through ticks `< 4`;
   - no fiat appears in any record.

3. `m13_redemption_is_suspended_before_debt_payment`
   - redemption tape in both scenarios has requested `Gold(4)`;
   - honored `Gold(0)`;
   - failed `Gold(4)`;
   - every row outcome is `Suspended`;
   - bank reserves remain `Gold(2)`;
   - bank convertibility is false at tick 4.

4. `claim_debt_refusal_defaults_without_specie`
   - find the seeded debt row:

     ```text
     tick 4, from 121, to 1, owed 1
     ```

   - row tender is `PublicDebtTender::SpecieOnly`;
   - row paid is `Gold(0)`;
   - row remaining is `Gold(1)`;
   - row demand_claims is `Gold(0)`;
   - row public_specie is `Gold(0)`;
   - state is `Defaulted`.

5. `claim_debt_legal_tender_spends_unredeemable_claim`
   - find the same seeded debt row;
   - row tender is `PublicDebtTender::BankClaimsAndSpecie`;
   - row paid is `Gold(1)`;
   - row remaining is `Gold(0)`;
   - row demand_claims is `Gold(1)`;
   - row public_fiat is `Gold(0)`;
   - row public_specie is `Gold(0)`;
   - state is `Settled`.

6. `claim_legal_tender_transfers_claim_without_redemption`
   - compare tick-4 final records:
     - aggregate demand claims remain `Gold(4)`;
     - bank reserves remain `Gold(2)`;
     - public fiat remains `Gold(0)`;
     - TMS remains public specie + demand claims;
   - in the legal scenario, agent 121 loses one demand claim and agent 1 gains
     one demand claim;
   - no bank reserve movement occurs from the debt payment.

7. `spot_tender_remains_specie_only`
   - both new scenarios set `PublicSpotTender::SpecieOnly`;
   - any `payment_audit` spot rows have zero demand-claim payment volume.

8. `m13_shadow_preserves_policy_but_has_no_claim_to_tender`
   - credit-disabled shadow preserves `SetPublicDebtTender` and
     `SeedCommodityDebt`;
   - shadow disables bank credit, so no demand claims are created;
   - the legal-tender shadow has zero demand-claim debt-payment volume for the
     seeded row.

9. Existing tests continue passing:
   - all M10 redemption tests;
   - all M12 debt-tender tests;
   - `cargo test -p praxsim-core golden_m3_series_is_stable`;
   - `cargo test`.

Manual tape checks:

```bash
cargo run -q -p praxsim -- run emerged-gold-bank-claim-debt-refusal-control --redemption-tape
cargo run -q -p praxsim -- run emerged-gold-bank-claim-debt-refusal-control --debt-payment-tape
cargo run -q -p praxsim -- run emerged-gold-bank-claim-debt-legal-tender --redemption-tape
cargo run -q -p praxsim -- run emerged-gold-bank-claim-debt-legal-tender --debt-payment-tape
cargo run -q -p praxsim -- run emerged-gold-bank-claim-debt-legal-tender --money-tape
```

Expected seeded debt rows:

```text
refusal: tick 4, from 121, to 1, paid 0, claims 0, specie 0, tender specie-only, defaulted
legal:   tick 4, from 121, to 1, paid 1, claims 1, specie 0, tender bank-claims-and-specie, settled
```

## Documentation Updates

README:

- add an M13 milestone bullet;
- add two scenario-table rows;
- add a subsection:

  ```text
  ### Emerged-gold bank-claim debt tender
  ```

- explain that redemption is suspended first, then the unredeemable claim either
  cannot or can discharge a public commodity debt depending on the debt-tender
  rule.

`plan.md`:

- add Phase 2G for M12 if missing;
- add Phase 2H:

  ```text
  Phase 2H (M13) — suspended bank-claim debt tender — IMPLEMENTED (...)
  ```

- keep later phases for:
  - bank-claim spot tender;
  - bank/issuer repayment tender;
  - endogenous bank closure/panic;
  - combined bank+fiat crisis;
  - runtime V2-to-M3 bridge;
  - population scaling/export-serde.

CLI help:

- add examples for the two new scenarios using `--debt-payment-tape`;
- no new flags.

## Handoff Notes

- Do not use `ParAll` as the legal-tender proof. `ParAll` is legacy
  compatibility and accepts fiat too. M13 needs an explicit bank-claim policy.
- Do not add `BankClaimsAndSpecie` to `PublicSpotTender` in this milestone.
- Do not alter redemption. The claim must be refused first, then transferred as
  a debt payment only under legal tender.
- Do not retire demand claims when an ordinary public creditor receives them.
- Do not change bank or issuer repayment paths.
- Identify M13's seeded debt row by `(tick, from, to, owed)`, not by assuming
  the debt tape has only one row.
- Preserve `ParAll` behavior and the M3 golden hash.
