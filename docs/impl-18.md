# Implementation Spec 18: M16 Issuer Fiat-Credit Repayment Tender

## Purpose

M11 through M15 made tender behavior explicit on five monetary surfaces:

- M11: public spot exchange with fiat;
- M12: public commodity-debt discharge with fiat;
- M13: public commodity-debt discharge with unredeemable bank claims;
- M14: public spot exchange with unredeemable bank claims;
- M15: bank-loan repayment with unredeemable bank claims.

The remaining repayment surface named in `plan.md` is issuer fiat-credit
repayment. The current code already has a separate settlement branch for
`CreditSource::FiatCredit(issuer)` in `settle_fiat_debt_m3()`, but the accepted
media are implicit: it draws only the borrower's public fiat and never draws
specie or bank claims.

That fiat-only rule is correct and load-bearing. `concerns2.md` resolved the old
bug by choosing Option A: fiat-credit principal retires only when public fiat
returns to the issuer. Specie must not retire fiat credit, because the created
fiat would remain in circulation while the issuer asset was marked retired.

M16 makes that institutional repayment surface explicit without broadening it:

1. `emerged-gold-issuer-repayment-fiat-refusal-control`
2. `emerged-gold-issuer-repayment-fiat-tender`

Both start from the M8 `emerged-gold-fiat-credit-expansion` base. At tick 13,
the scenarios make existing issuer debt 10 due immediately. In the base loan
tape, debt 10 is a real `FiatCredit(1)` project-funding debt opened at tick 2
for borrower 212. Borrower 212 still holds one public fiat unit at tick 13.

Under `FiatRefused`, the issuer refuses fiat repayment on the proof debt. The
borrower keeps the fiat, no issuer credit principal retires, and the debt
defaults. Under `FiatOnly`, the issuer accepts returned fiat. The borrower's
fiat is retired into the issuer ledger, issuer credit outstanding falls by one,
TMS falls by one, and debt 10 settles.

This is issuer fiat-credit repayment tender. It is not public commodity-debt
discharge, spot exchange, bank-loan repayment, tax receivability, wage tender,
fiat printing, fiscal spending, redemption, bank closure, depositor panic, or a
combined bank+fiat crisis.

## Review Addenda (patched before implementation, 2026-06-10)

These refine the spec after a code review; they OVERRIDE anything below that conflicts.

1. **Single rb-lite phase, M15-shaped but simpler** (binary tender; the `FiatOnly` path
   already exists). Verified: `settle_fiat_debt_m3` already computes
   `payment = owed.min(money_system.public_fiat(borrower))` and uses
   `debit_fiat_for_repayment` + `absorb_issuer_payment` + `retire_credit_principal`;
   `DebtSettlementM3Context` carries `public_debt_tender`/`bank_repayment_tender` +
   their audits to extend; the base `emerged_gold_fiat_credit_expansion` debt 10 is
   exactly `FiatCredit(1)`/borrower 212/present 1/future_due 1 (due ~tick 15), and agent
   212 holds 1 public fiat / 0 specie at tick 13. `SetDebtDueTick` (M15) is reused.
2. **THE regression risk: the golden scenario IS the M16 base.** `golden_m3_series_is_stable`
   hashes `FiatCreditExpansion` (seed 31) — and those fiat-credit debts settle through
   the very `settle_fiat_debt_m3` being modified. `IssuerRepaymentTender::FiatOnly`
   (default) MUST be byte-identical to today: `FiatOnly → payment = owed.min(public_fiat)`,
   `FiatRefused → payment = 0`. The golden `0x27c2_820c_7db0_795a` stays put and the M16
   scenarios are NOT added to it (it is scenario-specific — the spec's item-23 "global
   hash" hedge does not apply). The four concerns2 locking tests
   (`fiat_credit_repayment_retires_created_principal_in_ledger`,
   `fiat_credit_repayment_with_only_specie_defaults`,
   `fiat_credit_partial_fiat_repayment_retires_only_returned_fiat`,
   `fiat_credit_missing_issuer_defaults_without_panic`) and all M8 fiat-credit tests must
   stay green untouched.
3. **Preserve the concerns2 Option-A invariant: `credit_retired` is honest money-stock
   contraction.** `settle_fiat_debt_m3` stays FIAT-ONLY — keep `debit_fiat_for_repayment`;
   NEVER call `debit_for_repayment` / `*_with_claim_limits` / `*_with_media_and_claim_limits`
   / `transfer_spendable_with_media` / any bank absorption; NEVER debit specie or demand
   claims for `FiatCredit`; NEVER move `issuer_gold_vault`. Do not use `AcceptedMedia` as
   a general debit gate — a binary `IssuerRepaymentTender::accepts_fiat()` is fine.
4. **The proof (verified base): accelerate the EXISTING debt 10** (FiatCredit(1),
   borrower 212, owed 1) to tick 13 via `SetDebtDueTick { DebtId(10), Tick(13) }` — NO
   seed, NO FiatPrint, NO scale/stock mutation. Borrower 212 holds 1 fiat / 0 specie.
   `FiatRefused` → paid 0, credit_retired 0, Defaulted (fiat overhang retained);
   `FiatOnly` → paid 1, public_fiat 1, credit_retired 1, Settled (fiat retired into the
   issuer, public fiat −1, TMS −1, `fiat_credit_outstanding` −1, `fiat_retired` +1,
   specie/commodity base unchanged). Identify the proof row by
   `(tick 13, debt 10, borrower 212, issuer 1)`.
5. **Separate everything from public/bank tender:** new `IssuerRepaymentTender` enum
   (NOT `PublicDebtTender`/`BankRepaymentTender`), new `IssuerRepaymentAuditRecord`
   (`public_specie` always 0; exposes `credit_retired`) + a NEW `--issuer-repayment-tape`
   (M3-only, one-tape exclusion; do not touch `--debt-payment-tape`/`--bank-repayment-tape`),
   new `SetIssuerRepaymentTender` event (M0-ignored, shadow-preserved),
   `DebtSettlementM3Context` += `issuer_repayment_tender` + `issuer_repayment_audit`.
   `M3_SCENARIOS` is a slice — append the two names; regime is `Fiat` for all ticks (like
   the base).

## Current Code Review

The current code is post-M15.

- `praxsim-core/src/timemarket.rs`
  - `DebtSettlementM3Context` already carries `public_debt_tender`,
    `bank_repayment_tender`, `debt_payment_audit`, and
    `bank_repayment_audit`.
  - `settle_due_debts_m3()` routes by `DebtContract::funding`:
    - `CreditSource::Commodity` -> `settle_commodity_debt_m3()`;
    - `CreditSource::BankFiduciary(bank_id)` -> `settle_bank_debt_m3()`;
    - `CreditSource::FiatCredit(issuer_id)` -> `settle_fiat_debt_m3()`.
  - `settle_fiat_debt_m3()` currently:
    - verifies `debt.lender == CreditLender::Issuer(issuer_id)`;
    - computes `payment = owed.min(money_system.public_fiat(debt.borrower))`;
    - stages `debit_fiat_for_repayment()`;
    - calls `absorb_issuer_payment()`;
    - calls `Issuer::retire_credit_principal()`;
    - commits only after all staged mutations succeed;
    - calls `finish_settlement()`.
  - It does not currently take a tender and does not emit an issuer repayment
    audit row.

- `praxsim-core/src/ledger.rs`
  - `debit_fiat_for_repayment()` is the correct debit helper for issuer credit.
  - `absorb_issuer_payment()` can absorb fiat and specie in general ledger terms,
    but M16 must call it only with fiat-only compositions for fiat-credit debt.
  - `debit_for_repayment()` and the media-gated bank repayment helpers are not
    appropriate here because they can draw specie or demand claims.

- `praxsim-core/src/issuer.rs`
  - `Issuer::retire_credit_principal(amount)` reduces
    `fiat_credit_outstanding` and increments `fiat_retired`.
  - `Issuer::record_fiat_retirement(amount)` records returned fiat beyond
    credit principal, such as interest, without reducing credit outstanding.
  - M16 should not change issuer accounting semantics.

- `praxsim-core/src/money.rs`
  - `PublicSpotTender`, `PublicDebtTender`, and `BankRepaymentTender` exist.
  - M16 needs a separate `IssuerRepaymentTender` enum. Do not reuse
    `PublicDebtTender` or `BankRepaymentTender`; issuer repayment has different
    balance-sheet effects and stricter media semantics.

- `praxsim-core/src/record.rs` and `report.rs`
  - `DebtPaymentAuditRecord` is for public agent-to-agent commodity debts.
  - `BankRepaymentAuditRecord` is for bank loan repayment and carries a bank id
    plus `credit_retired`.
  - Issuer repayment needs a separate audit record because the receiver is an
    issuer, not a public agent or bank, and because the proof must expose fiat
    retired versus credit principal retired.

- `praxsim-core/src/scenario.rs`
  - `emerged_gold_fiat_credit_expansion()` is the right base.
  - The current loan tape starts with real issuer fiat-credit debts:

    ```text
    debt 1:  tick 0, borrower 200, issuer 1, FiatCredit(1)
    debt 2:  tick 0, borrower 202, issuer 1, FiatCredit(1)
    debt 3:  tick 0, borrower 204, issuer 1, FiatCredit(1)
    debt 6:  tick 1, borrower 206, issuer 1, FiatCredit(1)
    debt 7:  tick 1, borrower 208, issuer 1, FiatCredit(1)
    debt 8:  tick 1, borrower 210, issuer 1, FiatCredit(1)
    debt 10: tick 2, borrower 212, issuer 1, FiatCredit(1)
    debt 11: tick 2, borrower 214, issuer 1, FiatCredit(1)
    ```

  - Borrower 212 holds one public fiat unit through tick 13 in the current base
    run, and debt 10 is not naturally due until tick 15. M16 should accelerate
    debt 10 to tick 13 with the existing `SetDebtDueTick` event.
  - Do not seed a fake issuer debt.

- `praxsim-core/src/society.rs`
  - M3 debt settlement happens immediately after events and before production,
    spot exchange, project planning, labor, and new loan orders.
  - This ordering is correct: the M16 tender event and due-date event apply at
    tick 13, then debt 10 settles or defaults before borrower 212 can spend the
    same fiat in later tick phases.

- `praxsim-core/src/shadow.rs`
  - The credit-disabled shadow should preserve policy and debt-term events.
  - Because shadow disables issuer credit, debt 10 is absent or not
    `FiatCredit(1)`, so the proof repayment cannot occur there.

## Milestone Boundary

M16 includes:

- a new explicit issuer fiat-credit repayment tender enum;
- a narrow policy event to set issuer repayment tender;
- threading that policy into `settle_fiat_debt_m3()`;
- a new issuer repayment audit tape;
- two built-in M3 scenarios:
  - `emerged-gold-issuer-repayment-fiat-refusal-control`;
  - `emerged-gold-issuer-repayment-fiat-tender`;
- tests proving the scenarios use existing debt 10 only;
- tests proving fiat refusal defaults without retiring fiat credit;
- tests proving fiat tender retires returned fiat and issuer credit principal;
- README, `plan.md`, CLI help, scenario list, M3 matrix, and invariant updates.

M16 excludes:

- no changes to `PublicSpotTender`;
- no changes to `PublicDebtTender`;
- no changes to `BankRepaymentTender`;
- no public commodity-debt behavior changes;
- no bank-loan repayment behavior changes;
- no specie repayment of fiat-credit principal;
- no demand-claim repayment of fiat-credit principal;
- no fiscal printing in the new scenarios;
- no tax receivability;
- no labor-wage tender;
- no redemption behavior change;
- no bank closure, bank holiday, capital control, or depositor panic;
- no combined bank+fiat crisis;
- no changes to M8/M11/M12/M13/M14/M15 built-in scenario behavior.

The exclusion of specie is not optional. M16 must preserve the `concerns2.md`
resolution: `credit_retired` is an honest money-stock contraction metric. It
can move only when fiat actually leaves circulation and returns to the issuer.

## Domain Semantics

### New Issuer Repayment Tender

Add a new enum in `money.rs`:

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IssuerRepaymentTender {
    #[default]
    FiatOnly,
    FiatRefused,
}
```

Accepted credit-retiring media:

```text
FiatOnly    -> public fiat only
FiatRefused -> no media accepted for fiat-credit principal
```

Formatter:

```rust
issuer_repayment_tender_name(IssuerRepaymentTender::FiatOnly)    -> "fiat-only"
issuer_repayment_tender_name(IssuerRepaymentTender::FiatRefused) -> "fiat-refused"
```

`FiatOnly` is the default and must preserve current issuer repayment behavior
exactly.

Do not use `AcceptedMedia` as a general-purpose debit gate for issuer
repayment. It is fine to add an internal helper such as
`IssuerRepaymentTender::accepts_fiat() -> bool`, but the settlement code must
remain fiat-only. A future milestone can model tax receivability or specie
settlement if desired; M16 must not smuggle that in.

### Issuer Repayment Effects

When a borrower repays issuer 1 with one public fiat unit:

```text
borrower public_fiat -= 1
base.issuer_fiat_unissued += 1
issuer.fiat_credit_outstanding -= 1, up to remaining principal
issuer.fiat_retired += 1
public_fiat -= 1
TMS -= 1
credit_retired += 1
debt state settled if fully paid
```

The returned fiat is destroyed/retired into issuer accounting. There is no
receiving public agent and no bank balance-sheet mutation.

When the same debt is due under `FiatRefused`:

```text
paid = 0
debt state defaulted
borrower's public fiat remains available
public_fiat unchanged
TMS unchanged
issuer.fiat_credit_outstanding unchanged
issuer.fiat_retired unchanged
credit_retired = 0
```

When the borrower has only specie:

```text
paid = 0
debt state defaulted
borrower's public specie remains available
base.issuer_gold_vault unchanged
public_fiat unchanged
issuer.fiat_credit_outstanding unchanged
credit_retired = 0
```

This last rule already exists in current unit tests and must keep passing.

### Partial Fiat Repayment

Partial fiat repayment stays valid:

```text
owed = 2
principal_left = 2
borrower public_fiat = 1
tender = FiatOnly

paid = 1
remaining = 1
credit_retired = 1
state = defaulted
issuer.fiat_credit_outstanding -= 1
unreturned fiat overhang remains in circulation
```

This is not a bug. It is the explicit M3 rule: only returned fiat retires issuer
credit.

### Debt-Term Event Reuse

Reuse the M15 event:

```rust
SetDebtDueTick {
    debt: DebtId,
    due_tick: Tick,
}
```

M16 does not need a new debt-term event. The existing event must continue to:

- find an existing debt by id;
- set only `debt.due_tick`;
- ignore unknown debt ids without panic;
- not mutate borrower, lender, principal, due, paid, state, purpose, funding,
  money ledgers, bank balance sheets, issuer balance sheets, loan trades, or
  audit tapes.

## Ledger and Settlement Changes

Thread `IssuerRepaymentTender` into `settle_due_debts_m3()`:

```rust
pub struct DebtSettlementM3Context<'a> {
    ...
    pub public_debt_tender: PublicDebtTender,
    pub bank_repayment_tender: BankRepaymentTender,
    pub issuer_repayment_tender: IssuerRepaymentTender,
    pub debt_payment_audit: &'a mut Vec<DebtPaymentAuditRecord>,
    pub bank_repayment_audit: &'a mut Vec<BankRepaymentAuditRecord>,
    pub issuer_repayment_audit: &'a mut Vec<IssuerRepaymentAuditRecord>,
}
```

`settle_commodity_debt_m3()` continues to use `PublicDebtTender`.

`settle_bank_debt_m3()` continues to use `BankRepaymentTender`.

`settle_fiat_debt_m3()` uses `IssuerRepaymentTender`.

Implementation requirements for `settle_fiat_debt_m3()`:

- keep the lender check: nonmatching `CreditLender::Issuer(issuer_id)` defaults;
- compute `payment = owed.min(public_fiat)` only when tender is `FiatOnly`;
- compute `payment = Gold::ZERO` when tender is `FiatRefused`;
- keep the staged commit structure:
  - clone `MoneySystem`;
  - clone issuers;
  - find the issuer;
  - debit fiat only with `debit_fiat_for_repayment()`;
  - absorb issuer payment;
  - retire issuer credit principal;
  - record returned fiat beyond principal, if any;
  - commit staged money and issuers;
- never call:
  - `debit_for_repayment()`;
  - `debit_for_repayment_with_claim_limits()`;
  - `debit_for_repayment_with_media_and_claim_limits()`;
  - `transfer_spendable_with_media()`;
  - any bank absorption path;
- never debit public specie or demand claims for `CreditSource::FiatCredit`;
- preserve existing unit tests:
  - `fiat_credit_repayment_retires_created_principal_in_ledger`;
  - `fiat_credit_repayment_with_only_specie_defaults`;
  - `fiat_credit_partial_fiat_repayment_retires_only_returned_fiat`;
  - `fiat_credit_missing_issuer_defaults_without_panic`.

## New Issuer Repayment Audit Tape

Add a new record type:

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssuerRepaymentAuditRecord {
    pub tick: u64,
    pub debt: u64,
    pub borrower: AgentId,
    pub issuer: IssuerId,
    pub owed: Gold,
    pub paid: Gold,
    pub remaining: Gold,
    pub public_fiat: Gold,
    pub public_specie: Gold,
    pub credit_retired: Gold,
    pub tender: IssuerRepaymentTender,
    pub state: DebtPaymentState,
}
```

Add:

```rust
pub fn render_issuer_repayment_tape(records: &[IssuerRepaymentAuditRecord]) -> String
```

CSV header:

```text
tick,debt,borrower,issuer,owed,paid,remaining,public_fiat,public_specie,credit_retired,tender,state
```

Add a CLI flag:

```text
--issuer-repayment-tape
```

This tape is M3-only and mutually exclusive with all other tape flags. Do not
change the existing `--debt-payment-tape` or `--bank-repayment-tape` headers or
behavior.

Audit-row rules:

- emit rows for due fiat-credit debts only;
- emit settled and defaulted rows;
- `paid` must equal committed returned fiat;
- `public_fiat` must equal committed returned fiat;
- `public_specie` must always be zero in M16 issuer repayment rows;
- `credit_retired` is the amount returned from `Issuer::retire_credit_principal()`;
- if validation fails, issuer is missing, funds are insufficient, or tender
  refuses fiat, paid/public_fiat/public_specie/credit_retired must show only what
  actually committed, usually zero.

## New Event

Add:

```rust
SetIssuerRepaymentTender(IssuerRepaymentTender)
```

When applied:

- set `Society::issuer_repayment_tender`;
- do not cancel public spot quotes;
- do not cancel loan orders;
- do not mutate money ledgers, bank balance sheets, issuer balance sheets, debts,
  project state, or audit tapes.

M0 `sim.rs` should ignore it like the other M3-only monetary events.

The credit-disabled shadow should preserve it. The shadow disables issuer
credit, but preserving the policy event proves the counterfactual differs only
by credit origination, not by repayment law.

## New Built-In Scenarios

Add:

```text
emerged-gold-issuer-repayment-fiat-refusal-control
emerged-gold-issuer-repayment-fiat-tender
```

Both should be built from `emerged_gold_fiat_credit_expansion()`.

Then modify the cloned scenario:

1. Preserve the base fiat-credit event order:

   ```text
   tick 0: SetRegime(Fiat)
   tick 0: SetIssuerPolicy(issuer 1, credit enabled, fiscal disabled)
   tick 4: StopIssuerCredit(issuer 1)
   ```

2. Append an issuer repayment tender event at tick 13:

   ```text
   SetIssuerRepaymentTender(<scenario policy>)
   ```

3. Append a debt due-date event at tick 13:

   ```text
   SetDebtDueTick {
       debt: DebtId(10),
       due_tick: Tick(13),
   }
   ```

Debt 10 is selected because the base loan tape creates it as a real
`FiatCredit(1)` debt for borrower `AgentId(212)`, and agent 212 holds one public
fiat unit before tick-13 debt settlement. Do not use debt 1, 2, or 3: those
borrowers have already spent their fiat by tick 13, so they are useful overhang
controls but not a clean tender proof.

Policies:

```text
refusal-control -> IssuerRepaymentTender::FiatRefused
fiat-tender     -> IssuerRepaymentTender::FiatOnly
```

Expected proof rows:

```text
FiatRefused:
  tick 13, debt 10, borrower 212, issuer 1
  owed 1, paid 0, remaining 1
  public_fiat 0, public_specie 0
  credit_retired 0
  tender fiat-refused
  state defaulted

FiatOnly:
  tick 13, debt 10, borrower 212, issuer 1
  owed 1, paid 1, remaining 0
  public_fiat 1, public_specie 0
  credit_retired 1
  tender fiat-only
  state settled
```

Do not add stock fixtures. Do not mutate agent value scales. Do not add a
`FiatPrint` event. Do not seed issuer debts. The proof occurs in debt settlement
before the tick's spot, project, labor, and loan phases.

## Implementation Tasks

1. Add `IssuerRepaymentTender` to `money.rs`.
2. Add `issuer_repayment_tender_name()`.
3. Add unit tests proving:
   - `FiatOnly` formats as `fiat-only`;
   - `FiatRefused` formats as `fiat-refused`;
   - `FiatOnly` is the default.
4. Add `Society::issuer_repayment_tender`, defaulting to `FiatOnly`.
5. Add `Society::issuer_repayment_audit: Vec<IssuerRepaymentAuditRecord>`.
6. Add `EventKind::SetIssuerRepaymentTender(IssuerRepaymentTender)`.
7. Apply the event in `Society::apply_event_kind()`.
8. Ignore the event in M0 `sim.rs`.
9. Preserve the event in `shadow.rs`.
10. Extend `DebtSettlementM3Context` with:
    - `issuer_repayment_tender`;
    - `issuer_repayment_audit`.
11. Pass the policy and audit buffer from `Society::run_m3_tick()`.
12. Update test helpers that construct `DebtSettlementM3Context`.
13. Update `settle_due_debts_m3()` to pass issuer tender/audit to
    `settle_fiat_debt_m3()`.
14. Update `settle_fiat_debt_m3()` to use the selected policy.
15. Emit `IssuerRepaymentAuditRecord` rows.
16. Add `render_issuer_repayment_tape()`.
17. Add `--issuer-repayment-tape` to the CLI:
    - parser;
    - one-tape exclusion;
    - M3-only validation;
    - run rendering;
    - help text;
    - CLI tests.
18. Add both new scenarios and constructors.
19. Add both new scenarios to:
    - `ScenarioName`;
    - `BUILTIN_SCENARIOS`;
    - `ScenarioName::kind()`;
    - regime/issuer/project-line helpers;
    - `builtin_market_scenario()`;
    - CLI scenario/help tests.
20. Add both new scenarios to M3 matrices:
    - append to `M3_SCENARIOS`;
    - expected regime helper: `Fiat` for all ticks, same as
      `emerged-gold-fiat-credit-expansion`.
21. Update `README.md`.
22. Update `plan.md`:
    - add Phase 2K for M16 and mark it `IMPLEMENTED` when complete;
    - remove issuer fiat-credit repayment tender from "possible later phases";
    - leave labor-wage tender, tax receivability, endogenous bank closure/panic,
      combined bank+fiat crisis, runtime V2-to-M3 bridge, and
      population/export-serde in later phases.
23. Preserve the M3 golden hash for pre-M16 scenarios. If the global golden hash
    includes all M3 scenarios and therefore changes only because two scenarios
    were appended, update the expected hash with an explicit comment that old
    scenario prefixes are covered by M16 prefix tests.

## Acceptance Tests

Add `praxsim-core/tests/m16_issuer_repayment_tender.rs`.

Required tests:

1. `m16_scenarios_preserve_m6_bridge_prefix`
   - both scenarios start with the exact `emerged_gold_bridge_agents()` prefix;
   - bridge public specie remains `Gold(16)`;
   - bridge agents have zero `stock[GOLD]`;
   - no new bridge fixture agents are added;
   - the full agent seed rows match `emerged-gold-fiat-credit-expansion`.

2. `m16_scenarios_match_fiat_credit_prefix_until_tick_13`
   - compare both scenarios with `emerged-gold-fiat-credit-expansion`;
   - M3 records match through ticks `< 13`;
   - issuer repayment audit prefixes match through ticks `< 13`;
   - loan tapes match through ticks `< 13`;
   - no fiscal fiat appears in any record.

3. `m16_accelerates_existing_issuer_debt_only`
   - base loan tape contains debt 10:

     ```text
     debt 10, lender Issuer(1), borrower 212, present 1, future_due 1,
     funding FiatCredit(1), purpose ProjectFunding(...)
     ```

   - both M16 scenarios contain:

     ```rust
     SetDebtDueTick {
         debt: DebtId(10),
         due_tick: Tick(13),
     }
     ```

   - no `SeedCommodityDebt`, `FiatPrint`, fake issuer-debt seed, or stock seed is
     added;
   - the event mutates only `due_tick` for debt 10.

4. `borrower_212_holds_fiat_before_m16_repayment`
   - in the base `emerged-gold-fiat-credit-expansion` run, agent 212 has one
     public fiat unit at tick 12 and tick 13 when debt 10 is not accelerated;
   - agent 212 has no public specie at the proof point;
   - debt 10 is still open before the M16 tick-13 proof settlement.

5. `issuer_repayment_refusal_defaults_without_retiring_fiat`
   - issuer-repayment tape has proof row:

     ```text
     tick 13, debt 10, borrower 212, issuer 1
     ```

   - row tender is `IssuerRepaymentTender::FiatRefused`;
   - row state is `Defaulted`;
   - row paid is `Gold(0)`;
   - row public_fiat is `Gold(0)`;
   - row public_specie is `Gold(0)`;
   - row credit_retired is `Gold(0)`;
   - borrower 212 still holds `Gold(1)` public fiat after settlement;
   - issuer 1 `fiat_credit_outstanding` is exactly one higher than in the
     fiat-tender scenario at the same tick, after accounting for the proof debt.

6. `issuer_repayment_fiat_tender_retires_returned_fiat`
   - issuer-repayment tape proof row:

     ```text
     tick 13, debt 10, borrower 212, issuer 1
     ```

   - row tender is `IssuerRepaymentTender::FiatOnly`;
   - row state is `Settled`;
   - row paid is `Gold(1)`;
   - row public_fiat is `Gold(1)`;
   - row public_specie is `Gold(0)`;
   - row credit_retired is `Gold(1)`;
   - borrower 212 public fiat falls to `Gold(0)`;
   - issuer 1 `fiat_credit_outstanding` falls by one;
   - issuer 1 `fiat_retired` rises by one;
   - aggregate public fiat and TMS are exactly one lower than refusal control;
   - commodity gold/public specie is unchanged relative to refusal control.

7. `issuer_repayment_tender_is_independent_from_public_debt_and_bank_repayment_tenders`
   - set `PublicDebtTender::SpecieOnly`,
     `BankRepaymentTender::BankClaimsAndSpecie`, and
     `IssuerRepaymentTender::FiatOnly` in a unit/integration settlement;
   - fiat-credit debt repays with public fiat;
   - comparable public commodity debt still refuses fiat under
     `PublicDebtTender::SpecieOnly`;
   - comparable bank debt behavior follows `BankRepaymentTender`, not issuer
     tender.

8. `issuer_repayment_never_debits_specie_or_claims`
   - unit-level settlement cases:
     - borrower has only public specie -> default, specie untouched,
       `issuer_gold_vault == Gold(0)`;
     - borrower has only a bank demand claim -> default, claim untouched;
     - borrower has fiat plus specie -> only fiat is debited; specie untouched;
     - borrower has fiat plus demand claim -> only fiat is debited; claim
       untouched.

9. `issuer_repayment_partial_fiat_retirement_is_audited`
   - construct a fiat-credit debt with `due = Gold(2)`, `principal = Gold(2)`,
     and borrower public fiat `Gold(1)`;
   - under `FiatOnly`, proof row records `paid = Gold(1)`,
     `remaining = Gold(1)`, `credit_retired = Gold(1)`, and `state =
     Defaulted`;
   - `public_fiat` falls by one; `fiat_credit_outstanding` falls by one; the
     unpaid principal remains outstanding.

10. `m16_shadow_preserves_policy_but_has_no_issuer_debt_to_repay`
    - credit-disabled shadow preserves `SetIssuerRepaymentTender` and
      `SetDebtDueTick`;
    - shadow disables issuer credit, so debt 10 is absent or never
      `FiatCredit(1)`;
    - issuer-repayment audit has no proof row;
    - fiat repayment volume is zero.

11. Existing tests continue passing:
    - all M8 fiat-credit tests;
    - all concerns2 issuer repayment locking tests in `timemarket.rs`;
    - all M11/M12/M13/M14/M15 tender tests;
    - `cargo test -p praxsim-core golden_m3_series_is_stable`;
    - `cargo test`.

Manual tape checks:

```bash
cargo run -q -p praxsim -- run emerged-gold-issuer-repayment-fiat-refusal-control --issuer-repayment-tape
cargo run -q -p praxsim -- run emerged-gold-issuer-repayment-fiat-tender --issuer-repayment-tape
cargo run -q -p praxsim -- run emerged-gold-issuer-repayment-fiat-tender --money-tape
cargo run -q -p praxsim -- run emerged-gold-issuer-repayment-fiat-tender --loan-tape
```

Expected proof row in the fiat-tender issuer repayment tape:

```text
13,10,212,1,1,1,0,1,0,1,fiat-only,settled
```

Expected proof row in the refusal-control issuer repayment tape:

```text
13,10,212,1,1,0,1,0,0,0,fiat-refused,defaulted
```

## Documentation Updates

README:

- add an M16 milestone bullet;
- add two scenario-table rows;
- add a subsection:

  ```text
  ### Emerged-gold issuer fiat-credit repayment tender
  ```

- explain that the scenarios use existing debt 10 from the fiat-credit ladder;
- explain that fiat tender retires returned fiat and issuer credit principal;
- explain that refusal leaves the fiat overhang in circulation;
- explicitly state that specie is not accepted for fiat-credit repayment in M16.

`plan.md`:

- add Phase 2K:

  ```text
  Phase 2K (M16) — issuer fiat-credit repayment tender — IMPLEMENTED (...)
  ```

- keep later phases for:
  - labor-wage tender;
  - tax receivability;
  - endogenous bank closure/panic;
  - combined bank+fiat crisis;
  - runtime V2-to-M3 bridge;
  - population scaling/export-serde.

CLI help:

- add examples for the two new scenarios using `--issuer-repayment-tape`;
- no changes to `--debt-payment-tape` or `--bank-repayment-tape`.

## Handoff Notes

- Do not use `PublicDebtTender` for issuer repayment.
- Do not use `BankRepaymentTender` for issuer repayment.
- Do not seed a new issuer loan. Use existing fiat-credit debt 10 and make it
  due at tick 13.
- Do not mutate agent scales or add fixture stock.
- Do not add a fiscal `FiatPrint`.
- Do not debit specie or demand claims for fiat-credit repayment.
- Do not move issuer gold vault in M16 issuer repayment.
- Do not retire issuer credit unless fiat is actually returned.
- Keep `FiatOnly` behavior byte-compatible with current issuer repayment tests.
- Preserve existing public debt-payment and bank-repayment tape behavior and
  headers.
- Preserve the M3 golden behavior for all pre-M16 scenarios.
