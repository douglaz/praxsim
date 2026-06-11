# Implementation Spec 17: M15 Bank-Loan Repayment Tender After Suspended Redemption

## Purpose

M11 through M14 made legal-tender behavior explicit for public exchange
surfaces:

- M11: public spot exchange with fiat;
- M12: public agent-to-agent commodity-debt discharge with fiat;
- M13: public commodity-debt discharge with unredeemable bank claims;
- M14: public spot exchange with unredeemable bank claims.

Those milestones deliberately excluded bank-loan repayment. That exclusion
matters because a repayment to a bank is not a public transfer. A bank payment
can retire demand claims, reduce fiduciary credit, reduce loans outstanding, and
change reserves. The current code already has a separate bank-debt settlement
branch, but the accepted media are implicit: bank repayments use
`spendable_total_with_claim_limits()`, which currently draws public fiat first,
then acceptable bank claims, then public specie.

M15 makes that institutional repayment surface explicit:

1. `emerged-gold-bank-loan-repayment-refusal-control`
2. `emerged-gold-bank-loan-repayment-claim-tender`

Both start from the M10 suspended-redemption base. At tick 4:

- the bank enters suspended convertibility;
- bank credit is stopped;
- all four demand-claim holders request redemption;
- every redemption request is refused;
- agent 124 holds one unredeemable demand claim on bank 1 and no public specie
  or fiat;
- agent 124 has a real bank-fiduciary debt to bank 1 from the base credit
  ladder.

The scenarios then make that existing bank debt due immediately at tick 4. Under
`SpecieOnly`, agent 124 cannot repay the bank with the refused demand claim, so
the bank debt defaults. Under `BankClaimsAndSpecie`, bank 1 accepts its own
unredeemable claim back in repayment. The claim is retired, one unit of bank
loan principal is retired, bank reserves do not move, and aggregate demand
claims and TMS fall by one.

This is bank-loan repayment tender. It is not public commodity-debt discharge,
spot exchange, issuer-loan repayment, labor-wage tender, tax receivability,
redemption, bank closure, depositor panic, or a combined bank+fiat crisis.

## Review Addenda (patched before implementation, 2026-06-10)

These refine the spec after a code review; they OVERRIDE anything below that conflicts.

1. **Single rb-lite phase.** Larger than the M13/M14 mirrors (it touches the bank-debt
   settlement path), but seamed by the `ParAll` default. Verified: `settle_bank_debt_m3`
   uses `bank_payment_claim_limits` + `spendable_total_with_claim_limits` +
   `repayment_composition_with_claim_limits` + `debit_for_repayment_with_claim_limits` +
   `apply_bank_debt_payment` + `finish_settlement`, and does NOT currently take a tender;
   `DebtSettlementM3Context` already has `public_debt_tender` + `debt_payment_audit` to
   extend; `debit_plan_with_media` (ledger.rs:987) and `debit_plan_with_claim_limits`
   (1034) both exist — combine them into a media+claim-limit path.
2. **THE regression risk: `BankRepaymentTender::ParAll` must be byte-identical to today.**
   `*_with_media_and_claim_limits(ParAll.accepted_media(), limits)` must equal
   `*_with_claim_limits(limits)`. The existing bank-repayment tests
   (`fiduciary_retires_on_repayment`, `bank_debt_can_be_paid_with_another_bank_claim`,
   `bank_debt_can_be_paid_with_specie_without_destroying_claims`), the `fractional-reserve`
   scenario (which repays BankFiduciary debts through this path), and the M3 golden
   (`0x27c2_820c_7db0_795a`) MUST stay green. If anything moves, the ParAll path leaked.
3. **Bank repayment is credit CONTRACTION, not a public transfer.** Keep the existing
   `debit_for_repayment_*` + `apply_bank_debt_payment` structure (it absorbs the claim
   into the bank, retiring fiduciary/loans/deposits) — just add the media gate to the
   debit helper. `BankClaimsAndSpecie` filters fiat out but STILL applies
   `bank_payment_claim_limits` to claim debits. Never call
   `transfer_spendable_with_media` here; there is no receiving public agent. Under
   `BankClaimsAndSpecie`, agent 124's own claim on bank 1 is RETIRED: aggregate demand
   claims −1, fiduciary −1, loans_outstanding −1, demand_deposits −1, TMS −1, bank
   reserves and public specie UNCHANGED.
4. **Accelerate the EXISTING debt 4 — do not seed.** Verified base loan tape: debt 4 =
   `BankFiduciary(1)`, borrower 124, present 1, future_due 1 (owed 1). Agent 124 holds
   exactly 1 demand claim at tick 4 (a refused suspended-redemption holder). The two
   scenarios add only `SetBankRepaymentTender(<policy>)` + `SetDebtDueTick { DebtId(4),
   Tick(4) }` at tick 4 — NO `SeedCommodityDebt`/`SeedStock`, NO scale/stock mutation,
   NO spot-book reset. `SpecieOnly` → paid 0, credit_retired 0, Defaulted;
   `BankClaimsAndSpecie` → paid 1 claim, credit_retired 1, Settled. Identify the proof
   row by `(tick 4, debt 4, borrower 124, bank 1)`.
5. **Separate everything from public debt:** new `BankRepaymentTender` enum (NOT
   `PublicDebtTender`), new `BankRepaymentAuditRecord` (carries `credit_retired`) + a
   NEW `--bank-repayment-tape` (M3-only, one-tape exclusion; do not touch
   `--debt-payment-tape`), new `SetBankRepaymentTender` + `SetDebtDueTick` events
   (M0-ignored like SeedCommodityDebt), `DebtSettlementM3Context` += `bank_repayment_tender`
   + `bank_repayment_audit`. `M3_SCENARIOS` is a `&[ScenarioName]` slice — append the two
   names; add the `SuspendedConvertibility for tick >= 4` regime arms.

## Current Code Review

The current code is post-M14.

- `praxsim-core/src/money.rs`
  - `PublicSpotTender` and `PublicDebtTender` both have
    `BankClaimsAndSpecie`.
  - There is no bank-loan repayment tender enum.
  - The new policy must be separate from `PublicDebtTender`; public
    agent-to-agent debt and bank repayment have different balance-sheet
    effects.

- `praxsim-core/src/timemarket.rs`
  - `settle_due_debts_m3()` routes by `DebtContract::funding`.
  - `CreditSource::Commodity` calls `settle_commodity_debt_m3()` and records
    `DebtPaymentAuditRecord`.
  - `CreditSource::BankFiduciary(bank_id)` calls `settle_bank_debt_m3()`.
  - `CreditSource::FiatCredit(issuer_id)` calls `settle_fiat_debt_m3()`.
  - `settle_bank_debt_m3()` currently ignores `PublicDebtTender`.
  - Bank repayment currently uses:

    ```text
    spendable_total_with_claim_limits()
    repayment_composition_with_claim_limits()
    debit_for_repayment_with_claim_limits()
    ```

    Those helpers effectively accept public fiat, then bank claims permitted by
    clearing limits, then public specie.

- `praxsim-core/src/ledger.rs`
  - `debit_plan_with_claim_limits()` currently orders repayment media as:

    ```text
    public fiat -> limited demand claims -> public specie
    ```

  - This is the legacy bank-repayment behavior and must remain the default.
  - M15 needs a media-gated version of this path so bank repayment can refuse
    claims while still accepting specie.
  - The existing `AcceptedMedia` type is the right shape for the gate.

- `praxsim-core/src/scenario.rs`
  - `emerged_gold_suspended_redemption()` is the correct base.
  - The base loan tape currently contains real bank-fiduciary debts:

    ```text
    debt 1: borrower 120, bank 1, due later
    debt 3: borrower 122, bank 1, due later
    debt 4: borrower 124, bank 1, due later
    debt 5: borrower 124, bank 1, due later
    ```

  - Agent 124 holds one demand claim at tick 3 and is one of the refused
    redemption claim holders at tick 4.
  - Therefore M15 should not seed a fake bank debt. It should accelerate an
    existing real bank debt, preferably debt 4, to tick 4.

- `praxsim-core/src/record.rs` and `report.rs`
  - `DebtPaymentAuditRecord` is shaped for public agent-to-agent debt:
    `from: AgentId`, `to: AgentId`, and `tender: PublicDebtTender`.
  - Bank repayment needs a separate audit record because the receiver is a bank
    and `credit_retired` is part of the proof.

- `praxsim-core/src/society.rs`
  - M3 debt settlement happens immediately after tick events and before direct
    production, spot exchange, project planning, labor, and new loan orders.
  - This is the correct ordering: the accelerated bank debt is due after
    redemption is refused and before agent 124 can spend the same claim in later
    tick phases.

- `praxsim-core/src/shadow.rs`
  - The credit-disabled shadow should preserve policy and debt-term events.
  - Because shadow bank credit creates no demand claims and no bank debt 4, the
    proof repayment cannot occur there.

## Milestone Boundary

M15 includes:

- a new explicit bank-loan repayment tender enum;
- media-gated bank-debt settlement;
- a narrow event to accelerate an existing debt's due tick;
- a new bank-repayment audit tape;
- two built-in M3 scenarios:
  - `emerged-gold-bank-loan-repayment-refusal-control`;
  - `emerged-gold-bank-loan-repayment-claim-tender`;
- tests proving redemption is refused before repayment;
- tests proving the refusal control defaults without spending the claim;
- tests proving the claim-tender scenario retires the claim and bank principal;
- README, `plan.md`, CLI help, scenario list, M3 matrix, and invariant updates.

M15 excludes:

- no changes to `PublicSpotTender`;
- no changes to `PublicDebtTender`;
- no public commodity-debt behavior changes;
- no issuer fiat-credit repayment tender;
- no labor-wage tender;
- no tax receivability;
- no redemption behavior change;
- no bank closure, bank holiday, or depositor panic;
- no fiat printing in the new scenarios;
- no combined bank+fiat crisis scenario;
- no changes to M10/M11/M12/M13/M14 built-in scenario behavior.

Issuer repayment remains separate because fiat-credit repayment has different
semantics: returned fiat retires fiat credit, while specie repayment currently
does not retire fiat principal and defaults. Do not fold issuer repayment into
M15.

## Domain Semantics

### New Bank Repayment Tender

Add a new enum in `money.rs`:

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BankRepaymentTender {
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
bank_repayment_tender_name(BankRepaymentTender::ParAll)              -> "par-all"
bank_repayment_tender_name(BankRepaymentTender::SpecieOnly)          -> "specie-only"
bank_repayment_tender_name(BankRepaymentTender::FiatAndSpecie)       -> "fiat-and-specie"
bank_repayment_tender_name(BankRepaymentTender::BankClaimsAndSpecie) -> "bank-claims-and-specie"
```

The default `ParAll` must preserve existing bank-repayment behavior exactly.
That means existing tests such as `fiduciary_retires_on_repayment`,
`bank_debt_can_be_paid_with_another_bank_claim`, and
`bank_debt_can_be_paid_with_specie_without_destroying_claims` must keep passing
without manually setting a policy.

Do not reuse `PublicDebtTender`. Public debt tender says what an ordinary public
creditor must accept. Bank repayment tender says what a bank accepts back against
its own loan asset.

### Bank Claim Limits Still Apply

`BankRepaymentTender::BankClaimsAndSpecie` accepts demand claims as a media
class, but settlement must still apply `bank_payment_claim_limits()`.

Rules:

- own-bank claims may be accepted up to that bank's demand deposits;
- foreign-bank claims may be accepted only up to the issuing bank's backed,
  clearable amount;
- unbacked foreign claims must not mint lender-bank reserves;
- public fiat is not accepted under `BankClaimsAndSpecie`;
- public specie remains accepted under `BankClaimsAndSpecie`.

### Bank Repayment Effects

When a borrower repays bank 1 with one claim on bank 1:

```text
borrower demand claim on bank 1 -= 1
bank 1 demand_deposits -= 1
bank 1 loans_outstanding -= 1
bank 1 fiduciary_issued -= 1, to the extent principal was fiduciary
aggregate demand claims -= 1
aggregate fiduciary -= 1
bank reserves unchanged
public specie unchanged
public fiat unchanged
TMS -= 1
debt state settled
```

This is credit contraction, not a public transfer. There is no receiving public
agent. Do not call public `transfer_spendable_with_media()`.

When the same debt is due under `SpecieOnly` and the borrower has no public
specie:

```text
paid = 0
debt state defaulted
borrower's demand claim remains available
aggregate demand claims unchanged
bank reserves unchanged
loans_outstanding unchanged
credit_retired = 0
```

### Debit Order

Keep the legacy debit order for `ParAll`:

```text
public fiat -> limited demand claims -> public specie
```

For `BankClaimsAndSpecie`, fiat is filtered out, so the effective order is:

```text
limited demand claims -> public specie
```

For `SpecieOnly`, only public specie is counted and debited.

For `FiatAndSpecie`, demand claims are filtered out.

### New Debt-Term Event

Add a narrow event:

```rust
SetDebtDueTick {
    debt: DebtId,
    due_tick: Tick,
}
```

When applied:

- find an existing debt by id;
- set only `debt.due_tick`;
- do not change borrower, lender, principal, due, paid, state, purpose, or
  funding;
- ignore unknown debt ids without panic;
- do not mutate money ledgers, bank balance sheets, issuer balance sheets,
  loan trades, or audit tapes.

This event exists to make an already-created bank debt due at the proof tick.
It must not create a new debt or money claim. M0 `sim.rs` should ignore it like
other M3-only events.

## Ledger and Settlement Changes

Add media-gated claim-limit helpers to `MoneySystem` or refactor the existing
claim-limit helpers to take `AcceptedMedia`:

```rust
pub fn spendable_total_with_media_and_claim_limits(
    &self,
    agent: AgentId,
    accepted: AcceptedMedia,
    claim_limits: &[(BankId, Gold)],
) -> Gold

pub fn repayment_composition_with_media_and_claim_limits(
    &self,
    from: AgentId,
    amount: Gold,
    accepted: AcceptedMedia,
    claim_limits: &[(BankId, Gold)],
) -> Result<MoneyComposition, MoneyError>

pub fn debit_for_repayment_with_media_and_claim_limits(
    &mut self,
    from: AgentId,
    amount: Gold,
    accepted: AcceptedMedia,
    claim_limits: &[(BankId, Gold)],
) -> Result<MoneyComposition, MoneyError>
```

Implementation requirements:

- preserve the existing fiat -> claims -> specie order;
- only count/debit fiat if `accepted.fiat`;
- only count/debit demand claims if `accepted.bank_claims`;
- still apply `claim_limits` to every demand-claim debit;
- only count/debit specie if `accepted.specie`;
- keep existing `*_with_claim_limits()` wrappers as `ParAll` compatibility
  shims unless replacing every call is simpler and all tests remain green.

Thread `BankRepaymentTender` into `settle_due_debts_m3()`:

```rust
pub struct DebtSettlementM3Context<'a> {
    ...
    pub public_debt_tender: PublicDebtTender,
    pub bank_repayment_tender: BankRepaymentTender,
    pub debt_payment_audit: &'a mut Vec<DebtPaymentAuditRecord>,
    pub bank_repayment_audit: &'a mut Vec<BankRepaymentAuditRecord>,
}
```

`settle_commodity_debt_m3()` continues to use `PublicDebtTender`.

`settle_bank_debt_m3()` uses `BankRepaymentTender::accepted_media()` and the
media+claim-limit helpers.

`settle_fiat_debt_m3()` is unchanged in M15.

## New Bank Repayment Audit Tape

Add a new record type:

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankRepaymentAuditRecord {
    pub tick: u64,
    pub debt: u64,
    pub borrower: AgentId,
    pub bank: BankId,
    pub owed: Gold,
    pub paid: Gold,
    pub remaining: Gold,
    pub public_fiat: Gold,
    pub demand_claims: Gold,
    pub public_specie: Gold,
    pub credit_retired: Gold,
    pub tender: BankRepaymentTender,
    pub state: DebtPaymentState,
}
```

Add:

```rust
pub fn render_bank_repayment_tape(records: &[BankRepaymentAuditRecord]) -> String
```

CSV header:

```text
tick,debt,borrower,bank,owed,paid,remaining,public_fiat,demand_claims,public_specie,credit_retired,tender,state
```

Add a CLI flag:

```text
--bank-repayment-tape
```

This tape is M3-only and mutually exclusive with all other tape flags. Do not
change the existing `--debt-payment-tape` header or behavior.

Audit-row rules:

- emit rows for due bank-fiduciary debts only;
- emit settled and defaulted rows;
- `paid` must equal the debited composition total;
- `credit_retired` is the amount returned from `apply_bank_debt_payment()`;
- if validation fails or funds are insufficient, paid/composition/credit_retired
  must show only what actually committed, usually zero.

## New Built-In Scenarios

Add:

```text
emerged-gold-bank-loan-repayment-refusal-control
emerged-gold-bank-loan-repayment-claim-tender
```

Both should be built from `emerged_gold_suspended_redemption()`.

Then modify the cloned scenario:

1. Preserve the base tick-4 suspended-redemption event order:

   ```text
   SetRegime(SuspendedConvertibility)
   SetBankConvertibility(bank 1, false)
   StopBankCredit(bank 1)
   RedeemDemandClaims(bank 1, AllClaimHolders)
   ```

2. Append a bank repayment tender event at tick 4:

   ```text
   SetBankRepaymentTender(<scenario policy>)
   ```

3. Append a debt due-date event at tick 4:

   ```text
   SetDebtDueTick {
       debt: DebtId(4),
       due_tick: Tick(4),
   }
   ```

Debt 4 is selected because the base loan tape creates it as a real
`BankFiduciary(1)` debt for borrower `AgentId(124)`, and agent 124 holds one
demand claim immediately before tick-4 debt settlement.

Policies:

```text
refusal-control -> BankRepaymentTender::SpecieOnly
claim-tender    -> BankRepaymentTender::BankClaimsAndSpecie
```

Expected proof rows:

```text
SpecieOnly:
  tick 4, debt 4, borrower 124, bank 1
  owed 1, paid 0, remaining 1
  public_fiat 0, demand_claims 0, public_specie 0
  credit_retired 0
  tender specie-only
  state defaulted

BankClaimsAndSpecie:
  tick 4, debt 4, borrower 124, bank 1
  owed 1, paid 1, remaining 0
  public_fiat 0, demand_claims 1, public_specie 0
  credit_retired 1
  tender bank-claims-and-specie
  state settled
```

Do not add stock fixtures. Do not mutate agent value scales. Do not reset public
spot books. The proof occurs in debt settlement before the tick's spot phase.

## Implementation Tasks

1. Add `BankRepaymentTender` to `money.rs`.
2. Add `BankRepaymentTender::accepted_media()`.
3. Add `bank_repayment_tender_name()`.
4. Add money-unit tests proving:
   - `ParAll` matches legacy fiat+claims+specie;
   - `SpecieOnly` accepts only specie;
   - `BankClaimsAndSpecie` accepts claims+specie and rejects fiat.
5. Add media-gated claim-limit repayment helpers in `ledger.rs`.
6. Keep existing claim-limit helpers as legacy `ParAll` wrappers.
7. Add `Society::bank_repayment_tender`, defaulting to `ParAll`.
8. Add `EventKind::SetBankRepaymentTender(BankRepaymentTender)`.
9. Add `EventKind::SetDebtDueTick { debt, due_tick }`.
10. Apply both events in `Society::apply_event_kind()`.
11. Ignore both events in M0 `sim.rs`.
12. Extend `DebtSettlementM3Context` with:
    - `bank_repayment_tender`;
    - `bank_repayment_audit`.
13. Pass the policy and audit buffer from `Society::run_m3_tick()`.
14. Update `settle_bank_debt_m3()` to use the selected policy.
15. Emit `BankRepaymentAuditRecord` rows.
16. Add `render_bank_repayment_tape()`.
17. Add `--bank-repayment-tape` to the CLI.
18. Add the two M15 scenarios and constructors.
19. Add both new scenarios to:
    - `ScenarioName`;
    - `BUILTIN_SCENARIOS`;
    - `ScenarioName::kind()`;
    - regime/issuer/project-line helpers;
    - `builtin_market_scenario()`;
    - CLI scenario/help tests.
20. Add both new scenarios to M3 matrices:
    - append to `M3_SCENARIOS`;
    - if any tests still assert a fixed M3 scenario count, update `22 -> 24`;
    - expected regime helper: `SuspendedConvertibility` for ticks `>= 4`, same
      as suspended redemption and M13/M14.
21. Update `README.md`.
22. Update `plan.md`:
    - add Phase 2J for M15 and mark it `IMPLEMENTED` when complete;
    - remove bank-loan repayment tender from "possible later phases";
    - leave issuer-loan repayment tender in "possible later phases".
23. Preserve the M3 golden hash:

    ```text
    0x27c2_820c_7db0_795a
    ```

    If it changes, an existing scenario path leaked.

## Acceptance Tests

Add `praxsim-core/tests/m15_bank_repayment_tender.rs`.

Required tests:

1. `m15_scenarios_preserve_m6_bridge_prefix`
   - both scenarios start with the exact `emerged_gold_bridge_agents()` prefix;
   - bridge public specie remains `Gold(16)`;
   - bridge agents have zero `stock[GOLD]`;
   - no new fixture agents are added.

2. `m15_scenarios_match_suspended_redemption_prefix_until_tick_4`
   - compare both scenarios with `emerged-gold-suspended-redemption`;
   - M3 and bank-audit records match through ticks `< 4`;
   - no fiat appears in any record.

3. `m15_accelerates_existing_bank_debt_only`
   - base loan tape contains debt 4:

     ```text
     debt 4, lender Bank(1), borrower 124, present 1, future_due 1,
     funding BankFiduciary(1)
     ```

   - both M15 scenarios contain a `SetDebtDueTick { debt: DebtId(4), due_tick:
     Tick(4) }` event;
   - no `SeedCommodityDebt` or new bank-debt seed event is added;
   - the event mutates only `due_tick` for debt 4.

4. `redemption_is_suspended_before_bank_repayment`
   - redemption tape in both scenarios has requested `Gold(4)`;
   - honored `Gold(0)`;
   - failed `Gold(4)`;
   - every redemption row outcome is `Suspended`;
   - the redemption audit contains the suspended tick-4 row for agent 124;
   - the bank-repayment proof row is also tick 4, relying on M3's existing
     ordering where events, including redemption, run before due-debt
     settlement;
   - bank 1 convertibility is false at tick 4.

5. `bank_repayment_refusal_defaults_without_spending_claim`
   - bank-repayment tape has proof row:

     ```text
     tick 4, debt 4, borrower 124, bank 1
     ```

   - row tender is `BankRepaymentTender::SpecieOnly`;
   - row state is `Defaulted`;
   - row paid is `Gold(0)`;
   - row demand_claims is `Gold(0)`;
   - row public_specie is `Gold(0)`;
   - row public_fiat is `Gold(0)`;
   - row credit_retired is `Gold(0)`.

6. `bank_repayment_claim_tender_retires_unredeemable_claim`
   - bank-repayment tape proof row:

     ```text
     tick 4, debt 4, borrower 124, bank 1
     ```

   - row tender is `BankRepaymentTender::BankClaimsAndSpecie`;
   - row state is `Settled`;
   - row paid is `Gold(1)`;
   - row demand_claims is `Gold(1)`;
   - row public_specie is `Gold(0)`;
   - row public_fiat is `Gold(0)`;
   - row credit_retired is `Gold(1)`.

7. `bank_repayment_claim_tender_contracts_credit_without_reserve_move`
   - compare refusal vs claim-tender final tick or tick 4:
     - claim-tender aggregate demand claims are exactly one lower;
     - claim-tender fiduciary is exactly one lower;
     - bank reserves are equal;
     - public fiat remains zero in both;
     - claim-tender TMS is exactly one lower;
     - bank 1 loans outstanding is exactly one lower;
     - bank 1 demand deposits are exactly one lower;
     - bank 1 fiduciary issued is exactly one lower.
   - add a unit-level bank settlement test proving the own-claim repayment
     itself leaves public specie unchanged; scenario-level public specie may be
     affected later in the tick by ordinary spot/project behavior and should not
     be the only proof.

8. `bank_repayment_tender_is_independent_from_public_debt_tender`
   - set `PublicDebtTender::SpecieOnly` and
     `BankRepaymentTender::BankClaimsAndSpecie` in a unit/integration scenario;
   - bank debt repays with a claim;
   - a comparable public commodity debt still refuses claims.

9. `bank_repayment_tender_filters_fiat_and_claims_correctly`
   - unit-level settlement tests:
     - `SpecieOnly` ignores fiat and claims;
     - `FiatAndSpecie` ignores claims;
     - `BankClaimsAndSpecie` ignores fiat;
     - `ParAll` preserves old debit order.

10. `m15_shadow_preserves_policy_but_has_no_bank_debt_to_repay`
    - credit-disabled shadow preserves `SetBankRepaymentTender` and
      `SetDebtDueTick`;
    - shadow disables bank credit, so debt 4 is absent or never bank-funded;
    - bank-repayment audit has no proof row;
    - demand-claim repayment volume is zero.

11. Existing tests continue passing:
    - all M10 redemption tests;
    - all M11 spot tender tests;
    - all M12 debt tender tests;
    - all M13 bank-claim debt tender tests;
    - all M14 bank-claim spot tender tests;
    - `cargo test -p praxsim-core golden_m3_series_is_stable`;
    - `cargo test`.

Manual tape checks:

```bash
cargo run -q -p praxsim -- run emerged-gold-bank-loan-repayment-refusal-control --redemption-tape
cargo run -q -p praxsim -- run emerged-gold-bank-loan-repayment-refusal-control --bank-repayment-tape
cargo run -q -p praxsim -- run emerged-gold-bank-loan-repayment-claim-tender --redemption-tape
cargo run -q -p praxsim -- run emerged-gold-bank-loan-repayment-claim-tender --bank-repayment-tape
cargo run -q -p praxsim -- run emerged-gold-bank-loan-repayment-claim-tender --money-tape
cargo run -q -p praxsim -- run emerged-gold-bank-loan-repayment-claim-tender --bank-tape
```

Expected proof row in the claim-tender bank repayment tape:

```text
4,4,124,1,1,1,0,0,1,0,1,bank-claims-and-specie,settled
```

Expected proof row in the refusal-control bank repayment tape:

```text
4,4,124,1,1,0,1,0,0,0,0,specie-only,defaulted
```

## Documentation Updates

README:

- add an M15 milestone bullet;
- add two scenario-table rows;
- add a subsection:

  ```text
  ### Emerged-gold bank-loan repayment tender
  ```

- explain that redemption is refused first, then an already-existing bank debt
  is due;
- explain that claim tender retires the claim and bank principal, unlike M13/M14
  public transfers.

`plan.md`:

- add Phase 2J:

  ```text
  Phase 2J (M15) — bank-loan repayment tender after suspension — IMPLEMENTED (...)
  ```

- keep later phases for:
  - issuer-loan repayment tender;
  - labor-wage tender;
  - tax receivability;
  - endogenous bank closure/panic;
  - combined bank+fiat crisis;
  - runtime V2-to-M3 bridge;
  - population scaling/export-serde.

CLI help:

- add examples for the two new scenarios using `--bank-repayment-tape`;
- no changes to `--debt-payment-tape`.

## Handoff Notes

- Do not use `PublicDebtTender` for bank repayment. This milestone is about a
  bank accepting payment on its own loan asset.
- Do not seed a new bank loan. Use the existing base bank debt 4 and make it due
  at tick 4.
- Do not mutate agent scales or add fixture stock.
- Do not alter redemption. The claim must be refused first, then either rejected
  or accepted in bank repayment.
- Do not retire claims under the refusal control.
- Do not move bank reserves when bank 1 accepts its own claim.
- Do not include issuer fiat-credit repayment in M15.
- Keep `ParAll` behavior byte-compatible for existing bank-repayment tests.
- Preserve existing public debt-payment tape behavior and header.
- Preserve the M3 golden hash.
