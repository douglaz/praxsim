# Implementation Spec 05: M3 Banking, Fiat, Cantillon Routing, and ABCT Invariants

## Status

This is the next milestone after `impl-04.md`.

Current source truth:

- M0 through M2.5 are implemented and committed in `~/p/praxsim`.
- Latest relevant commits:
  - `b54f59d` fixed M2 project valuation, input accounting, proxy/scenario hardening.
  - `6e783ec` implemented M2.5 ordinal project-bundle appraisal.
  - `e75d946` updated the crate README for M2.5.
- `concerns.md` says M2.5 is implemented and the next open future work is M3 banking/fiat/ABCT.
- `plan.md` defines M3 as `BaseLedger`, `ClaimsLedger`, `bank.rs`, `issuer.rs`, `cantillon.rs`, the regime ladder, fiat-credit and fiat-fiscal scenarios, shadow-counterfactual ABCT benchmarks, and invariant tests.

Current code shape:

- `Society` still treats `Agent.gold` as the spendable money balance used by spot, labor, and loan books.
- Existing M2.5 order books mutate `Agent.gold` directly in several places.
- There is no `ledger.rs`, `bank.rs`, `issuer.rs`, or `cantillon.rs`.
- `money.rs` only contains `DesignatedMoney`.
- `ScenarioKind` has `AutarkyM0`, `MarketM1`, and `MarketM2`.
- `M2Record` records sound-money time-market and capital metrics, including `natural_rate_proxy_bps`, `market_rate_bps`, and `rate_gap_bps`.
- M2.5 project funding is sound commodity credit only: no claims, fiat, bank balance sheet, or fiduciary media.

Therefore M3 must introduce new monetary machinery without breaking existing M0-M2.5 scenarios.

## Goal

Implement the first full monetary-regime milestone:

1. Separate physical base money, demand claims, fiat base, bank reserves, and spendable money snapshots.
2. Add banks that can distinguish commodity credit from circulation credit.
3. Add an issuer that can print/route fiat base for fiscal/Cantillon scenarios.
4. Add regime events for sound gold, fractional reserve, suspended convertibility, and fiat.
5. Route new money/claims to named first receivers who then spend through the existing order books.
6. Add bank/issuer credit to the loan phase after the organic proxy snapshot.
7. Add the shadow counterfactual benchmark used by ABCT invariants.
8. Add M3 scenarios that show:
   - sound money has no cycle;
   - commodity credit alone is cycle-neutral;
   - fiduciary/circulation credit opens a rate gap;
   - stopping expansion reveals malinvestment and consumes capital;
   - fiscal fiat injection creates Cantillon redistribution without forcing a bust.

The acceptance test is not a single output row. It is the invariant suite proving the causal chain from actual ledgers, actual loan trades, actual project starts, actual realized sales/defaults/abandonments, and actual agent-level wealth changes.

## Non-Goals

Do not add these in M3:

- Endogenous Mengerian money emergence. Gold and fiat/claims are still designated money forms.
- Floating exchange rates between gold, claims, and fiat. M3 treats accepted money forms at par for spendability unless an explicit convertibility test says otherwise.
- General JSON export or M4 metrics surfaces.
- Parameter sweeps.
- Gini/Lorenz dashboards.
- A global market-rate setter.
- A global project-start trigger.
- A CPI-fed decision rule.
- A central planner that allocates production structure.

M3 may add report columns needed by invariants, but rich quantitative instrumentation belongs to M4.

## Design Commitments

### 1. Existing Sound-Money Scenarios Stay Stable

M0, M1, M2, and M2.5 must continue to run with the same economic semantics.

Allowed changes:

- Extra report columns for M3 scenarios.
- Internal money-transfer helpers.
- Internal ledger reconciliation checks.

Not allowed:

- Breaking existing `roundabout-capital`, `borrow-to-build`, or `sound-money-100pct` acceptance tests.
- Turning M2 commodity-credit loan trades into claim-created credit.
- Letting M2 decisions depend on M3 metrics.

### 2. Claims and Fiat Are Money Composition, Not a New Utility Model

Agents still rank wants over goods and money quantities ordinally.

The M3 question is what a spendable money unit consists of:

- specie held by the public;
- demand claims held by the public;
- fiat held by the public.

The existing reservation price/rank-walk machinery should continue to see a spendable money quantity. The ledger tracks composition and reconciliation underneath.

### 3. Ledgers Are Authoritative for M3 Scenarios

For M3 scenarios, `BaseLedger` and `ClaimsLedger` are the source of truth for money composition.

Because current code uses `Agent.gold` throughout order books, M3 may keep `Agent.gold` as a compatibility cache for total spendable money. If so:

- Every monetary mutation in M3 must go through ledger-aware helper functions.
- After each helper call, `Agent.gold` must equal the agent's derived spendable total.
- Direct mutation of `Agent.gold` in M3 paths is forbidden except inside those helpers.
- A follow-up cleanup may rename `Agent.gold`; M3 does not need to do that rename if it would distract from the monetary mechanics.

### 4. Commodity Credit and Circulation Credit Must Be Distinct

Commodity credit:

- Transfers existing saved money from a lender/saver to a borrower.
- Creates a debt contract.
- Does not increase demand claims, fiat base, or TMS.

Circulation credit:

- Creates new spendable demand claims or fiat credit as a loan.
- Creates a debt contract.
- Raises spendable money while outstanding.
- Retires the created portion when repaid or written down according to the scenario rule.

This distinction must be visible in types, records, tests, and tapes.

### 5. New Money Enters Through Named Receivers

All newly created money or claims must be credited to named agents, not to an aggregate bucket.

First receivers are tagged so later reports can compare early vs late receiver outcomes.

Examples:

- bank-created demand claims credited to borrowers who clear against bank lend orders;
- issuer-created fiat credited to contractors, named agents, or helicopter recipients;
- fiat credit lines credited to borrowers when loan trades clear.

Those agents then spend through the same spot/labor/loan books as everyone else.

### 6. Bank or Issuer Quotes Are Orders, Not a Cleared Rate

Bank/issuer credit enters as lender-side orders with explicit quote limits.

The quote may be scenario policy, but it does not set a market-clearing rate. It can fail to fill if no borrower accepts it. The realized market rate remains the rate on actual cleared loan trades.

### 7. The Shadow Counterfactual Is Metrics-Only

The shadow counterfactual is authoritative for ABCT invariant assertions.

It must never feed decisions in the live simulation.

The shadow run:

- uses the same scenario seed and non-money events;
- disables bank-created circulation credit and fiat credit/fiscal injection;
- preserves sound commodity-credit behavior;
- records the clean natural-rate series and capital structure series;
- is used only in tests/reports.

### 8. Keep Pure `std`

Do not add dependencies.

Continue to avoid `HashMap` in core deterministic paths. Use sorted `Vec`s or `BTreeMap`s where keyed lookup is needed.

Use integer arithmetic for money and ratios:

- `Gold(u64)` for money quantities;
- basis points for reserve ratios and policy spreads;
- integer basis-point rates in reports.

No `f64`, `powf`, or floating reserve ratios in M3 core.

## M3 Architecture Overview

Add these modules:

- `ledger.rs`: base ledger, claims ledger, money balances, reconciliation.
- `bank.rs`: bank state, reserve policy, bank lend-order capacity, repayment retirement.
- `issuer.rs`: fiat base issuance/retirement and fiscal/credit issuance plans.
- `cantillon.rs`: first-receiver routing and cohort tagging.
- `shadow.rs`: credit-disabled replay helpers for invariant tests.

Extend these modules:

- `money.rs`: regime enum and spendable-money helpers.
- `timemarket.rs`: lender party and funding-source metadata.
- `society.rs`: M3 tick loop and ledger-aware money transfers.
- `scenario.rs`: M3 scenario kinds, bank/issuer configs, money events.
- `record.rs`: M3 record fields.
- `report.rs`: M3 table/csv rendering plus optional money/bank tapes.
- `metrics.rs`: read-only M3 measurements and shadow comparison helpers.

Add tests:

- `praxsim-core/tests/m3_invariants.rs`
- Unit tests in `ledger.rs`, `bank.rs`, `issuer.rs`, `cantillon.rs`, and `shadow.rs`.

## Data Model

### Money Regime

Extend `money.rs`.

Recommended types:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Regime {
    SoundGold,
    FractionalConvertible,
    SuspendedConvertibility,
    Fiat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReserveRatioBps(pub u16);

impl ReserveRatioBps {
    pub const FULL: Self = Self(10_000);
}
```

Rules:

- `SoundGold`: no fiduciary issuance and no fiat issuance.
- `FractionalConvertible`: demand claims may exceed reserves up to bank policy; redemption is conceptually open.
- `SuspendedConvertibility`: redemption is off; bank issuance can continue under scenario limits.
- `Fiat`: fiat base issuance is allowed; bank demand claims may still exist, but fiat base is no longer a gold claim.

### Ledger IDs

Use small typed IDs.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BankId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct IssuerId(pub u32);
```

Put shared IDs in a neutral module if import cycles appear.

### Money Balances

M3 needs per-agent composition under the existing total-money view.

Recommended internal representation in `ledger.rs`:

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentMoneyBalance {
    pub agent: AgentId,
    pub public_specie: Gold,
    pub public_fiat: Gold,
    pub demand_claims: Vec<(BankId, Gold)>,
}
```

Derived:

```rust
impl AgentMoneyBalance {
    pub fn spendable_total(&self) -> Gold;
}
```

For deterministic transfers, keep `demand_claims` sorted by `BankId`.

### Base Ledger

Recommended:

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseLedger {
    pub commodity_base: Gold,
    pub fiat_base: Gold,
    pub issuer_gold_vault: Gold,
    pub issuer_fiat_unissued: Gold,
}
```

`commodity_base` is the fixed physical gold base for a scenario, except explicit mining events if later added.

In M3 built-ins, no mining is needed.

Derived commodity reconciliation:

```text
public_specie + bank_reserves + issuer_gold_vault == commodity_base
```

Derived fiat reconciliation:

```text
public_fiat + bank_fiat_reserves + issuer_fiat_unissued_or_retired == fiat_base
```

If no issuer vault accounting is needed for the first slice, keep `issuer_gold_vault = 0` and assert the remaining equality exactly.

### Claims Ledger

Recommended:

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClaimsLedger {
    pub demand_claims: Gold,
    pub fiduciary: Gold,
    pub time_deposits: Gold,
}
```

`demand_claims` is the total outstanding spendable bank claim held by non-bank agents.

`fiduciary` is the unbacked portion of demand claims:

```text
fiduciary = max(0, demand_claims - bank_reserves_backing_claims)
```

It may be stored as an explicit counter for auditability, but every tick must assert it equals the derived value.

`time_deposits` are credit instruments and excluded from TMS unless a later scenario explicitly makes them demand-redeemable. Do not include time deposits in M3 TMS.

### Money Stock Snapshot

`MoneyStock` is derived and read-only.

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MoneyStock {
    pub public_specie: Gold,
    pub public_fiat: Gold,
    pub demand_claims: Gold,
    pub bank_reserves: Gold,
    pub fiduciary: Gold,
    pub time_deposits: Gold,
}

impl MoneyStock {
    pub fn tms(&self) -> Gold {
        self.public_specie
            .saturating_add(self.public_fiat)
            .saturating_add(self.demand_claims)
    }
}
```

Bank reserves are reported but excluded from TMS while backing claims.

### Bank

Recommended `bank.rs`:

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bank {
    pub id: BankId,
    pub name: &'static str,
    pub reserves: Gold,
    pub demand_deposits: Gold,
    pub time_deposits: Gold,
    pub loans_outstanding: Gold,
    pub fiduciary_issued: Gold,
    pub reserve_ratio_bps: ReserveRatioBps,
    pub convertible: bool,
    pub policy: BankPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankPolicy {
    pub max_new_fiduciary_per_tick: Gold,
    pub loan_present: Gold,
    pub loan_horizon: u8,
    pub loan_future_due: Gold,
    pub enabled: bool,
}
```

Rules:

- 100% reserve banks cannot create fiduciary media.
- A bank can post fiduciary lend orders only when:
  - the current regime permits it;
  - `policy.enabled == true`;
  - issuance capacity remains for the tick;
  - reserve-ratio constraints are satisfied if convertible.
- A bank-created loan does not debit existing public specie.
- It credits the borrower with a demand claim or fiat credit, creates a debt payable to the bank/issuer, and records the funding source.
- Repayment retires the created portion first, then books any residual as bank income if modeled. For M3, retirement of the created money is the key behavior.

### Issuer

Recommended `issuer.rs`:

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issuer {
    pub id: IssuerId,
    pub fiat_issued: Gold,
    pub fiat_retired: Gold,
    pub policy: IssuerPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssuerPolicy {
    pub fiscal_enabled: bool,
    pub credit_enabled: bool,
    pub max_fiscal_issue_per_tick: Gold,
    pub max_credit_issue_per_tick: Gold,
    pub loan_present: Gold,
    pub loan_horizon: u8,
    pub loan_future_due: Gold,
}
```

Rules:

- Fiscal issuance credits fiat directly to recipients, without debt.
- Fiat credit issuance enters as loan-market lend orders and creates borrower debt.
- Repayment of fiat credit retires the fiat principal created for that loan, at minimum. The first M3 implementation may treat interest as issuer income or retire it too; choose one and document it in tests.
- Fiscal issuance should not by itself create bank-loan suppression or a forced bust.

### Cantillon Router

Recommended `cantillon.rs`:

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CantillonRoute {
    Agents(Vec<AgentId>),
    Sector(CantillonSector),
    Helicopter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CantillonSector {
    Capitalists,
    Households,
    Workers,
    Consumers,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CantillonReceipt {
    pub tick: Tick,
    pub agent: AgentId,
    pub amount: Gold,
    pub source: CreditSource,
}
```

The router returns explicit `(AgentId, Gold)` credits. It must not alter prices or wealth metrics directly.

Receipt tags are used later to compute early/late receiver cohorts.

### Credit Source and Loan Parties

Separate the reason for a loan from the source of funding.

Existing:

- `LoanPurpose::Consumption`
- `LoanPurpose::ProjectFunding(ProjectPlanId)`

Add:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreditSource {
    Commodity,
    BankFiduciary(BankId),
    FiatCredit(IssuerId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CreditLender {
    Agent(AgentId),
    Bank(BankId),
    Issuer(IssuerId),
}
```

Extend:

- `LoanOrder`
- `LoanTrade`
- `DebtContract`

Recommended fields:

```rust
pub lender: CreditLender
pub funding: CreditSource
```

For existing commodity-credit loans:

- `lender = CreditLender::Agent(agent_id)`
- `funding = CreditSource::Commodity`

For bank fiduciary loans:

- `lender = CreditLender::Bank(bank_id)`
- `funding = CreditSource::BankFiduciary(bank_id)`

For fiat credit:

- `lender = CreditLender::Issuer(issuer_id)`
- `funding = CreditSource::FiatCredit(issuer_id)`

Borrower remains an `AgentId` for M3.

## Ledger-Aware Money Transfers

Add a small set of helpers and make M3 use them everywhere.

Recommended API:

```rust
pub struct MoneySystem {
    pub base: BaseLedger,
    pub claims: ClaimsLedger,
    pub balances: Vec<AgentMoneyBalance>,
}

impl MoneySystem {
    pub fn spendable_total(&self, agent: AgentId) -> Gold;
    pub fn credit_specie(&mut self, agent: AgentId, amount: Gold) -> Result<(), MoneyError>;
    pub fn credit_fiat(&mut self, agent: AgentId, amount: Gold) -> Result<(), MoneyError>;
    pub fn issue_demand_claim(
        &mut self,
        bank: BankId,
        agent: AgentId,
        amount: Gold,
        backed_by_reserves: Gold,
    ) -> Result<(), MoneyError>;
    pub fn transfer_spendable(
        &mut self,
        from: AgentId,
        to: AgentId,
        amount: Gold,
    ) -> Result<MoneyComposition, MoneyError>;
    pub fn debit_for_repayment(
        &mut self,
        from: AgentId,
        amount: Gold,
    ) -> Result<MoneyComposition, MoneyError>;
    pub fn snapshot(&self, banks: &[Bank]) -> MoneyStock;
    pub fn reconcile_agent_cache(&self, agents: &mut [Agent]);
    pub fn invariants_hold(&self, agents: &[Agent], banks: &[Bank]) -> bool;
}
```

`MoneyComposition` should record what was debited:

```rust
pub struct MoneyComposition {
    pub specie: Gold,
    pub fiat: Gold,
    pub claims: Vec<(BankId, Gold)>,
}
```

Deterministic debit order:

1. public fiat;
2. demand claims by ascending `BankId`;
3. public specie.

This is a simplification, but it is explicit and deterministic.

Transfers preserve composition:

- fiat paid by buyer becomes fiat held by seller;
- demand claim paid by buyer becomes the same bank claim held by seller;
- specie paid by buyer becomes specie held by seller.

Existing M2 scenarios can initialize all money as public specie and never exercise claim/fiat branches.

## M3 Tick Loop

Add `ScenarioKind::MarketM3` and a `step_m3`.

Do not overload `step_m2` with every M3 branch if it makes the code hard to audit. Prefer shared helpers for common phases and M3-only branches for money/credit phases.

Recommended phase order:

```text
tick(t):
  A. apply money/regime events
  B. route fiscal/base money via CantillonRouter
  C. settle due debts using ledger-aware transfer/retirement
  D. expire stale orders and clear reservations
  E. direct consumption/production
  F. mature and evaluate existing projects
  G. project planning, project funding, and labor market
  H. spot markets
  I. update expectations from realized spot trades
  J. loan phase:
       1. derive organic schedules
       2. freeze in-tick proxy before bank/issuer credit
       3. post ordinary commodity-credit lend/borrow orders
       4. post bank/issuer credit lend orders according to regime/policy
       5. clear loan book
       6. apply commodity transfers or credit origination per funding source
  K. record M3 metrics and assert invariants
```

Current M2 loan ordering posts saver lend orders, project-funding borrows, then ordinary borrows. M3 must preserve the proxy freeze point before policy credit enters.

Important:

- Bank/issuer lend orders must not be included in `natural_rate_proxy_bps`.
- Bank/issuer lend orders may be included in `market_rate_bps` if they clear.
- The authoritative ABCT gap is `shadow_natural_rate_bps - market_rate_bps`, not merely `natural_rate_proxy_bps - market_rate_bps`.

## Bank and Issuer Loan Clearing

The loan book currently assumes lender and borrower are agents.

M3 must refactor it enough to support non-agent lenders while keeping commodity-credit behavior intact.

Recommended approach:

1. Introduce `CreditLender`.
2. Keep borrower as `AgentId`.
3. For `CreditLender::Agent`, reserve and transfer existing spendable money.
4. For `CreditLender::Bank`, reserve issuance capacity, not agent gold.
5. For `CreditLender::Issuer`, reserve fiat credit capacity, not agent gold.
6. On fill:
   - commodity: transfer spendable from lender agent to borrower;
   - bank fiduciary: issue demand claim to borrower and create debt to bank;
   - fiat credit: issue fiat to borrower and create debt to issuer.

Do not bypass order matching. A bank quote becomes a loan only if a borrower order crosses it.

## Debt Settlement and Retirement

Debt settlement must branch by `CreditSource`.

Commodity:

- transfer spendable money from borrower to lender agent;
- mark debt settled if fully paid;
- no TMS change except composition transfer between agents.

Bank fiduciary:

- debit spendable money from borrower;
- retire the created fiduciary principal first;
- reduce `Bank.loans_outstanding`;
- reduce `ClaimsLedger.demand_claims` and `ClaimsLedger.fiduciary` by the retired created portion;
- handle any interest according to documented policy.

Fiat credit:

- debit spendable money from borrower;
- retire fiat principal first;
- reduce issuer credit outstanding;
- reduce `BaseLedger.fiat_base` or increase `Issuer.fiat_retired`, depending on chosen accounting;
- handle interest according to documented policy.

Default:

- conserve existing money;
- mark debt defaulted;
- if the debt was created credit, retire or write down the outstanding created portion according to a single explicit rule.

Recommended first rule:

- Default writes down the bank/issuer asset and retires the unredeemable created-money claim only if the claim is still held by the defaulting borrower. Otherwise, leave demand claims in circulation and record bank insolvency pressure.

If that is too much for M3, use a simpler rule:

- Default leaves money stock unchanged and records bad debt; repayment is what retires created credit.

Pick one rule and test it. The simpler rule is acceptable for first M3 if the ABCT scenario bust is driven by stopped issuance and project abandonment, not forced bank insolvency.

DECISION (pinned for this M3): use the SIMPLER rule. A default leaves total money
stock UNCHANGED and records bad debt; only repayment retires created credit (so the
M3 record's `credit_retired` moves on repayment, never on default). The ABCT bust is
driven by stopped issuance + project abandonment + capital consumption, NOT by forced
bank insolvency. Document this in the settlement tests.

## Scenario Events

Extend scenario events with money events.

Recommended enum:

```rust
pub enum MarketEventKind {
    DisableRecipe(RecipeId),
    SetRegime(Regime),
    SetReserveRatio { bank: BankId, ratio: ReserveRatioBps },
    SetBankConvertibility { bank: BankId, convertible: bool },
    SetBankCreditPolicy { bank: BankId, policy: BankPolicy },
    StopBankCredit { bank: BankId },
    FiatPrint { issuer: IssuerId, amount: Gold, route: CantillonRoute },
    SetIssuerPolicy { issuer: IssuerId, policy: IssuerPolicy },
    StopIssuerCredit { issuer: IssuerId },
}
```

Keep old `DisableRecipe` behavior.

Built-in scenarios can be hard-coded first. TOML scenario parsing can remain future work unless there is already parser infrastructure in this repo. Do not block M3 on external scenario files.

## Built-In M3 Scenarios

Add these scenario names.

Scenario sizing (REQUIRED — the M0–M2.5 lesson). Each scenario below is described by
trace, not exact value scales. Give every agent (and every bank/issuer policy) EXACT
values, then RUN and TUNE until the stated trace holds — do NOT weaken the trace
assertions. The assertions are deliberately direction/sequence-based (gap sign, event
ordering, presence of abandonment), not magnitudes, so size for the DIRECTION to be
robust. `fiat-credit-expansion` is the hardest: it must produce BOTH a boom (cheap
credit makes the M2.5 bundle appraisal accept more/longer projects) AND a bust (after
the stop the long projects cannot refinance, so they are abandoned and consume real
capital). Tune the boom and the bust as two SEPARATE sub-targets and budget the most
iteration there.

### `commodity-credit-neutral`

Purpose:

- Prove real savings/commodity credit alone is cycle-neutral.

Setup:

- Sound gold or 100% reserve.
- Bank may intermediate time deposits only, or use existing agent commodity credit.
- No fiduciary issuance.
- Projects may start and finish, but no correlated bust.

Expected trace:

- `fiduciary == 0` all ticks.
- TMS flat except ordinary transfers.
- No sustained positive shadow gap.
- No capital consumption from credit-cycle bust.

### `fractional-reserve`

Purpose:

- Show bank-created demand claims in a convertible fractional regime.

Setup:

- Start from a sound control-like society.
- At tick `t`, lower reserve ratio and enable bank fiduciary lend orders.
- Capitalist borrowers accept the bank's cheap present-money credit.

Expected trace:

- demand claims rise;
- fiduciary rises;
- bank-originated loan trades occur;
- `market_rate_bps < shadow_natural_rate_bps` for at least two active credit ticks;
- structure length increases during the boom.

### `suspension-of-convertibility`

Purpose:

- Show convertibility suspension widens the gap relative to fractional convertible banking.

Setup:

- Begin like `fractional-reserve`.
- Add event that sets `convertible = false` or regime `SuspendedConvertibility`.
- Increase bank credit capacity.

Expected trace:

- average or peak shadow gap after suspension is greater than before suspension;
- fiduciary rises faster after suspension;
- no global rate setter is used.

### `fiat-credit-expansion`

Purpose:

- Show the ABCT boom/bust chain under fiat or unbacked credit.

Setup:

- Issuer or bank posts cheap credit lend orders for capitalists.
- Credit runs for a defined boom window.
- `StopBankCredit` or `StopIssuerCredit` halts net issuance.
- Long project lines require continued funding; some projects become incomplete/unviable after stop.

Expected trace:

- credit expansion opens a positive shadow gap;
- project starts increase and structure length rises during boom;
- after stop, market rates move toward the shadow natural rate;
- at least one long project is abandoned;
- `capital_labor_consumed` or `capital_goods_consumed` rises;
- fiduciary/fiat credit stops rising and contracts or bad debt appears, according to settlement/default policy.

### `fiat-fiscal-cantillon`

Purpose:

- Isolate fiat base printing as a redistribution channel without forcing ABCT bust.

Setup:

- Issuer prints fiat to contractors, named agents, or helicopter recipients.
- No bank/issuer cheap credit lend orders.
- Recipients spend into normal spot/labor markets.

Expected trace:

- public fiat and TMS rise;
- early receivers spend before late receivers;
- relative prices and real wealth change by cohort;
- no required sustained positive loan-market shadow gap;
- no forced bust/capital consumption.

### `cantillon-isolation`

Purpose:

- Minimal first-receiver redistribution test.

Setup:

- One narrow fiat injection to named agents.
- No credit expansion.
- Enough consumers/producers for spot trades after receipt.

Expected trace:

- receipt tape shows named first receivers;
- early receiver real basket position improves relative to late receivers;
- no bust phase is required.

## Long Project Line for Bust Scenarios

M3 probably needs one scenario-specific long project line.

Recommended:

```rust
pub fn credit_boom_long_line() -> ProjectLine {
    ProjectLine {
        id: ProjectLineId(4),
        name: "CreditBoomLongTrap",
        input_goods: Vec::new(),
        required_labor: 6,
        period_len: 8,
        output_good: FOOD,
        output_qty: 20,
        salvage_bps: 1000,
    }
}
```

Tune values in implementation. The line needs to satisfy:

- attractive under cheap bank/fiat credit during the boom;
- hard to complete after credit stops;
- abandoned projects consume real labor/goods;
- sound-money controls do not start the same cluster.

Keep this line scenario-specific so M2.5 tests do not shift.

## M3 Records and Tapes

Add `M3Record` instead of overloading `M2Record` if that keeps old output stable.

Recommended:

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct M3Record {
    pub m2: M2Record,
    pub regime: Regime,
    pub public_specie: Gold,
    pub public_fiat: Gold,
    pub demand_claims: Gold,
    pub bank_reserves: Gold,
    pub fiduciary: Gold,
    pub time_deposits: Gold,
    pub tms: Gold,
    pub bank_credit_issued: Gold,
    pub fiat_credit_issued: Gold,
    pub fiat_fiscal_issued: Gold,
    pub credit_retired: Gold,
    pub bank_loan_trades: u32,
    pub fiat_loan_trades: u32,
    pub shadow_natural_rate_bps: Option<i64>,
    pub shadow_rate_gap_bps: Option<i64>,
    pub boom_projects_started: u32,
    pub bust_abandoned_projects: u32,
    pub early_receiver_wealth_delta: i64,
    pub late_receiver_wealth_delta: i64,
}
```

`M3Record` may wrap or flatten `M2Record`; choose what makes renderers clean.

Add tapes:

- `--money-tape`: fiat/claim/specie credits/debits with source and route.
- `--bank-tape`: bank balance sheet snapshots per tick.
- Existing `--loan-tape` should include `funding` and lender party.

If adding new CLI flags is too much for first implementation, make sure tests can inspect equivalent public fields directly.

## Shadow Counterfactual

Add `shadow.rs`.

Recommended API:

```rust
pub struct ShadowSeries {
    pub natural_rate_bps: Vec<Option<i64>>,
    pub structure_length_ticks_x100: Vec<u64>,
}

pub fn run_credit_disabled_shadow(scenario: &MarketScenario) -> ShadowSeries;
```

Rules:

- Clone the scenario.
- Remove or neutralize:
  - bank fiduciary lend orders;
  - issuer fiat credit;
  - fiat fiscal printing;
  - reserve-ratio drops that only exist to enable issuance.
- Preserve:
  - agents;
  - ordinary commodity-credit behavior;
  - direct production;
  - spot/factor markets;
  - project lines unless they are explicitly M3-only policy artifacts. Prefer preserving project lines and letting lack of cheap credit stop them.
- Run deterministically for the same period count.
- Return per-tick organic rate/structure series.

Do not store shadow results inside live `Society` decisions.

Tests should scan source files to prevent `shadow` imports in decision modules except record-building/reporting/test helpers.

## Invariants

Create `praxsim-core/tests/m3_invariants.rs`.

### 1. `money_ledgers_reconcile_every_tick`

For every M3 built-in scenario and tick:

- `sum(agent.money public specie) + sum(bank.reserves) + issuer_gold_vault == commodity_base`
- `sum(agent public fiat) + bank_fiat_reserves + issuer_retired_or_vault == fiat_base`
- `sum(agent demand claims) == ClaimsLedger.demand_claims`
- `ClaimsLedger.fiduciary <= ClaimsLedger.demand_claims`
- stored fiduciary equals derived unbacked claims
- `MoneyStock.tms() == public_specie + public_fiat + demand_claims`
- `Agent.gold == MoneySystem.spendable_total(agent)` if compatibility cache is kept

### 2. `sound_money_has_no_cycle`

Run `sound-money-100pct`.

Assert:

- `fiduciary == 0`
- `public_fiat == 0`
- no sustained positive gap against the shadow counterfactual
- `capital_labor_consumed == 0`
- `capital_goods_consumed == 0`
- no bust phase

### 3. `commodity_credit_is_cycle_neutral`

Run `commodity-credit-neutral`.

Assert:

- commodity-credit loan trades may occur;
- bank/issuer created credit is zero;
- fiduciary is flat zero;
- no sustained positive shadow gap;
- no credit-cycle bust.

### 4. `fiduciary_expansion_opens_a_rate_gap`

Run `fractional-reserve`.

Assert:

- bank-originated fiduciary loan trades occur;
- demand claims rise;
- fiduciary rises;
- for at least two active credit ticks, `shadow_rate_gap_bps > 0`;
- the gap is measured against the shadow counterfactual, not only the contaminated live proxy.

### 5. `expansion_then_stop_busts_and_consumes_capital`

Run `fiat-credit-expansion`.

Assert the chain in order:

1. created credit rises;
2. shadow gap opens;
3. structure length rises above the sound/shadow baseline;
4. stop event occurs;
5. at least one long project is abandoned;
6. capital labor or goods consumed rises;
7. credit stops rising and either retires through repayment or bad debt is recorded.

Do not assert exact magnitudes except integer conservation.

### 6. `cantillon_early_receivers_gain_real_wealth_vs_late`

Run `cantillon-isolation` or `fiat-fiscal-cantillon`.

Assert:

- receipt tape has early receivers;
- early receivers spend after receipt;
- early receiver real basket wealth delta exceeds late receiver delta by the test's chosen basket valuation;
- the metric is computed from realized prices, not a CPI formula fed back into decisions.

### 7. `fiat_fiscal_injection_does_not_force_bust`

Run `fiat-fiscal-cantillon`.

Assert:

- fiat base/TMS rises;
- no bank/issuer credit lend orders clear;
- no sustained positive shadow loan gap is required;
- no forced project bust/capital consumption occurs solely because fiscal fiat was printed.

### 8. `calculation_degrades_under_fiat_credit`

Run `fiat-credit-expansion` and a shadow/sound control.

Compute project forecast error:

```text
abs(expected_revenue - realized_revenue)
```

Aggregate only from actual projects that reached sale/abandonment.

Assert:

- fiat-credit run error exceeds sound control error.

Do not feed this metric into decisions.

### 9. `hard_vs_soft_money`

Compare a gold control to a fiat fiscal or fiat credit run.

Assert:

- fiat run spendable-money growth variance exceeds gold run;
- basket-specific relative price dispersion exceeds gold run.

This can be minimal in M3. If it requires too much metric scaffolding, put it behind a focused helper in `metrics.rs`, not in decision code.

### 10. `fractional_then_suspension_widens_gap`

Run `suspension-of-convertibility`.

Assert:

- mean or peak shadow gap after suspension is greater than before suspension;
- fiduciary issuance capacity rises after suspension.

### 11. `golden_m3_series_is_stable`

Hash deterministic integer fields only.

Include:

- money-stock fields;
- loan counts by funding source;
- project counts;
- capital consumption;
- shadow gap signs or rounded integer bps.

Do not hash fields derived from floating point because M3 should not use floating point.

## Unit Tests

Add unit tests before scenario tuning.

### Ledger Tests

- `money_transfer_preserves_composition`
- `demand_claim_transfer_preserves_bank_claim`
- `specie_conservation_reconciles`
- `fiat_issuance_reconciles`
- `tms_excludes_bank_reserves`
- `time_deposits_excluded_from_tms`
- `agent_gold_cache_matches_spendable_total`

### Bank Tests

- `full_reserve_bank_cannot_issue_fiduciary`
- `fractional_bank_issues_claim_within_capacity`
- `convertible_bank_capacity_respects_reserve_ratio`
- `suspended_bank_can_use_policy_capacity`
- `fiduciary_retires_on_repayment`
- `bank_loan_trade_creates_debt_to_bank`

### Issuer Tests

- `fiat_fiscal_issue_credits_named_agents`
- `fiat_credit_issue_creates_debt`
- `fiat_credit_repayment_retires_created_principal`
- `fiat_disabled_under_sound_gold`

### Cantillon Tests

- `agents_route_splits_integer_remainder_deterministically`
- `sector_route_selects_named_role_agents`
- `helicopter_route_is_deterministic_by_agent_id`
- `receipts_record_tick_source_and_agent`

### Time-Market Tests

- `agent_commodity_loan_still_transfers_existing_money`
- `bank_lend_order_does_not_debit_agent_gold`
- `bank_lend_order_must_clear_with_borrow_order`
- `issuer_lend_order_must_clear_with_borrow_order`
- `loan_tape_distinguishes_purpose_from_funding_source`

### Shadow Tests

- `shadow_disables_bank_and_fiat_credit`
- `shadow_preserves_commodity_credit`
- `shadow_is_deterministic`
- `decision_modules_do_not_import_shadow`

## Source Purism Gates

Add tests or documented checks for these.

No aggregate response functions:

```sh
rg "sigmoid|bisect|saving_fraction|investment_fraction|equation" praxsim-core/src
```

No nondeterministic hash maps in core:

```sh
rg "HashMap" praxsim-core/src
```

No decision imports from metrics/shadow/report:

```sh
rg "metrics::|shadow::|natural_rate|market_rate|rate_gap|structure_length" \
  praxsim-core/src/agent.rs \
  praxsim-core/src/agio.rs \
  praxsim-core/src/bundle.rs \
  praxsim-core/src/capital.rs \
  praxsim-core/src/factor.rs \
  praxsim-core/src/market.rs \
  praxsim-core/src/timemarket.rs
```

Expected:

- `society.rs` may build records and run shadow helpers only after decisions for a tick are done.
- `metrics.rs`, `record.rs`, `report.rs`, `shadow.rs`, and tests may refer to metrics.
- Decision modules must not consume them.

No floating reserve ratios:

```sh
rg "f32|f64|powf|sqrt|ln\\(" praxsim-core/src
```

Expected:

- no hits in core M3 monetary/rate code.

Direct `Agent.gold` mutation audit:

```sh
rg "\\.gold\\s*(=|\\+=|-=)" praxsim-core/src
```

Expected:

- Existing M0-M2 helper mutations may remain temporarily.
- New M3 money paths must mutate spendable balances through `MoneySystem`.
- Any new direct mutation must be justified by a local comment and covered by reconciliation tests.

## Implementation Order

### Step 1: Add M3 Scenario Kind and Empty Plumbing

Files likely touched:

- `scenario.rs`
- `society.rs`
- `record.rs`
- `report.rs`
- `praxsim/src/main.rs`

Tasks:

- Add `ScenarioKind::MarketM3`.
- Add placeholder built-ins for M3 names.
- Add `m3_records: Vec<M3Record>` or equivalent.
- Add `render_m3`.
- Ensure existing M0-M2.5 output remains stable.

Verification:

```sh
cargo test --workspace
cargo run -p praxsim -- scenarios
```

### Step 2: Add Ledgers as a No-Behavior Mirror

Files likely touched:

- `ledger.rs`
- `money.rs`
- `society.rs`
- `lib.rs`

Tasks:

- Initialize `MoneySystem` from existing agent gold as public specie.
- Reconcile `Agent.gold` cache from ledgers.
- Add `MoneyStock`.
- Add ledger unit tests.
- Add record columns but keep M2 scenarios unchanged.

Verification:

- Existing scenarios produce same trade behavior.
- Ledger equality holds for all ticks.

### Step 3: Refactor M3 Money Mutations Through Helpers

Files likely touched:

- `market.rs`
- `factor.rs`
- `timemarket.rs`
- `society.rs`
- `ledger.rs`

Tasks:

- For M3 paths, replace direct gold transfer with `MoneySystem::transfer_spendable`.
- Keep M2 paths working.
- Refactor debt settlement for M3 to use ledger-aware transfer.
- Add compatibility helper if full generic refactor is too invasive.

Do not start bank/fiat issuance until this is reliable.

### Step 4: Add Credit Source and Non-Agent Lenders

Files likely touched:

- `purpose.rs`
- `timemarket.rs`
- `report.rs`
- tests

Tasks:

- Add `CreditSource`.
- Add `CreditLender`.
- Extend `LoanOrder`, `LoanTrade`, and `DebtContract`.
- Default existing loans to commodity source and agent lender.
- Update loan tape.
- Keep M2 tests green.

### Step 5: Add Banks and Fiduciary Claims

Files likely touched:

- `bank.rs`
- `ledger.rs`
- `society.rs`
- `scenario.rs`

Tasks:

- Add `Bank` and `BankPolicy`.
- Add bank capacity checks.
- Add bank-originated lender orders.
- On fill, issue demand claim to borrower and debt to bank.
- On repayment, retire created fiduciary principal.
- Add 100% reserve and fractional tests.

### Step 6: Add Issuer and Fiscal/Fiat Credit

Files likely touched:

- `issuer.rs`
- `cantillon.rs`
- `ledger.rs`
- `society.rs`
- `scenario.rs`

Tasks:

- Add fiat issuance to named routes.
- Add receipt tape/state.
- Add issuer-originated fiat credit orders.
- Add fiat credit repayment retirement.
- Add `fiat-fiscal-cantillon` and `cantillon-isolation` minimal scenarios.

### Step 7: Add M3 Tick Credit Phase

Files likely touched:

- `society.rs`
- `metrics.rs`
- `record.rs`

Tasks:

- Freeze in-tick proxy before bank/issuer credit orders.
- Post ordinary commodity credit.
- Post bank/issuer credit orders.
- Clear loan market.
- Record rates by funding source.
- Assert ledger invariants each tick.

### Step 8: Add Shadow Counterfactual

Files likely touched:

- `shadow.rs`
- `scenario.rs`
- `metrics.rs`
- tests

Tasks:

- Implement `run_credit_disabled_shadow`.
- Strip/neutralize bank/fiat credit events.
- Return per-tick clean natural-rate series.
- Add source gate preventing decisions from importing shadow.

### Step 9: Add ABCT Scenarios and Invariants

Files likely touched:

- `scenario.rs`
- `capital.rs`
- `tests/m3_invariants.rs`

Tasks:

- Add scenario-specific long project line.
- Tune `fractional-reserve`.
- Tune `suspension-of-convertibility`.
- Tune `fiat-credit-expansion`.
- Tune `fiat-fiscal-cantillon`.
- Add invariants 1-11.

### Step 10: Update Docs

Files likely touched:

- `README.md`
- `plan.md`
- `concerns.md`
- maybe `impl-05.md` if implementation discovers a spec correction

Tasks:

- Document M3 scenario commands.
- Move M3 from future work to current state after implementation.
- Record any deliberate simplification, especially default/retirement policy.

## Definition of Done

All existing gates:

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p praxsim -- run sound-money-100pct -f table
cargo run -p praxsim -- run borrow-to-build --loan-tape
```

M3 CLI gates:

```sh
cargo run -p praxsim -- scenarios
cargo run -p praxsim -- run commodity-credit-neutral -f table
cargo run -p praxsim -- run fractional-reserve -f table
cargo run -p praxsim -- run suspension-of-convertibility -f table
cargo run -p praxsim -- run fiat-credit-expansion -f table
cargo run -p praxsim -- run fiat-fiscal-cantillon -f table
cargo run -p praxsim -- run cantillon-isolation -f table
cargo run -p praxsim -- run fiat-credit-expansion --loan-tape
```

If added:

```sh
cargo run -p praxsim -- run fiat-credit-expansion --money-tape
cargo run -p praxsim -- run fractional-reserve --bank-tape
```

Source gates:

```sh
rg "sigmoid|bisect|saving_fraction|investment_fraction|equation" praxsim-core/src
rg "HashMap" praxsim-core/src
rg "f32|f64|powf|sqrt|ln\\(" praxsim-core/src
rg "metrics::|shadow::|natural_rate|market_rate|rate_gap|structure_length" \
  praxsim-core/src/agent.rs \
  praxsim-core/src/agio.rs \
  praxsim-core/src/bundle.rs \
  praxsim-core/src/capital.rs \
  praxsim-core/src/factor.rs \
  praxsim-core/src/market.rs \
  praxsim-core/src/timemarket.rs
```

The milestone is complete only when `tests/m3_invariants.rs` covers the 11 M3 invariants and all pass.

## Acceptance Criteria

A reviewer should be able to say:

- Existing M0-M2.5 behavior remains intact.
- Money composition is ledger-accounted and reconciles exactly every tick.
- Demand claims, fiduciary media, fiat base, bank reserves, and TMS are distinct in code and reports.
- Commodity credit transfers existing money and does not increase TMS.
- Bank/issuer credit creates spendable money only through explicit bank/issuer paths.
- New money goes to named first receivers and then enters ordinary markets through their orders.
- Bank/issuer credit enters as orders, not as a forced clearing rate.
- The in-tick natural-rate proxy is frozen before bank/issuer credit orders.
- ABCT invariant tests use the shadow counterfactual for authoritative rate-gap assertions.
- Fiat fiscal injection can redistribute without mechanically causing a bust.
- Fiat or fiduciary credit expansion can produce the boom/stop/bust/capital-consumption chain.
- No decision module reads aggregate metrics or shadow-counterfactual output.

## Handoff Notes

- Do not try to solve every banking theory detail in one patch. Land ledgers first.
- Keep one narrow happy-path fractional scenario before tuning a dramatic fiat bust.
- Preserve the M2.5 project-funding path; bank-created credit should add a new funding source, not replace project-purpose commodity loans.
- If non-agent lenders make `timemarket.rs` too complex, introduce a small adapter for M3 bank/issuer lend orders rather than corrupting commodity-credit semantics.
- If `Agent.gold` cache reconciliation feels ugly, still keep the helper boundary. A later rename is cheaper than a half-ledger where order books silently bypass accounting.
- For ABCT, assert sequence and direction, not magnitudes. Exact magnitudes belong only to ledger conservation and deterministic golden hashes.
