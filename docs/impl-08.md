# Implementation Spec 08: M6 V2 Phase 2A Physical Gold Emergence

## Purpose

M5 proved endogenous money with `menger-salt-money`: a pure barter society
tracked saleability from realized exchanges, promoted salt once it became the
most saleable good, and handed post-promotion exchange to the ordinary money
CDA.

M6 should retire the salt caveat without jumping into banks or fiat. The next
milestone is:

> Start with physical gold as an ordinary pre-money stock good, let gold win
> saleability through the same Mengerian machinery, then promote that physical
> stock into the existing `Agent.gold` money-balance representation.

This gives the project a sound-gold emergence control. The later
bank/fiat/Gresham milestone should build on that control rather than being mixed
into it.

## Review Addenda (patched before implementation, 2026-06-05)

These refine the spec after a code review; they OVERRIDE anything below that conflicts.

1. **Single rb-lite phase.** Unlike M3-M5, M6 adds no new modules and no refactors — the
   no-money seam is already proven (`step_v2` branches on `current_money_good()`;
   `recompute_satisfaction_with_optional_money(None)` treats `Good(GOLD)` as a stock
   want; `promote_v2_money_good` is generic with the zero-balance preflight;
   `migrate_initial_money_stock` takes `Option<GoodId>` and skips emergent scenarios).
   Implement everything in one run: scenario plumbing, stock helper, tuning, tests,
   gates, README.
2. **No `promoted_money_good` field.** V2Record already has `promoted_this_tick: bool`
   and `money_good: Option<GoodId>`. Tests that the spec phrases as
   `promoted_money_good == Some(GOLD)` must assert
   `record.promoted_this_tick && record.money_good == Some(GOLD)` instead. Do NOT add a
   new record field or CSV column — the M5 CSV headers are pinned by tests.
3. **Tuning sub-targets (the sizing mandate).** Tune `menger-gold-money` for two
   separate sub-targets: (a) the barter phase — gold clears every floor by ordinary
   saleability AND a named runner-up good shows real nonzero saleability in the
   saleability tape while failing the strict lead/threshold (gold must not win by being
   the only exchanged commodity); (b) the post-money phase — at least one spot trade
   priced in gold. No gold special-case anywhere in SaleabilityTracker / BarterBook /
   Society / Agent.
4. **Regression pins.** `menger-salt-money` promotes salt at tick 3 with 16 final money
   units — the regression tests pin those exact values (retune only with an explicit
   spec note). The M3 golden constant stays `0x27c2_820c_7db0_795a`. M0-M4 outputs stay
   byte-stable. If the `v2_stock` helper signature changes, the salt builder is updated
   mechanically and those pins prove it.
5. **Docs split.** `praxsim/README.md` is in-repo and in scope for the implementation
   run. `plan.md` lives outside the repo and is updated separately — do not touch it.

## Current Code Review

The current code already has most of the required seam:

- `praxsim-core/src/good.rs` defines `GOLD` as `GoodId(0)` and `Stock` can hold
  any positive `GoodId`, including `GOLD`.
- `praxsim-core/src/agent.rs` has no-money barter helpers that treat gold wants
  as stock wants. The existing unit `barter_swap_treats_gold_as_ordinary_stock`
  proves this behavior.
- `praxsim-core/src/society.rs` builds V2 market goods from agent stock and
  wants, and only removes a good when it is already the current money good.
  Under `MarketMoneyConfig::Emergent`, the current money good starts as `None`,
  so pre-money `GOLD` can enter barter books as a stock good.
- `promote_v2_money_good` already preflights that all `Agent.gold` balances are
  zero, clears barter state, removes the promoted good from stock/quotes/books,
  and moves each agent's stock of the promoted good into `Agent.gold`.
- `migrate_initial_money_stock` only runs when the scenario starts with a
  designated money good. Emergent-money scenarios do not migrate stock at
  initialization.

So M6 does not need a broad kernel rewrite. It should use the existing dynamic
money-good path and add the missing scenario, assertions, reports, and docs that
prove physical gold can be both:

1. a commodity stock before money emerges; and
2. the money balance after market promotion.

## Milestone Boundary

### In Scope

- Add a built-in V2 scenario named `menger-gold-money`.
- Initialize all agents with `Agent.gold == Gold::ZERO`.
- Represent physical gold only as `stock[GOLD]` before promotion.
- Let `GOLD` participate in barter and indirect exchange exactly like any other
  candidate commodity.
- Let the existing saleability tracker promote `GOLD` without special-casing it.
- On promotion, convert `stock[GOLD]` into `Agent.gold`, remove `GOLD` from
  stock market goods/books/quotes, and continue with post-promotion CDA trades
  priced in gold.
- Prove conservation of total physical-plus-money gold across the promotion
  boundary.
- Keep `menger-salt-money` as a regression control.

### Out of Scope

- No banks, issuers, fiduciary media, fiat money, suspension of convertibility,
  Gresham displacement, or M3 ladder integration.
- No new ledger type for emergent gold.
- No global rename of `Gold`, `Agent.gold`, or price quantity types.
- No refactor of M1-M4 designated-gold scenarios except where a generic helper
  is needed and existing tests prove byte-stable behavior.
- No f64 economics or floating comparison thresholds.

The next milestone after M6 should be M7: connect the emerged-gold control to
the bank/fiat ladder and model fiat displacement against a prior commodity money.

## Domain Semantics

### Pre-Money Gold

Before promotion:

- `Society::current_money_good()` must be `None`.
- `Agent.gold` must stay zero for every agent.
- Physical gold lives only in `Agent.stock`.
- `WantKind::Good(GOLD)` is a stock-good want, not a money-balance want.
- Barter can exchange `GOLD` for other stock goods.
- Saleability acceptance for gold is counted only from completed barter trades,
  exactly like salt in M5.
- V2 records must report `money_good = None` and `total_money_units = 0` even if
  agents hold positive `stock[GOLD]`.

### Promotion

When the saleability tracker promotes `GOLD`:

- Promotion must use the generic `promote_v2_money_good(GOLD)` path.
- The promotion preflight must reject any nonzero pre-existing `Agent.gold`
  balance. `menger-gold-money` should never trip this guard.
- Every unit of `stock[GOLD]` is removed from stock and added to the same agent's
  `Agent.gold`.
- No unit of gold may remain both stock and money after promotion.
- Outstanding barter state and live quotes for `GOLD` are cancelled or removed.
- `GOLD` is removed from `market_goods` and CDA books as a traded commodity.
- The record for the promotion tick must report `money_good = Some(GOLD)` and
  `promoted_money_good = Some(GOLD)`.

### Post-Promotion Gold Money

After promotion:

- `Society::current_money_good()` must be `Some(GOLD)`.
- Agents satisfy `WantKind::Good(GOLD)` from `Agent.gold` through the dynamic
  money-good helpers.
- Direct production or project output of `GOLD`, if any future scenario enables
  it, must route to money balance through the existing money-good output path.
- Spot trades must be other goods priced in `Gold`; `GOLD` itself must not be a
  traded spot-market good.
- The total `Agent.gold` balance must stay conserved unless a scenario explicitly
  adds gold production or removes gold, neither of which M6 should do.

## Scenario Requirements

Add:

```rust
ScenarioName::MengerGoldMoney
```

with CLI name:

```text
menger-gold-money
```

and kind:

```rust
ScenarioKind::MarketV2
```

The scenario should mirror the M5 shape but make gold the saleability winner:

- 10-ish agents.
- Pure barter at tick 0: no money balances and no designated money good.
- Candidate goods should include at least `GOLD`, `FOOD`, `WOOD`, `SALT`,
  `CLOTH`, and `ORE`.
- Several agents hold gold stock and want real goods.
- Several real-good holders want gold directly at `Now` or `Next`.
- Some agents should accept gold indirectly because it is becoming more saleable,
  not because every agent has a final gold want.
- At least one runner-up good should have real saleability but fail the strict
  lead or threshold so the report proves gold did not win by being the only
  exchanged commodity.
- Run long enough to show:
  - pre-promotion barter ticks;
  - one promotion tick;
  - at least one post-promotion spot trade priced in gold.

The implementation may tune exact stocks and value scales, but it must not make
gold win through a special branch in `SaleabilityTracker`, `BarterBook`,
`Society`, or `Agent`.

### Stock Helper

The current `v2_stock(food, wood, salt, cloth, ore)` helper cannot initialize
gold stock. Replace or extend it with one of these local helpers:

```rust
fn v2_stock_with_gold(
    gold: u32,
    food: u32,
    wood: u32,
    salt: u32,
    cloth: u32,
    ore: u32,
) -> Stock
```

or:

```rust
fn v2_stock(entries: &[(GoodId, u32)]) -> Stock
```

Keep existing `menger-salt-money` behavior unchanged. If the helper signature
changes, update salt scenario construction mechanically and prove its promotion
tick and money totals remain stable.

## Reporting and CLI

Wire `menger-gold-money` through the same surfaces as `menger-salt-money`:

```bash
cargo run -p praxsim -- run menger-gold-money -f table
cargo run -p praxsim -- run menger-gold-money -f csv
cargo run -p praxsim -- run menger-gold-money --barter-tape
cargo run -p praxsim -- run menger-gold-money --saleability-tape
cargo run -p praxsim -- run menger-gold-money --spot-tape
```

Expected reporting behavior:

- Before promotion, table and CSV records show no money good and zero money
  units.
- The saleability tape shows gold's acceptance share, breadth, and lead over the
  runner-up.
- The promotion tick names `gold` or `GOLD` consistently with existing good
  renderers.
- After promotion, records show `money_good = GOLD`, positive conserved money
  units, and spot trades priced in gold.
- The barter tape should stop showing `GOLD` as a traded barter commodity after
  promotion.
- The spot tape should not show trades whose traded good is `GOLD`.

No new output format is required. Reuse M5 V2 record fields unless a small
field addition is needed for tests. If a field is added, it must be generic and
valid for both salt and gold.

## Tests

Add focused tests near the existing V2 tests.

### Scenario and Promotion Tests

- `menger_gold_money_starts_with_physical_gold_stock`
  - all `Agent.gold` balances are zero at initialization;
  - at least one agent has `stock[GOLD] > 0`;
  - `current_money_good() == None`.

- `menger_gold_money_reports_zero_money_before_promotion`
  - early V2 records report `money_good == None`;
  - `total_money_units == 0` while `stock[GOLD] > 0`.

- `menger_gold_money_promotes_gold_once`
  - exactly one record has `promoted_money_good == Some(GOLD)`;
  - no other good promotes.

- `gold_promotion_moves_stock_gold_to_money_balances`
  - sum `stock[GOLD]` immediately before promotion equals sum `Agent.gold`
    immediately after promotion;
  - all post-promotion `stock[GOLD]` values are zero.

- `gold_removed_from_market_goods_after_promotion`
  - `market_goods` does not contain `GOLD`;
  - no CDA book for traded commodity `GOLD` remains;
  - no live quote for traded commodity `GOLD` remains.

- `post_promotion_gold_money_clears_spot_trades`
  - at least one spot trade occurs after promotion;
  - every post-promotion spot trade has `trade.good != GOLD`;
  - each post-promotion spot trade is priced in `Gold`.

- `gold_total_conserved_across_menger_gold_money`
  - total stock gold plus money-balance gold is constant for every tick.

### Regression Tests

- `menger_salt_money_still_promotes_salt_at_same_tick`
  - salt promotion tick remains the M5 tick unless the implementation
    intentionally retunes and updates docs with a clear reason.

- `menger_salt_money_total_money_units_unchanged`
  - final salt money units remain at the documented M5 value unless retuned with
    a deliberate spec note.

- Existing M0-M4 invariants and golden outputs remain unchanged.

### Source Gates

Extend the existing source-gate tests:

- `bank.rs`, `issuer.rs`, `ledger.rs`, `timemarket.rs`, and `shadow.rs` must not
  import V2 barter or saleability types.
- M6 may add a gold V2 scenario, but M3 banking code must remain ignorant of
  emergent-money internals.
- Reporting/metrics must not feed back into agent choice, saleability ranking, or
  promotion.

## Documentation Updates

Update `plan.md`:

- Mark M6/V2 Phase 2A as implemented once complete.
- Replace the M5 caveat that gold cannot honestly sit in pre-money stock with the
  narrower historical note: M5 used salt as the proving commodity, M6 now proves
  physical gold emergence.
- Add a later M7 note for bank/fiat/Gresham integration.

Update `praxsim/README.md`:

- Add `menger-gold-money` to examples.
- Explain that all gold is physical stock before promotion and money balance
  after promotion.
- Include the expected promotion tick, final gold money units, and runner-up
  saleability snapshot from the implemented run.
- Keep `menger-salt-money` documented as a non-gold control.

Do not overclaim fiat displacement in the M6 docs. The output should say this is
a sound-gold emergence control.

## Implementation Order

1. Add `ScenarioName::MengerGoldMoney`, scenario metadata, parser/listing/docs
   entries, and `ScenarioKind::MarketV2` mapping.
2. Add or replace the V2 stock helper so scenarios can initialize physical
   `GOLD` stock while keeping existing salt setup readable.
3. Build `menger_gold_money()` with zero `Agent.gold`, positive `stock[GOLD]`,
   emergent-money config, and candidate goods including gold.
4. Run the scenario and tune value scales/stocks until gold promotes by ordinary
   saleability and at least one post-promotion spot trade clears.
5. Add promotion/conservation tests around the tuned scenario.
6. Add CLI/report tests for table, CSV, barter tape, saleability tape, and spot
   tape surfaces.
7. Add or update source gates.
8. Update `plan.md` and `praxsim/README.md`.
9. Run the full verification commands below.

Keep commits small if the work is split: scenario plumbing first, tuned economic
behavior second, docs/reporting last.

## Verification Commands

Implementation agents must run:

```bash
cd /home/master/p/praxsim
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
cargo run -p praxsim -- run menger-gold-money -f table
cargo run -p praxsim -- run menger-gold-money -f csv
cargo run -p praxsim -- run menger-gold-money --barter-tape
cargo run -p praxsim -- run menger-gold-money --saleability-tape
cargo run -p praxsim -- run menger-gold-money --spot-tape
cargo run -p praxsim -- run menger-salt-money -f table
cargo run -p praxsim -- run menger-salt-money -f csv
cargo run -p praxsim -- run fiat-credit-expansion -f csv
cargo run -p praxsim -- metrics fiat-credit-expansion -f table
```

Final implementation report should include:

- the tick where gold promotes;
- final gold money units;
- gold's saleability snapshot at promotion;
- the runner-up good and its saleability snapshot;
- evidence that `Agent.gold` is zero before promotion and positive only after;
- confirmation that total physical-plus-money gold is conserved;
- confirmation that `menger-salt-money` did not regress;
- confirmation that M3 golden output did not change.

## Handoff Notes

M6 is intentionally a control milestone. It proves that a commodity can emerge
from barter as market money and land in the same representation used by the
legacy sound-gold scenarios.

Do not start by renaming `Agent.gold`. That rename may be attractive, but it
will touch almost every money, loan, bank, and project path. M6 can be correct
without it.

Do not special-case gold in saleability. Gold should win because agents choose
it in barter and indirect exchange under the same rules salt used in M5.

Do not connect this scenario to bank or fiat modules yet. The following
milestone should define an explicit M7 bridge from emerged physical gold into
the existing fractional-reserve and fiat-displacement ladder.
