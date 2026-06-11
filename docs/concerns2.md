# praxsim — M3 post-implementation concerns (round 2)

A living record of two correctness / economic-fidelity concerns found by review AFTER
M3 was committed (M3 phases 1–4b: `de8a966`, `32790be`, `bcbd4be`, `5fa1ab0`,
`09ac06b`). Companion to `concerns.md` (the M2/M2.5 round). Both concerns were verified
against the committed code. Neither breaks the 11 M3 invariants, but both contradict
explicit `impl-05.md` rules.

Status summary:
- **Concern A — fiat-credit repayment can report credit retired without retiring fiat.**
  RESOLVED in `88dcc10` via **Option A with partial fiat repayment** (chosen by the
  user). `settle_fiat_debt_m3` now draws the borrower's public fiat only
  (`public_fiat` + `debit_fiat_for_repayment`); specie never retires fiat-credit
  principal, so a specie-only borrower defaults and the created fiat persists as the
  inflation overhang. `credit_retired == fiat actually returned`. The locking test was
  replaced with `fiat_credit_repayment_with_only_specie_defaults`, plus a new
  `fiat_credit_partial_fiat_repayment_retires_only_returned_fiat`.
- **Concern B — bank/issuer credit first-receivers are not tagged on the Cantillon
  receipt tape.** RESOLVED in `88dcc10` via **B1** (chosen by the user; B3 deferred to
  the metrics milestone). `record_credit_cantillon_receipts` appends a receipt for every
  `BankFiduciary`/`FiatCredit` loan trade after `post_loan_orders_m3`
  (agent = borrower, amount = `trade.present`, source = `trade.funding`). New tests
  `bank_credit_first_receiver_is_tagged_on_receipt_tape` and
  `fiat_credit_first_receiver_is_tagged_on_receipt_tape`. The golden hash moved (the
  fiat-credit boom now populates early/late receiver deltas; the rest of the series is
  byte-identical) and its constant was updated.

Neither fires destructively in the headline scenario: `fiat-credit-expansion` busts via
DEFAULT (so `credit_retired` is 0 there — Concern A's path does not execute), and
invariant #6 (`cantillon_early_receivers_gain_real_wealth_vs_late`) runs the FISCAL
scenarios (`cantillon-isolation` / `fiat-fiscal-cantillon`), so Concern B's missing
credit-channel receipts do not fail it. The committed M3 result stands; these are
residue worth fixing.

---

## Concern A — fiat-credit repayment retires credit principal even when no fiat leaves circulation

### The issue

`settle_fiat_debt_m3` (`praxsim-core/src/timemarket.rs:1346-1405`):

- `timemarket.rs:1360` — `payment = owed.min(spendable_total_with_claim_limits(borrower,
  &[]))`. Repayment is drawn from ALL non-claim spendable money, i.e. **specie OR fiat**.
- `timemarket.rs:1373-1380` — the payment is debited and `absorb_issuer_payment(&composition)`
  returns `fiat_retired` = only the FIAT portion actually present in the payment (the
  specie portion is routed to `issuer_gold_vault`).
- `timemarket.rs:1384-1390` — `retire_credit_principal(principal_retired)` reduces the
  issuer's `fiat_credit_outstanding` by `principal_retired = min(principal_left, payment)`
  — i.e. by the FULL payment, regardless of how much fiat was actually retired.
- `timemarket.rs:1402` — `summary.credit_retired += credit_retired` (which equals
  `principal_retired`, not `fiat_retired`).

Net: if the borrower repays a fiat-credit debt with specie, the specie goes to the
issuer vault, the **created fiat stays in circulation**, but `fiat_credit_outstanding`
drops to 0 and the M3 record's `credit_retired` reports the full principal as retired.

### Locked in by a test

`fiat_credit_repayment_can_use_public_specie` (`timemarket.rs:2798-2839`) constructs
exactly this: borrower (AgentId 2) holds `Gold(1)` specie; the created `Gold(1)` fiat is
held by a different agent (AgentId 3). After settlement it asserts:

- `summary.credit_retired == Gold(1)`
- `money.snapshot().public_specie == Gold::ZERO`
- `money.snapshot().public_fiat == Gold(1)`   ← created fiat still circulating
- `money.base.issuer_gold_vault == Gold(1)`   ← specie vaulted instead
- `issuers[0].fiat_credit_outstanding == Gold::ZERO`

So the test enshrines "credit reported retired while the fiat it created keeps
circulating."

### Why it is wrong

`impl-05.md` §"Debt Settlement and Retirement" (Fiat credit) requires: "retire fiat
principal first; reduce issuer credit outstanding." The pinned M3 rule is "only
repayment retires created credit." The intent is the symmetric bust-side contraction of
the Austrian cycle: credit-created money expands TMS on the boom and must contract on
repayment. The current code lets `credit_retired` (the metric that stands for bust-side
contraction) move without any fiat actually leaving circulation. It also leaves the
issuer holding specie reserves against fiat that has no offsetting loan — an "orphaned
fiat" state.

### Reachability

In the live `fiat-credit-expansion` scenario the boom fiat is never repaid — it defaults
(trace shows `credit_retired == 0` every tick, `debts_defaulted` rising). So today the
only thing exercising this path is the unit test. It would bite a scenario where a
fiat-credit borrower spends the created fiat, earns specie, and repays in specie before
maturity.

### Options

- **Option A — repay fiat-credit in fiat only (most spec-faithful).** Draw the
  borrower's FIAT first; `credit_retired == fiat_retired` always. If the borrower lacks
  the created fiat, the principal cannot be retired and the debt DEFAULTS (bad debt,
  money stock unchanged per the pinned rule, fiat overhang persists as permanent
  inflation — itself an economically correct outcome). Matches "retire the fiat
  principal" + the pinned default rule. REVERSES `fiat_credit_repayment_can_use_public_specie`
  (specie no longer settles a fiat-credit debt).
  - Pro: cleanest symmetry; `credit_retired` is honest; no orphaned-fiat state.
  - Con: harsher than real life (real loans are repayable in any money); a borrower who
    legitimately earned specie cannot voluntarily repay and is pushed to default.

- **Option B — allow specie, make the metric honest.** Keep specie repayment, but set
  `credit_retired = fiat_retired` (cap at principal). Specie still vaults; the unretired
  remainder of `fiat_credit_outstanding` stays until fiat is actually returned (or the
  debt later defaults). Stops over-reporting bust-side contraction without forcing a
  default.
  - Pro: borrowers may still repay with any money; metric no longer lies.
  - Con: leaves a "debt paid in value but fiat_credit_outstanding > 0 and fiat still
    circulating" state to define — is the debt Settled or partially Open? Needs an
    explicit rule for the specie portion (interest? over-collateral? principal that does
    not retire credit?).

- **Option C — force-retire the created fiat from circulation on any repayment.** On
  repayment, destroy fiat equal to `principal_retired` wherever it is held, vault any
  specie paid. Most aggressive.
  - Pro: TMS always contracts by the principal on repayment (perfect symmetry).
  - Con: economically incoherent in this model — it claws money back from third-party
    holders who are not party to the loan, violating "all money is held by named agents
    who chose to hold it." Reject.

- **Option D — split: retire fiat up to the borrower's fiat holdings; treat the specie
  remainder as non-retiring.** Hybrid of A/B: draw fiat first (retires that much fiat +
  credit), then allow specie to cover any residual DUE beyond principal (interest) but
  never to retire principal/credit. `credit_retired == fiat_retired` holds; principal is
  retired only by returned fiat; a borrower with insufficient fiat partially retires and
  the rest defaults.
  - Pro: honest metric + lets specie pay interest; principal still only retires via fiat.
  - Con: more moving parts; needs the due = principal + interest split to be explicit.

**Recommendation: Option A** (or D if voluntary specie repayment of interest matters).
It is the simplest rule that keeps `credit_retired` an honest measure of bust-side money
contraction and preserves the boom/bust symmetry the M3 milestone exists to demonstrate.
Whichever is chosen, the fix must update or replace `fiat_credit_repayment_can_use_public_specie`
to assert the new contract, and add a test that `credit_retired == fiat_retired` for the
specie path.

---

## Concern B — bank/issuer credit first-receivers are not recorded on the Cantillon receipt tape

### The issue

New money created by credit reaches named borrowers but is not tagged as first-receiver
flow:

- `apply_bank_fiduciary_loan` (`timemarket.rs:1093-1118`) issues a demand claim to the
  borrower at `timemarket.rs:1106` (`issue_demand_claim`).
- `apply_issuer_fiat_credit_loan` (`timemarket.rs:1120-1149`) credits fiat to the
  borrower at `timemarket.rs:1133` (`credit_fiat`).
- Neither appends to `cantillon_receipts`. The ONLY append site is the fiscal-fiat path,
  `society.rs:720-721` (`self.cantillon_receipts.extend(CantillonRouter::receipts(...))`).
- `cantillon_cohort_wealth_deltas` (`society.rs:2599+`) computes early-vs-late cohorts by
  reading ONLY `cantillon_receipts` (`society.rs:2603/2611/2623`).

So bank-created demand claims and issuer fiat-credit reach named first-receiver borrowers
(the borrowers whose loan orders cross the bank/issuer lend orders), but those receipts
are invisible to cohort/redistribution reporting. Only the fiscal channel is tagged.

The data model already supports the fix: `CantillonReceipt { tick, agent, amount, source:
CreditSource }` (`cantillon.rs`), and `CreditSource` already has `BankFiduciary(BankId)`
and `FiatCredit(IssuerId)` variants — the struct was designed to carry credit-channel
receipts; only the wiring is missing.

### Why it is wrong

`impl-05.md` §5 "New Money Enters Through Named Receivers" is explicit: "First receivers
are tagged so later reports can compare early vs late receiver outcomes," with examples:

- "bank-created demand claims credited to borrowers who clear against bank lend orders";
- "fiat credit lines credited to borrowers when loan trades clear."

Both are required to be tagged; today only fiscal fiat is.

### Reachability / impact

Invariant #6 runs the fiscal scenarios, so it still passes. But for any credit scenario
(`fractional-reserve`, `suspension-of-convertibility`, `fiat-credit-expansion`) the
`early_receiver_wealth_delta` / `late_receiver_wealth_delta` fields cannot reflect the
credit-channel first-receivers — precisely the early-receiver capitalists whose
Cantillon gain during the boom is a core M3 story. The redistribution from credit
expansion is currently unreported.

### Options

- **Option B1 — append credit receipts at the loan-clear site (recommended).** When a
  bank/issuer credit loan trade clears (the place where `bank_credit_issued` /
  `fiat_credit_issued` are tallied, `society.rs:474-478`, driven by `LoanTrade`s with
  `CreditSource::BankFiduciary` / `FiatCredit`), append a `CantillonReceipt { tick,
  agent: borrower, amount: principal, source: <that CreditSource> }`. The receipt tape
  then carries all three channels; cohort deltas automatically include credit
  first-receivers.
  - Pro: minimal, matches the existing fiscal pattern; uses data the loan trades already
    carry; no new state.
  - Con: must use the borrower (not the lender bank/issuer) as `agent`, and the loan
    principal (not the due) as `amount`, to match the fiscal semantics.

- **Option B2 — same tagging, but keep it reporting-only and do NOT feed invariant #6.**
  Append the receipts for the `--money-tape` / cohort reports, but leave invariant #6
  asserting against the fiscal scenarios only (as today), so the golden/threshold of #6
  is unchanged.
  - Pro: zero risk to the committed invariant suite; pure reporting enrichment.
  - Con: the credit-channel cohort effect remains unasserted (documented, not tested).

- **Option B3 — tag credit receipts AND add a credit-channel cohort assertion.** B1 plus
  a new invariant (or an extension of #6) asserting early > late receiver real-wealth
  delta in `fiat-credit-expansion` from the now-populated tape.
  - Pro: actually proves credit-channel Cantillon redistribution (the boom's
    early-receiver capitalist gain), closing the §5 intent end-to-end.
  - Con: needs the credit scenario tuned so the cohort delta is a robust positive sign
    (extra tuning, like the M3 scenario sizing mandate).

**Recommendation: Option B1 now (mechanical, no design choice), and B3 as a follow-up if
we want the credit-channel redistribution proven by a test rather than only reported.**

### Acceptance tests to add

- `bank_credit_first_receiver_is_tagged_on_receipt_tape` — a `fractional-reserve` run
  appends a `CantillonReceipt` with `source == BankFiduciary(..)` for the borrower.
- `fiat_credit_first_receiver_is_tagged_on_receipt_tape` — a `fiat-credit-expansion` run
  appends a `CantillonReceipt` with `source == FiatCredit(..)` for the borrower.
- (B3 only) `cantillon_early_receivers_gain_under_credit_expansion` — early > late
  receiver real-basket delta in `fiat-credit-expansion`.
