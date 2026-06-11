# Implementation Spec 16: M14 Bank-Claim Spot Tender After Suspended Redemption

## Purpose

M13 proved that an unredeemable demand claim can discharge an agent-to-agent
commodity debt only when the debt-discharge tender policy explicitly accepts
bank claims. It deliberately kept public spot exchange at `SpecieOnly`.

The remaining tender surface is public spot exchange after suspended
redemption. The current spot policy has three modes:

```text
ParAll
SpecieOnly
FiatAndSpecie
```

`ParAll` accepts demand claims, but it is the legacy compatibility default. It
does not distinguish a world where sellers voluntarily or legally accept
unredeemable bank claims from a world where they refuse them.

M14 adds that distinction for public spot-good exchange:

1. `emerged-gold-bank-claim-spot-refusal-control`
2. `emerged-gold-bank-claim-spot-legal-tender`

Both start from the M10 suspended-redemption base. By tick 4:

- the bank is non-convertible;
- bank credit is stopped;
- four demand-claim holders request redemption;
- every redemption request is refused;
- agent 121 still holds one unredeemable demand claim and no public specie or
  fiat.

Then the scenarios create one deterministic spot-good opportunity:

```text
buyer:  AgentId(121), wants FOOD, has one unredeemable claim
seller: AgentId(400), receives one FOOD unit as a scenario fixture at tick 4
price:  Gold(1)
```

The refusal control keeps spot tender `SpecieOnly`, so agent 121 cannot post an
executable bid and no claim-settled spot trade occurs. The legal-tender scenario
sets spot tender `BankClaimsAndSpecie`, so the same unredeemable claim buys the
same food unit at par. The claim transfers from buyer to seller; aggregate
demand claims, bank reserves, TMS, and the commodity base do not change.

This is bank-claim spot legal tender. It is not debt discharge, bank-loan
repayment, issuer repayment, redemption, labor-wage tender, or a combined
bank+fiat crisis.

## Review Addenda (patched before implementation, 2026-06-09)

These refine the spec after a code review; they OVERRIDE anything below that conflicts.

1. **Single rb-lite phase, the mirror of M13** (debt → spot). Verified: M11 already
   threads `tender.accepted_media()` into `add_order_m3` (society.rs:1985) and caps M3
   bids via `free_spot_tender_after_all_reserves[_for_quote]` — so M14 needs NO new spot
   settlement code, just the new `PublicSpotTender` variant. `transfer_spendable_with_media`
   already transfers a claim between public holders (debit buyer, credit seller; no
   redemption, no retirement, no reserve touch). `SeedCommodityDebt` (society.rs:958 +
   the M0-ignore at sim.rs:165) is the exact pattern to mirror for `SeedStock`. The M13
   `emerged_gold_bank_claim_debt_with_tender(name, tender)` constructor is the template.
2. **`PublicSpotTender::accepted_media()` mirrors PublicDebtTender's**: BankClaimsAndSpecie
   → claims+specie (fiat FALSE). `public_spot_tender_name(BankClaimsAndSpecie) ==
   "bank-claims-and-specie"` — keep the existing
   `debt_and_spot_tender_media_names_match_by_policy` test green. Do NOT touch
   PublicDebtTender. `M3_SCENARIOS` is now a `&[ScenarioName]` slice — just APPEND the two
   names (no fixed-length bump); add the two `SuspendedConvertibility for tick >= 4` arms
   to `expected_regime_for_tick`; reuse `--payment-tape` (no new flag).
3. **THE risk is the prefix-match test.** Unlike M13 (which adds spot policy at tick 4),
   M14 adds a TICK-0 `SetPublicSpotTender(SpecieOnly)` (the base is default ParAll) AND
   mutates agent 121's value scale. `m14_scenarios_match_suspended_redemption_prefix_until_tick_4`
   requires the M3 + bank-audit records to match `emerged-gold-suspended-redemption`
   through tick < 4. This holds only if the base's pre-tick-4 spot trades are all
   specie-settled (so SpecieOnly == ParAll there) AND agent 121's new FOOD want yields no
   executable bid before tick 4 (it has no public specie under SpecieOnly; agent 400 has
   no stock until tick 4). Verify with that test; if it diverges, tune agent 121's scale
   / the tick-0 policy — never weaken the test.
4. **The proof (verified base): agent 121 holds exactly 1 demand claim, 0 fiat, 0 specie
   at tick 4** (a refused suspended-redemption holder). Seeded: agent 400 gets 1 FOOD via
   `SeedStock` at tick 4; agent 121 bids for FOOD. Under `SpecieOnly` → no executable bid,
   no claim spot payment. Under `BankClaimsAndSpecie` → agent 121 buys 1 FOOD at price 1
   with its claim; the claim moves 121→400, aggregate demand claims stay `Gold(4)`,
   reserves stay `Gold(2)`, fiat 0, TMS unchanged. Identify the proof row by
   `(tick 4, from 121, to 400, amount 1)` — the base adds earlier bridge spot rows.
5. **Regression bar**: M3 golden `0x27c2_820c_7db0_795a` unchanged (the new variant must
   not touch ParAll/SpecieOnly/FiatAndSpecie or any existing scenario path); M10/M11/M13
   and emerged-gold-suspended-redemption byte-stable; `SeedStock` mutates only stock.

## Current Code Review

The current code is post-M13.

- `praxsim-core/src/money.rs`
  - `PublicDebtTender` already has `BankClaimsAndSpecie`.
  - `PublicSpotTender` does not. M14 should add it only to `PublicSpotTender`.
  - `PublicSpotTender::FiatAndSpecie` intentionally excludes bank claims and
    must stay that way.

- `praxsim-core/src/society.rs`
  - M3 spot order execution already passes
    `self.public_spot_tender.accepted_media()` into `OrderBook::add_order_m3()`.
  - Bid caps already use `accepted_spendable_total()` via
    `free_spot_tender_after_all_reserves_for_quote()`.
  - `PaymentAuditRecord` already captures spot payment composition and tender.
  - This means M14 should require no new spot settlement code beyond the new
    tender variant.

- `praxsim-core/src/market.rs`
  - `OrderBook::add_order_m3()` settles through
    `transfer_spendable_with_media()`.
  - If bank claims are accepted, the existing transfer moves the claim between
    public holders. It does not redeem, retire, or touch bank reserves.
  - Reservations still reserve against `Agent.gold`, which is the nominal
    spendable cache. That is acceptable only because the M3 bid cap already
    checks accepted media before the reservation.

- `praxsim-core/src/scenario.rs`
  - `emerged_gold_suspended_redemption()` is the correct base.
  - M13 already proved agent 121 is a deterministic suspended-redemption claim
    holder with one demand claim at tick 4.
  - The base scenario does not naturally produce a claim-settled spot trade.
    M14 needs a narrow scenario fixture to create one seller stock unit at tick
    4 without changing money stock.

- `praxsim-core/src/record.rs` and `report.rs`
  - Reuse M11's `PaymentAuditRecord` and `--payment-tape`.
  - Do not add another audit tape.

- `praxsim-core/src/shadow.rs`
  - The credit-disabled shadow disables bank credit and preserves ordinary
    events.
  - The new spot tender and stock fixture events should be preserved. In the
    shadow there are no bank-created demand claims, so `BankClaimsAndSpecie`
    cannot fabricate a claim-settled spot trade.

## Milestone Boundary

M14 includes:

- a new explicit spot tender mode:
  - `PublicSpotTender::BankClaimsAndSpecie`;
- a pure goods fixture event that seeds stock at a deterministic tick;
- two new built-in M3 scenarios:
  - `emerged-gold-bank-claim-spot-refusal-control`;
  - `emerged-gold-bank-claim-spot-legal-tender`;
- reuse of `--payment-tape`;
- tests proving suspended redemption happens before the spot proof;
- tests proving the refusal control has zero demand-claim spot payments;
- tests proving the legal-tender scenario settles the seeded spot trade with a
  demand claim and no specie;
- tests proving claim transfer does not redeem, retire, or create money;
- README, `plan.md`, CLI help, scenario list, M3 matrix, and invariant updates.

M14 excludes:

- no debt-discharge behavior changes;
- no bank-loan repayment tender;
- no issuer-loan repayment tender;
- no labor-wage tender;
- no redemption behavior change;
- no bank closure, bank holiday, or capital control;
- no depositor panic model;
- no fiat issuer and no fiat printing in the new scenarios;
- no combined bank+fiat crisis scenario;
- no changes to M10/M11/M12/M13 built-in scenario behavior.

The exclusion of debt and bank repayment is deliberate. M13 already covers
commodity-debt discharge with bank claims. Bank repayment changes credit
retirement and reserve-clearing semantics, so it remains a later milestone.

## Domain Semantics

### New Spot Tender Mode

Extend only `PublicSpotTender`:

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PublicSpotTender {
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
PublicSpotTender::BankClaimsAndSpecie -> "bank-claims-and-specie"
```

Do not change `PublicDebtTender` in M14. It already has
`BankClaimsAndSpecie`.

### Debit Order

Keep the existing `MoneySystem` debit order:

```text
fiat -> demand claims -> specie
```

For `BankClaimsAndSpecie`, fiat is not accepted, so the effective spot payment
order is:

```text
demand claims -> specie
```

### No Redemption

A bank-claim spot payment is a public-to-public claim transfer:

```text
buyer demand claims -= paid
seller demand claims += paid
aggregate demand claims unchanged
bank reserves unchanged
TMS unchanged
commodity base unchanged
seller stock -= qty
buyer stock += qty
```

Do not call redemption helpers. Do not debit bank reserves. Do not retire claims
when the seller is an ordinary agent.

### Stock Fixture Event

Add a narrow scenario event:

```rust
SeedStock {
    agent: AgentId,
    good: GoodId,
    qty: u32,
}
```

When applied:

- find the existing agent;
- add `qty` units of `good` to that agent's stock;
- do not touch money balances, reservations, debts, loan books, or audit tapes;
- ignore unknown agents or zero `qty` without panic;
- use checked stock arithmetic where available.

This event is a pure scenario fixture. It exists so the seller has no stock
before tick 4 and cannot sell to bridge buyers earlier. It must not become a
general production model.

M0 `sim.rs` should ignore this event the same way it ignores M3-only monetary
events.

## New Built-In Scenarios

Add:

```text
emerged-gold-bank-claim-spot-refusal-control
emerged-gold-bank-claim-spot-legal-tender
```

Both should be built from `emerged_gold_suspended_redemption()`.

Then modify the cloned scenario:

1. Mutate agent 121's value scale so it has a near-term food want that can bid
   in the spot market, while preserving its role as the deterministic claim
   holder:

   ```text
   FOOD@Next rank 1
   GOLD@Now rank 2
   Leisure@Now rank 3
   ```

   The exact representation can reuse local `scale()` helpers. The point is
   that FOOD is a real near-term want and the claim holder still has no public
   specie or fiat.

2. Append one inert seller agent:

   ```text
   AgentId(400)
   initial stock: no goods
   value scale: GOLD@Later(4) or GOLD@Next, enough to sell FOOD
   expected FOOD price: Gold(1)
   roles: Trader
   labor_capacity: 0
   public money: zero
   ```

   The seller starts with no stock so it cannot trade before the fixture event.

3. Add an early spot refusal policy:

   ```text
   tick 0: SetPublicSpotTender(SpecieOnly)
   ```

   This prevents agent 121 from posting a resting claim-backed bid before the
   legal-tender tick.

4. Preserve the base tick-4 suspended-redemption event order:

   ```text
   SetRegime(SuspendedConvertibility)
   SetBankConvertibility(bank 1, false)
   StopBankCredit(bank 1)
   RedeemDemandClaims(bank 1, AllClaimHolders)
   ```

5. Append tick-4 fixture/tender events after the redemption event:

   ```text
   SetPublicSpotTender(<scenario policy>)
   SeedStock {
       agent: AgentId(400),
       good: FOOD,
       qty: 1,
   }
   ```

Policies:

```text
refusal-control -> PublicSpotTender::SpecieOnly
legal-tender    -> PublicSpotTender::BankClaimsAndSpecie
```

Expected seeded spot proof:

```text
SpecieOnly:
  no spot payment row from 121 to 400
  zero demand-claim spot payment volume

BankClaimsAndSpecie:
  tick 4 spot row from 121 to 400
  amount 1
  public_fiat 0
  demand_claims 1
  public_specie 0
  tender bank-claims-and-specie
```

The payment tape may contain ordinary bridge spot rows from earlier ticks. Tests
must identify the seeded proof row by `(tick, from, to, amount)` rather than
assuming the tape has exactly one row.

## Implementation Tasks

1. Add `PublicSpotTender::BankClaimsAndSpecie`.
2. Extend `PublicSpotTender::accepted_media()` and
   `public_spot_tender_name()`.
3. Update the tender media unit tests so spot/debt matching covers the shared
   `BankClaimsAndSpecie` policy.
4. Add `EventKind::SeedStock { agent, good, qty }`.
5. Apply `SeedStock` in `Society::apply_event_kind()`.
6. Ignore `SeedStock` in the M0 simulation event handler.
7. Add the two M14 scenarios and constructors.
8. Add both new scenarios to:
   - `ScenarioName`;
   - `BUILTIN_SCENARIOS`;
   - `ScenarioName::kind()`;
   - regime/issuer/project-line helpers;
   - `builtin_market_scenario()`;
   - CLI scenario/help tests.
9. Add both new scenarios to M3 matrices:
   - scenario count `20 -> 22`;
   - ledger reconciliation list;
   - expected regime helper: `SuspendedConvertibility` for ticks `>= 4`, same
     as suspended redemption and M13.
10. Reuse `--payment-tape`; no new CLI flag.
11. Update `README.md`.
12. Update `plan.md`:
    - add Phase 2I for M14 and mark it `IMPLEMENTED` when the implementation
      is complete;
    - remove bank-claim spot tender from "possible later phases".
13. Preserve the M3 golden hash:

    ```text
    0x27c2_820c_7db0_795a
    ```

    If it changes, the `ParAll` or existing fiat-credit path leaked.

## Acceptance Tests

Add `praxsim-core/tests/m14_bank_claim_spot_tender.rs`.

Required tests:

1. `m14_scenarios_preserve_m6_bridge_prefix`
   - both scenarios start with the exact `emerged_gold_bridge_agents()` prefix;
   - bridge public specie remains `Gold(16)`;
   - bridge agents have zero `stock[GOLD]`;
   - added fixture agent IDs do not collide with the bridge or credit add-on.

2. `m14_scenarios_match_suspended_redemption_prefix_until_tick_4`
   - compare both scenarios with `emerged-gold-suspended-redemption`;
   - M3 and bank-audit records match through ticks `< 4`;
   - no fiat appears in any record.

3. `redemption_is_suspended_before_spot_proof`
   - redemption tape in both scenarios has requested `Gold(4)`;
   - honored `Gold(0)`;
   - failed `Gold(4)`;
   - every redemption row outcome is `Suspended`;
   - bank reserves remain `Gold(2)`;
   - bank convertibility is false at tick 4.

4. `spot_refusal_has_no_claim_payment_from_claim_holder`
   - no payment-audit row matches:

     ```text
     tick 4, from 121, to 400, amount 1
     ```

   - total demand-claim spot payment volume is zero;
   - any spot rows use `PublicSpotTender::SpecieOnly`.

5. `spot_legal_tender_spends_unredeemable_claim`
   - find payment-audit row:

     ```text
     tick 4, from 121, to 400, amount 1
     ```

   - row tender is `PublicSpotTender::BankClaimsAndSpecie`;
   - row demand_claims is `Gold(1)`;
   - row public_fiat is `Gold(0)`;
   - row public_specie is `Gold(0)`;
   - the spot tape has a matching FOOD trade with buyer 121 and seller 400.

6. `claim_spot_tender_transfers_claim_without_redemption`
   - in the legal-tender scenario after tick 4:
     - aggregate demand claims remain `Gold(4)`;
     - bank reserves remain `Gold(2)`;
     - public fiat remains `Gold(0)`;
     - TMS remains public specie + demand claims;
     - agent 121 loses one demand claim;
     - agent 400 gains one demand claim;
     - agent 121 gains one FOOD unit or consumed-food accounting proves the
       trade occurred, depending on whether the same tick consumes it after
       purchase.

7. `seed_stock_event_is_goods_only`
   - unit-level test on `Society::apply_event_kind()` or an integration helper;
   - applying `SeedStock` changes only the target stock;
   - money ledgers, debts, loan trades, payment audit, and TMS are unchanged.

8. `m14_shadow_preserves_policy_but_has_no_claim_to_spend`
   - credit-disabled shadow preserves `SetPublicSpotTender(BankClaimsAndSpecie)`
     and `SeedStock`;
   - shadow disables bank credit, so no demand claims are created;
   - legal-tender shadow has zero demand-claim spot payment volume.

9. Existing tests continue passing:
   - all M10 redemption tests;
   - all M11 spot tender tests;
   - all M13 bank-claim debt tender tests;
   - `cargo test -p praxsim-core golden_m3_series_is_stable`;
   - `cargo test`.

Manual tape checks:

```bash
cargo run -q -p praxsim -- run emerged-gold-bank-claim-spot-refusal-control --redemption-tape
cargo run -q -p praxsim -- run emerged-gold-bank-claim-spot-refusal-control --payment-tape
cargo run -q -p praxsim -- run emerged-gold-bank-claim-spot-legal-tender --redemption-tape
cargo run -q -p praxsim -- run emerged-gold-bank-claim-spot-legal-tender --payment-tape
cargo run -q -p praxsim -- run emerged-gold-bank-claim-spot-legal-tender --money-tape
```

Expected proof row in the legal-tender payment tape:

```text
4,spot,121,400,1,0,1,0,bank-claims-and-specie
```

The refusal-control payment tape should contain no row from 121 to 400 and no
demand-claim spot payment volume.

## Documentation Updates

README:

- add an M14 milestone bullet;
- add two scenario-table rows;
- add a subsection:

  ```text
  ### Emerged-gold bank-claim spot tender
  ```

- explain that redemption is refused first, then the unredeemable claim either
  cannot or can buy a public spot good depending on the spot-tender rule.

`plan.md`:

- add Phase 2I:

  ```text
  Phase 2I (M14) — suspended bank-claim spot tender — IMPLEMENTED (...)
  ```

- keep later phases for:
  - bank/issuer repayment tender;
  - labor-wage tender;
  - tax receivability;
  - endogenous bank closure/panic;
  - combined bank+fiat crisis;
  - runtime V2-to-M3 bridge;
  - population scaling/export-serde.

CLI help:

- add examples for the two new scenarios using `--payment-tape`;
- no new flags.

## Handoff Notes

- Do not use `ParAll` as the bank-claim spot proof. `ParAll` is legacy
  compatibility and accepts fiat too.
- Do not change `PublicDebtTender` in this milestone.
- Do not alter redemption. The claim must be refused first, then transferred as
  a spot payment only under the explicit spot tender policy.
- Do not retire demand claims when an ordinary seller receives them.
- Do not change bank or issuer repayment paths.
- Keep the stock fixture small and explicit. It is a scenario setup tool, not a
  production model.
- Identify the M14 proof row by `(tick, from, to, amount)`, not by assuming the
  payment tape has only one row.
- Preserve `ParAll` behavior and the M3 golden hash.
