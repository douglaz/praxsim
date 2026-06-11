# Implementation Spec 19: M17 Labor-Wage Tender (fiat wages)

## Purpose

M11 through M16 made tender behavior explicit on six monetary surfaces:

- M11: public spot exchange with fiat;
- M12: public commodity-debt discharge with fiat;
- M13: public commodity-debt discharge with unredeemable bank claims;
- M14: public spot exchange with unredeemable bank claims;
- M15: bank-loan repayment with unredeemable bank claims;
- M16: issuer fiat-credit repayment with fiat.

`plan.md` names the remaining tender surfaces under "possible later phases":
labor-wage tender and tax receivability. M17 takes the first.

The wage surface is not decorative. In the M8 `emerged-gold-fiat-credit-expansion`
base, the ONLY way issuer-created fiat enters the real economy is as a wage
payment: the fiat-credit borrowers (the project-cluster capitalists, agents
200–214) start with zero specie, zero claims, and zero stock; every wage they
pay is necessarily the borrowed fiat. The labor market is therefore the exact
transmission channel from circulation credit to the structure of production —
block fiat at the wage surface and the same credit issuance should produce no
boom, no malinvestment, and no bust, while the unspent fiat round-trips back to
the issuer at maturity under the M16 `FiatOnly` repayment rule.

Today that wage settlement is implicit. `fill_labor_pair` settles wages through
the unfiltered `transfer_spendable` (factor.rs:636), which ledger.rs:550-554
shows is exactly `transfer_spendable_with_media(.., ParAll)` — every public
medium settles a wage at par, by silent default. M17 makes the acceptance law
explicit without broadening it:

1. `emerged-gold-fiat-wage-refusal-control`
2. `emerged-gold-fiat-wage-legal-tender`

Both start from the M8 `emerged-gold-fiat-credit-expansion` base. Under
`SpecieOnly`, workers refuse fiat wages: the fiat-only employers cannot post an
executable hire bid, no labor trade ever clears, the boom never starts, and the
borrowed fiat — never spent — settles its own debt at maturity. Under
`FiatAndSpecie`, the same hires settle in fiat exactly as today, and the run is
byte-identical to the base (the base has no banks and no demand claims, so
`FiatAndSpecie` and `ParAll` admit the same media there).

This is labor-wage tender. It is not tax receivability, bank-claim wage tender,
endogenous worker psychology, a wage floor or price control, spot tender, debt
tender, bank or issuer repayment tender, redemption, bank closure, depositor
panic, or a combined bank+fiat crisis.

## Verified Base Facts (review of 2026-06-11, post-M16 tree, 627 tests green)

These were verified against real runs and the committed code; the spec is
grounded in them. They OVERRIDE anything below that conflicts.

1. **The base wage tape is exactly six rows.**
   `prax run emerged-gold-fiat-credit-expansion --labor-tape`:

   ```text
   tick,employer,worker,wage,qty,project
   1,200,201,1,1,1
   1,202,203,1,1,2
   1,204,205,1,1,3
   2,206,207,1,1,4
   2,208,209,1,1,5
   2,210,211,1,1,6
   ```

   Eight fiat credits are issued (borrowers 200–214, ticks 0–2) but only six
   projects ever hire; borrowers 212 and 214 never spend their fiat and repay
   at due tick 15 (`credit_retired` 2 at tick 15 in the base series — the M16
   proof relied on exactly this).

2. **Every wage is paid in fiat, necessarily.** `project_cluster`
   (scenario.rs:2435-2461) endows each capitalist with `Gold::ZERO` and
   `stock(0, 0, 0)`; `project_worker` (scenario.rs:2463-2476) likewise holds
   `Gold::ZERO`. The money tape confirms the composition flip at each wage:
   employer 200 goes fiat 1→0 and worker 201 goes fiat 0→1 across tick 1;
   same for the 206/207 pair across tick 2. No demand claim is nonzero at any
   tick of the base run (no bank exists in the scenario), and no employer holds
   specie at any wage tick.

3. **The base boom/bust series (selected columns)** — the contrast target for
   the refusal control:

   ```text
   tick  labor  fiat  tms  credit  retired  gap   structure  bust_abandoned  labor_consumed  defaulted
   0     0      3     97   3       0        3750  0          0               0               0
   1     3      6     100  3       0        7500  800        0               0               0
   2     3      8     102  2       0        6667  750        0               0               0
   9     0      8     102  0       0        0     100        3               3               0
   10    0      8     102  0       0        0     0          3               6               1
   15    0      6     100  0       2        0     0          0               6               12
   20    0      6     100  0       0        0     0          0               6               17
   ```

4. **The settlement site.** `fill_labor_pair` (factor.rs, the block at
   627-646): computes `payment = wage.mul_qty(fill_qty)`, then in the M3 branch
   stages `transfer_spendable(hire.agent, work.agent, payment)` on a cloned
   `MoneySystem` and reconciles both agent caches. The non-M3 branch mutates
   `Agent.gold` directly and is OUT OF SCOPE (tender routes only M3
   settlement, exactly like M11).

5. **The bid-side sites.** `post_hire_for_projects` (society.rs) caps the hire
   order twice: `wage_limit = max_wage.min(free_gold)` (society.rs:2959, fed by
   `free_gold_for_project_plan` / `free_gold_after_all_reserves`) and the
   `available_gold < amount` recheck before reserving (society.rs:2975-2981).
   Separately, `has_feasible_first_project_funding_step` (society.rs:2881-2907)
   gates the Concern-3 input debit on `free_gold_after_all_reserves(owner) >
   Gold::ZERO`. All three are amount-based and media-blind today.

6. **All reusable machinery already exists.** `AcceptedMedia` (money.rs:134),
   `transfer_spendable_with_media` (ledger.rs:573), the accepted-spendable
   total used by the M11 spot path (`accepted_spendable_total`, called at
   market.rs:511), the `MoneySettlement { accepted_media }` threading pattern
   (market.rs:217-242), and the audit-record + tape + one-tape-exclusion CLI
   pattern (M11's `PaymentAuditRecord`, record.rs:256-266). No new ledger
   primitive is needed.

7. **THE regression risk: the golden runs through this code.**
   `golden_m3_series_is_stable` hashes the classic `FiatCreditExpansion`
   (seed 31), whose wages settle through the very `fill_labor_pair` being
   modified — as do the wages of every M2+/M3 scenario. The `ParAll` default
   must be byte-identical to today on every existing scenario: same fills, same
   composition, same caches, same record series. The golden
   `0x27c2_820c_7db0_795a` stays put, and the M17 scenarios are NOT added to it.

## Current Code Review

The current code is post-M16.

- `praxsim-core/src/money.rs`
  - `PublicSpotTender`, `PublicDebtTender`, `BankRepaymentTender`,
    `IssuerRepaymentTender` exist with `accepted_media()` /
    `accepts_fiat()` and name formatters.
  - M17 needs a separate `LaborWageTender`. Do not reuse `PublicSpotTender`:
    wage settlement is a factor-market payment with its own audit surface, and
    the M11 enum has a `BankClaimsAndSpecie` variant M17 deliberately does not
    ship (see Milestone Boundary).

- `praxsim-core/src/factor.rs`
  - `LaborMarketView` carries `agents`, `reservations`, `projects`, `lines`,
    and `money_system: Option<&mut MoneySystem>`.
  - `fill_labor_pair` settles through `transfer_spendable` (fact 4) and emits
    `LaborTrade { tick, employer, worker, wage, qty, project }`.
  - There is no media gate and no wage audit row anywhere in the labor path.

- `praxsim-core/src/society.rs`
  - `post_hire_for_projects` posts at most one hire order per owner per tick,
    capped by the two free-gold sites (fact 5).
  - `has_feasible_first_project_funding_step` is the Concern-3 gate: inputs are
    debited at start only when a positive free balance can fund the first hire.
    If it stays media-blind, a fiat-only owner under `SpecieOnly` would debit
    inputs into a project that can never hire — a stall-and-salvage artifact
    that would muddy the refusal control. It must consult accepted media when
    M3 money is active.
  - `allocate_direct_labor` is self-employed direct production; no money moves
    and no tender applies.
  - M3 tick order (events → debt settlement → production → spot → project
    planning → labor → loans) means a tick-0 `SetLaborWageTender` event is in
    force before any hire bid of the run.

- `praxsim-core/src/market.rs`
  - The M11 pattern to mirror: settlement carries `accepted_media`, pre-checks
    `accepted_spendable_total(buyer, media)`, then calls
    `transfer_spendable_with_media` (market.rs:470-525).

- `praxsim-core/src/record.rs` / `report.rs`
  - `PaymentAuditRecord` (record.rs:256-266) is the composition-row shape to
    mirror; `render_*_tape` functions follow one CSV convention.

- `praxsim-core/src/scenario.rs`
  - `emerged_gold_fiat_credit_expansion()` (scenario.rs:1784-1823) is the base.
  - `emerged_gold_issuer_repayment_with_tender` (scenario.rs:1825-1854) is the
    clone-the-base-append-events constructor pattern to copy.

- `praxsim-core/src/shadow.rs`
  - The credit-disabled shadow preserves policy events. It must preserve
    `SetLaborWageTender`. Because the shadow disables issuer credit, the
    employers hold nothing and no wage trade exists in the shadow under either
    policy — the counterfactual differs only by credit origination, not by
    wage law.

- `praxsim/src/main.rs`
  - Tape flags are mutually exclusive and M3-gated; the flag lists appear in
    the parser, help text, and the CLI tests around main.rs:1917-2004.

## Milestone Boundary

M17 includes:

- a new explicit labor-wage tender enum (`ParAll`, `SpecieOnly`,
  `FiatAndSpecie`);
- a narrow policy event to set labor-wage tender;
- media-gating the hire-bid caps, the Concern-3 start-feasibility check, and
  the `fill_labor_pair` M3 settlement;
- a new wage-payment audit tape (`--wage-payment-tape`);
- two built-in M3 scenarios:
  - `emerged-gold-fiat-wage-refusal-control`;
  - `emerged-gold-fiat-wage-legal-tender`;
- tests proving the base pays every wage in fiat;
- tests proving refusal blocks the hire bid, the boom, the bust, and capital
  consumption while credit still issues and round-trips to the issuer;
- tests proving legal tender reproduces the base byte-for-byte;
- README, `plan.md`, CLI help, scenario list, and M3 matrix updates.

M17 excludes:

- no `LaborWageTender::BankClaimsAndSpecie` — bank-claim wages (a worker paid
  with an unredeemable claim on a suspended-redemption base) follow the M14
  precedent as their own later milestone;
- no tax receivability;
- no changes to `PublicSpotTender`, `PublicDebtTender`, `BankRepaymentTender`,
  or `IssuerRepaymentTender`, their events, audits, or tapes;
- no changes to loan origination, bundle appraisal, or project planning beyond
  the media gates named above — the tender must not be consulted by any
  decision module other than the wage-funding caps it gates;
- no endogenous worker acceptance psychology — the tender is a policy rule,
  exactly as in M11–M16;
- no wage floors, price controls, or labor-supply changes;
- no non-M3 settlement changes (the `Agent.gold` barter-era branch of
  `fill_labor_pair` is untouched);
- no new scenarios outside the two named;
- no changes to M8/M11–M16 built-in scenario behavior.

The narrow claim: WHO MUST ACCEPT WHAT at the wage surface, separated from
money creation. Refusal is modeled as policy (`SpecieOnly`), not as a seller
decision, identical in spirit to M11's spot refusal control.

## Domain Semantics

### New Labor-Wage Tender

Add a new enum in `money.rs`:

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LaborWageTender {
    #[default]
    ParAll,
    SpecieOnly,
    FiatAndSpecie,
}
```

Accepted wage-settlement media:

```text
ParAll        -> fiat, bank claims, specie   (today's silent default, now named)
SpecieOnly    -> specie only                 (workers refuse fiat and claims)
FiatAndSpecie -> fiat and specie             (fiat wages are legal tender)
```

`accepted_media()` mirrors `PublicSpotTender::accepted_media()` for the three
shipped variants. Formatter:

```rust
labor_wage_tender_name(LaborWageTender::ParAll)        -> "par-all"
labor_wage_tender_name(LaborWageTender::SpecieOnly)    -> "specie-only"
labor_wage_tender_name(LaborWageTender::FiatAndSpecie) -> "fiat-and-specie"
```

`ParAll` is the default and must preserve current wage behavior exactly,
everywhere (fact 7).

### Wage Settlement Effects

When an employer pays a worker wage `w × qty` under an accepting tender, the
payment is an ordinary spendable transfer drawn ONLY from accepted media, in
the existing debit order restricted to those media. Composition is recorded on
the audit row. Aggregates: public fiat, demand claims, public specie, TMS, and
`commodity_base` are all UNCHANGED in total — a wage is a public transfer
(M11/M13/M14 class), never money creation or credit contraction.

When no executable hire bid can be funded in accepted media:

```text
no hire order is posted (or it rests unfunded and expires)
no labor trade clears
no project input is debited at start (the Concern-3 gate consults media)
no wage audit row is emitted — the ABSENCE of rows is the refusal proof,
  exactly like M14's refused spot bid
the borrowed fiat stays with the borrower
```

There is no "wage default" state: unlike a due debt, a hire that cannot be
funded simply never happens.

### The Transmission Claim

The refusal control demonstrates, by falsification, that the ABCT transmission
in this base runs through the wage surface:

- credit still issues (loan origination is not gated — the issuer's lend
  orders and the borrowers' loan orders are untouched);
- the rate gap may still open on issuance ticks (the loan-market channel is
  untouched);
- but the structure channel is severed: no hire → no project start → no
  structure lengthening → no boom → no bust → no capital consumed;
- and the unspent fiat round-trips: each fiat-credit debt comes due
  (ticks 13–15) with the borrower still holding the created fiat, repays under
  the default `IssuerRepaymentTender::FiatOnly`, and retires — `credit_retired`
  ends equal to fiat issued, fiat overhang ends at zero, exactly the borrowers
  212/214 already demonstrate in the base (fact 1).

Directional expectations to PIN during implementation (assert direction and
causal chain, never magnitude — except where the base already pins the
number): expected refusal-control totals are `labor_trades == 0` every tick,
`structure_length_ticks_x100 == 0` every tick, `bust_abandoned_projects == 0`,
`capital_labor_consumed == 0`, total `fiat_credit_issued > 0` (expect 8),
final `credit_retired` total equal to total fiat credit issued (expect 8),
final public fiat 0, and zero defaulted `FiatCredit` debts.

## Settlement and Bid-Gating Changes

Thread the tender as `AcceptedMedia` into the labor path:

- `Society` gains `labor_wage_tender: LaborWageTender` (default `ParAll`) and
  `wage_payment_audit: Vec<WagePaymentAuditRecord>`.
- `LaborMarketView` gains the accepted media and an optional audit sink,
  mirroring `MoneySettlement` (market.rs:217-242):

  ```rust
  pub struct LaborMarketView<'a> {
      ...
      pub money_system: Option<&'a mut MoneySystem>,
      pub wage_media: AcceptedMedia,            // ParAll media when not M3
      pub wage_audit: Option<&'a mut Vec<WagePaymentAuditRecord>>,
      pub wage_tender: LaborWageTender,         // for the audit row only
  }
  ```

Implementation requirements for `fill_labor_pair`:

- in the M3 branch only: pre-check
  `accepted_spendable_total(hire.agent, wage_media) >= payment`; on failure
  return `None` (no fill; orders rest and expire as today);
- replace `transfer_spendable` with
  `transfer_spendable_with_media(hire.agent, work.agent, payment, wage_media)`;
- capture the returned composition and, when due diligence sinks exist, push a
  `WagePaymentAuditRecord` (audit only on committed fills — refused hires emit
  nothing);
- keep the staged-clone-then-commit structure and both cache reconciles;
- the non-M3 branch is byte-identical to today.

Implementation requirements for the bid side (`society.rs`):

- in `post_hire_for_projects`, when `m3_enabled`, additionally cap both the
  `wage_limit` computation (society.rs:2959) and the `available_gold` recheck
  (society.rs:2975-2981) by a RESERVATION-AWARE accepted-media cap — the
  reserve-based free-gold logic stays untouched, but the media cap must
  mirror the spot tender helper's treatment: outstanding non-plan
  reservations reduce the ACCEPTED balance, not just the aggregate
  (Amendment A2, 2026-06-11: plain
  `accepted_spendable_total(owner, media).min(free_gold)` is NOT sufficient —
  with mixed media, an aggregate reserve covered by unaccepted media lets a
  wage bid post and then spend the very medium an earlier resting order
  reserved, an insolvent-fill hazard. Conservative attribution — subtract
  non-plan reservations from the accepted balance — is the rule, matching
  `spot_tender_spendable_cap_for_quote`; under-posting in odd mixed-media
  corners is acceptable, over-committing a reserved medium is not. Under
  `ParAll` accepted == aggregate, so this stays a provable no-op);
- in `has_feasible_first_project_funding_step`, when `m3_enabled`, the
  positive-balance test must use the media-capped spendable, so a fiat-only
  owner under `SpecieOnly` has NO feasible first funding step and never debits
  inputs (preserves the Concern-3 start↔abandon invariant under refusal);
- under `ParAll` the media-capped spendable equals the full spendable, so all
  three sites are byte-identical to today (fact 7);
- never consult the tender anywhere else: not in loan posting, not in bundle
  appraisal, not in spot, not in worker ask posting (`post_labor_asks` is
  untouched — refusal is the policy gate on settlement/funding, not a change
  to the worker's reservation ask).

Never call from the labor path:

- `transfer_spendable` (the unfiltered ParAll alias) once the media variant is
  threaded;
- any debt-settlement, bank-absorption, or issuer helper;
- `PublicSpotTender`/`PublicDebtTender`/`BankRepaymentTender`/
  `IssuerRepaymentTender` accessors.

## New Wage Payment Audit Tape

Add a new record type (mirrors `PaymentAuditRecord`, record.rs:256-266):

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WagePaymentAuditRecord {
    pub tick: u64,
    pub project: M2ProjectId,
    pub employer: AgentId,
    pub worker: AgentId,
    pub wage: Gold,
    pub qty: u32,
    pub amount: Gold,
    pub public_fiat: Gold,
    pub demand_claims: Gold,
    pub public_specie: Gold,
    pub tender: LaborWageTender,
}
```

Add:

```rust
pub fn render_wage_payment_tape(records: &[WagePaymentAuditRecord]) -> String
```

CSV header:

```text
tick,project,employer,worker,wage,qty,amount,public_fiat,demand_claims,public_specie,tender
```

Add a CLI flag:

```text
--wage-payment-tape
```

M3-only, mutually exclusive with all other tape flags. Do not change the
existing `--labor-tape` (the media-blind trade tape stays as-is — it is the
M2-era record and other scenarios depend on its shape).

Audit-row rules:

- emit rows only for COMMITTED M3 wage settlements;
- `amount == wage × qty`; `public_fiat + demand_claims + public_specie ==
  amount` (the committed composition);
- refused or unfundable hires emit nothing — the empty tape is the proof;
- non-M3 scenarios never emit rows.

## New Event

Add:

```rust
SetLaborWageTender(LaborWageTender)
```

When applied:

- set `Society::labor_wage_tender`;
- do not cancel resting labor orders (live orders simply stop filling if the
  employer can no longer fund them in accepted media; they expire by TTL);
- do not mutate money ledgers, bank balance sheets, issuer balance sheets,
  debts, projects, reservations, or audit tapes.

M0 `sim.rs` ignores it like the other M3-only monetary events. The
credit-disabled shadow preserves it (fact: the shadow has no employer money, so
preservation proves the counterfactual differs only by credit origination).

## New Built-In Scenarios

Add:

```text
emerged-gold-fiat-wage-refusal-control
emerged-gold-fiat-wage-legal-tender
```

Both built from `emerged_gold_fiat_credit_expansion()` via a
`emerged_gold_fiat_wage_with_tender(scenario_name, tender)` constructor
(copy the `emerged_gold_issuer_repayment_with_tender` pattern,
scenario.rs:1825-1854):

1. Preserve the base event order:

   ```text
   tick 0: SetRegime(Fiat)
   tick 0: SetIssuerPolicy(issuer 1, credit enabled, fiscal disabled)
   tick 4: StopIssuerCredit(issuer 1)
   ```

2. Append one tender event at tick 0:

   ```text
   refusal-control -> SetLaborWageTender(SpecieOnly)
   legal-tender    -> SetLaborWageTender(FiatAndSpecie)
   ```

No stock fixtures, no scale mutations, no `FiatPrint`, no seeded debts, no
`SetDebtDueTick`. The base's own fiat-credit loans and hire attempts are the
entire proof apparatus.

Expected proof tape (legal tender), `--wage-payment-tape`:

```text
1,1,200,201,1,1,1,1,0,0,fiat-and-specie
1,2,202,203,1,1,1,1,0,0,fiat-and-specie
1,3,204,205,1,1,1,1,0,0,fiat-and-specie
2,4,206,207,1,1,1,1,0,0,fiat-and-specie
2,5,208,209,1,1,1,1,0,0,fiat-and-specie
2,6,210,211,1,1,1,1,0,0,fiat-and-specie
```

Expected proof tape (refusal control): header only — zero rows.

Because the base has no banks and zero demand claims at every tick (fact 2),
`FiatAndSpecie` admits exactly the media `ParAll` admits there, so the
legal-tender run must be byte-identical to the base in M3 records, labor tape,
loan tape, and money tape — a strong, cheap regression proof that the gate
changes nothing when the law accepts what agents already use.

## Implementation Tasks

1. Add `LaborWageTender` + `accepted_media()` to `money.rs`.
2. Add `labor_wage_tender_name()`.
3. Add unit tests: default is `ParAll`; the three names format as specified;
   `ParAll.accepted_media()` equals `PublicSpotTender::ParAll.accepted_media()`;
   `SpecieOnly`/`FiatAndSpecie` media match their spot counterparts.
4. Add `Society::labor_wage_tender` (default `ParAll`) and
   `Society::wage_payment_audit`.
5. Add `EventKind::SetLaborWageTender(LaborWageTender)`.
6. Apply the event in `Society::apply_event_kind()`.
7. Ignore the event in M0 `sim.rs`.
8. Preserve the event in `shadow.rs`.
9. Extend `LaborMarketView` with `wage_media`, `wage_audit`, `wage_tender`;
   update every construction site (society.rs builds it in the two M3 tick
   paths and the M2 path; tests build it directly).
10. Gate `fill_labor_pair` (pre-check + `transfer_spendable_with_media` +
    audit row).
11. Cap `post_hire_for_projects` wage funding by accepted-media spendable
    (both sites).
12. Make `has_feasible_first_project_funding_step` media-aware when
    `m3_enabled`.
13. Add `WagePaymentAuditRecord` + `render_wage_payment_tape()`.
14. Add `--wage-payment-tape` to the CLI: parser, one-tape exclusion, M3-only
    validation, run rendering, help text, CLI tests (extend the flag lists in
    the existing main.rs tape tests).
15. Add both scenarios and the shared constructor.
16. Register both in `ScenarioName`, `BUILTIN_SCENARIOS`,
    `ScenarioName::kind()`, regime/issuer/project-line helpers,
    `builtin_market_scenario()`, CLI scenario/help tests.
17. Append both to `M3_SCENARIOS`; expected regime is `Fiat` for all ticks,
    same as the base.
18. Update `README.md`, `plan.md` (Phase 2L), CLI help examples.
19. Verify the golden: `cargo test -p praxsim-core golden_m3_series_is_stable`
    must pass UNCHANGED (`0x27c2_820c_7db0_795a`).

## Acceptance Tests

Add `praxsim-core/tests/m17_labor_wage_tender.rs`.

Required tests:

1. `m17_scenarios_preserve_m6_bridge_prefix`
   - both scenarios start with the exact `emerged_gold_bridge_agents()` prefix;
   - bridge public specie remains `Gold(16)`; bridge agents hold zero
     `stock[GOLD]`; the full agent seed rows match
     `emerged-gold-fiat-credit-expansion`.

2. `base_pays_every_wage_in_fiat`
   - run the UNMODIFIED base with the wage audit active (ParAll);
   - exactly six rows, ticks 1–2, employers 200–210 even / workers odd,
     each `wage 1, qty 1, amount 1, public_fiat 1, demand_claims 0,
     public_specie 0`;
   - this pins fact 2 in code, not just in this document.

3. `legal_tender_run_is_byte_identical_to_base`
   - `emerged-gold-fiat-wage-legal-tender` M3 records, labor tape, loan tape,
     and money tape equal the base's, tick for tick;
   - its wage tape is the six-row proof tape with tender `fiat-and-specie`.

4. `wage_refusal_blocks_every_fiat_wage`
   - `emerged-gold-fiat-wage-refusal-control`: zero labor trades at every
     tick; the wage tape is empty;
   - no project input is ever debited for the cluster capitalists (no
     stall-and-salvage artifact);
   - resting worker asks expire by TTL without filling.

5. `wage_refusal_severs_the_boom_bust_transmission`
   - refusal control: `structure_length_ticks_x100 == 0` and
     `boom_projects_started == 0` every tick; `bust_abandoned_projects == 0`;
     `capital_labor_consumed == 0` and `capital_goods_consumed == 0`;
   - while total `fiat_credit_issued > 0` (credit still issues);
   - contrast: the legal-tender run has the base's boom and bust (structure
     peaks at 800, six bust abandonments, six labor consumed).

6. `wage_refusal_fiat_round_trips_to_issuer`
   - refusal control, end of run: every `FiatCredit` debt is `Settled`; total
     `credit_retired` equals total fiat credit issued; final public fiat is
     `Gold(0)`; TMS returns to its no-fiat level; public specie and
     `commodity_base` are unchanged throughout (Option-A invariant);
   - contrast: the legal-tender run ends with `credit_retired` strictly less
     than fiat issued and at least one defaulted `FiatCredit` debt.

7. `wage_settlement_draws_only_accepted_media`
   - unit-level fills through `LaborMarketView`:
     - employer holds fiat + specie, `SpecieOnly` → wage settles, composition
       is specie-only, fiat untouched;
     - employer holds only fiat, `SpecieOnly` → no fill, no mutation;
     - employer holds fiat + demand claim, `FiatAndSpecie` → fiat settles,
       claim untouched;
     - employer holds only a demand claim, `FiatAndSpecie` → no fill;
     - same cases under `ParAll` reproduce today's debit order exactly.

8. `wage_tender_is_independent_of_the_other_five_tenders`
   - set `PublicSpotTender::SpecieOnly`, `PublicDebtTender::SpecieOnly`,
     `BankRepaymentTender::SpecieOnly`, `IssuerRepaymentTender::FiatOnly`, and
     `LaborWageTender::FiatAndSpecie` together: a fiat wage still settles;
   - invert (wage `SpecieOnly`, spot `FiatAndSpecie`): a fiat spot purchase
     still settles while the fiat wage is refused.

9. `wage_audit_rows_match_committed_composition`
   - every emitted row satisfies `public_fiat + demand_claims +
     public_specie == amount == wage × qty`;
   - non-M3 scenarios emit no rows (run an M2 scenario and assert empty).

10. `m17_shadow_preserves_policy_with_no_wage_trades`
    - the credit-disabled shadow of both M17 scenarios preserves
      `SetLaborWageTender`;
    - the shadow has zero wage trades and an empty wage tape under both
      policies (no credit → no employer money).

11. Existing tests continue passing untouched:
    - all M8 fiat-credit tests (base behavior unchanged under ParAll);
    - all M11–M16 tender tests;
    - `golden_m3_series_is_stable` with the UNCHANGED constant;
    - `cargo test` end to end, `cargo clippy -- -D warnings`,
      `cargo fmt --check`.

Manual tape checks:

```bash
cargo run -q -p praxsim -- run emerged-gold-fiat-wage-legal-tender --wage-payment-tape
cargo run -q -p praxsim -- run emerged-gold-fiat-wage-refusal-control --wage-payment-tape
cargo run -q -p praxsim -- run emerged-gold-fiat-wage-refusal-control --labor-tape
cargo run -q -p praxsim -- run emerged-gold-fiat-wage-refusal-control --money-tape
cargo run -q -p praxsim -- run emerged-gold-fiat-wage-refusal-control -f table
```

## Documentation Updates

README:

- add an M17 milestone bullet;
- add two scenario-table rows;
- add a subsection `### Emerged-gold labor-wage tender` explaining: every wage
  in the fiat-credit boom is borrowed fiat (the capitalists hold nothing
  else); refusing fiat at the wage surface severs the credit→structure
  transmission — no boom, no bust, no capital consumed — while the unspent
  fiat repays its own debt at maturity and fully retires; accepting fiat
  wages reproduces the boom/bust byte-for-byte;
- state explicitly that bank-claim wages and tax receivability are NOT
  modeled in M17.

`plan.md`:

- add Phase 2L:

  ```text
  Phase 2L (M17) — labor-wage tender — IMPLEMENTED (...)
  ```

- remove labor-wage tender from "possible later phases"; keep tax
  receivability, bank-claim wage tender (new entry), endogenous
  depositor-panic / bank-closure, combined bank+fiat crisis, runtime V2→M3
  bridge, and population scaling / `export-serde`.

CLI help:

- add the two scenarios and `--wage-payment-tape` examples.

## Handoff Notes

- Do not reuse `PublicSpotTender` for wages; do not ship
  `LaborWageTender::BankClaimsAndSpecie` in M17.
- Do not gate loan origination, bundle appraisal, worker asks, or spot — only
  the three named wage-funding/settlement sites.
- Do not touch the non-M3 `Agent.gold` branch of `fill_labor_pair`.
- Do not change `--labor-tape`.
- The refusal proof is the ABSENCE of trades and rows; there is no wage
  "default" state and no forced row for an unfunded hire.
- `ParAll` must be byte-identical to today on EVERY scenario; the golden
  constant does not move.
- The legal-tender scenario must be byte-identical to the base except for the
  wage tape's tender column — if it drifts, the media cap leaked into a
  decision it must not touch.
- Pin the refusal-control expected totals (credit issued 8, retired 8, zero
  defaults of `FiatCredit` debts) during implementation; if the run disagrees,
  investigate before weakening any assertion — a divergence means either the
  gate leaked or loan origination was accidentally coupled to the tender.

---

## Appendix: residual gaps registered during the 2026-06-11 review (not M17)

Recorded here so they are not lost; none block M17.

1. **concerns2 Option B3 remains open.** Credit-channel Cantillon receipts are
   tagged (B1, `88dcc10`), but no invariant asserts early > late receiver
   real-wealth delta in a CREDIT scenario
   (`cantillon_early_receivers_gain_under_credit_expansion` does not exist;
   invariant #6 still runs the fiscal scenarios only). Candidate companion
   work for a metrics-flavored milestone.
2. **Bank-claim wage tender** — the M14-style fourth variant on the wage
   surface, on a suspended-redemption base where an employer holds an
   unredeemable claim; deliberately excluded from M17. NOTE for that
   milestone: M17's `SetLaborWageTender` deliberately does NOT revalidate or
   cancel live hire orders on a mid-run policy change (they rest until TTL;
   the settlement media guard blocks unfundable fills, and a unit test pins
   the resting semantics). Cancellation-on-change — the `SetPublicSpotTender`
   / `cancel_changed_live_quotes` precedent — was implemented and then
   removed during M17 review by three-reviewer consensus, since no M17
   scenario flips tender mid-run. A bank-claim wage milestone built on the
   M13–M15 bases WILL flip tender at tick 4, so it must revisit this:
   either adopt cancel-on-unfundable there or prove no hire order can be
   live at its event tick.
3. **Tax receivability** — the remaining named tender-adjacent surface; needs
   a fiscal levy mechanism that does not exist yet (a state that demands
   payment is new machinery, unlike the policy gates of M11–M17).
4. **Endogenous depositor-panic / bank-closure reactions** (plan.md later
   phases).
5. **Combined emerged-gold bank+fiat crisis scenario** (plan.md later phases).
6. **Runtime V2→M3 bridge** — replace the static M6-promotion-tick seed with a
   live handoff (plan.md later phases).
7. **Population scaling + `export-serde`** (deferred since M4).
8. **Concern 5 cleanups** (concerns.md): unbounded
   `Society::{trades, loan_trades, labor_trades}` growth, `DebtId(0)` proxy
   stamps, O(N²) `aggregate_input_goods`, per-tick provisioning recompute —
   low priority, unchanged.
