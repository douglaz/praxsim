# Implementation Spec 09: M7 Emerged-Gold M3 Bridge and Fiat Displacement

## Purpose

M6 proved that physical gold can begin as an ordinary stock good, win
saleability in barter, and promote into the existing `Agent.gold` money-balance
representation. M7 should connect that emerged-gold control to the M3
ledger-tracked money system, then show the first fiat-displacement effect on top
of money the market itself selected.

The milestone is:

> Seed an M3 sound-gold society from the exact M6 gold-promotion state, then run
> a fiat-fiscal "end of gold standard" event where new fiat is spent before
> specie, leaving the emerged gold retained while fiat circulates.

This is the bridge/control milestone. It is not the full fractional-bank or ABCT
replay from emergent money. Those belong in the next milestone after this bridge
is pinned.

## Review Addenda (patched before implementation, 2026-06-06)

These refine the spec after a code review; they OVERRIDE anything below that conflicts.

1. **Single rb-lite phase.** Like M6 this is a bridge: two scenarios, a static seed
   helper, tests, README. No new modules, no kernel work. All referenced APIs exist
   (`try_from_scenario`, `run_m3_with_shadow_without_metrics`/`_impl`,
   `banks_for_scenario`, `issuers_for_scenario`, `project_lines_for_scenario`), and
   `MoneySystem::debit_plan` is verified fiat -> demand claims -> specie.
2. **The bridge table is verified against the actual M6 run** (reconstructed from the
   barter tape: 7/8 start with 8 gold each and give 4 away over ticks 0-3; 6 takes one
   gold indirectly at t2 and spends it at t3; 1-5 end with 2,2,2,1,1; totals 16). The
   RUN remains the truth source: `bridge_seed_matches_menger_gold_promotion_state`
   compares the static seed against a real `menger-gold-money` run through promotion —
   if they ever diverge, fix the seed (and this spec's table), never the test.
3. **The one tuning risk is first-trade timing in the M3 runner.** M6's post-promotion
   trades cleared on the very next tick under the V2 runner; the M3 runner's quote
   mechanics depend on seeded `PriceBelief`s/expectations like other M3 scenarios. Seed
   the bridge agents' expectations so spot trades clear on a deterministic early tick.
   The displacement tests must locate the FIRST tick with spot trades and assert the
   composition there (buyers 7/8: public fiat falls while public specie stays 4; sound
   control: same purchases debit specie). Do not weaken to "eventually".
4. **`ScenarioName::regime` arms**: both new scenarios map to `Regime::SoundGold`
   (initial regime; the tick-0 `SetRegime(Fiat)` event flips the displacement run, and
   `build_m3_record` reports the post-event regime, so `m3_records[0].regime == Fiat`).
5. **Carry the M6 value scales as-is** into the bridge seed (satisfaction flags are
   recomputed every tick, so scale definitions + the table endowment reproduce the
   post-promotion economy). Any retune for first-receiver spending must keep the
   endowment table fixed and be documented in the scenario builder comment.

## Current Code Review

The code already has the important pieces, but they live on separate sides of
the runner:

- `ScenarioKind::MarketV2` runs the barter/saleability loop. It requires
  `MarketMoneyConfig::Emergent`, forbids nonzero initial `Agent.gold`, and does
  not initialize M3 ledgers.
- `ScenarioKind::MarketM3` runs the existing M3 ledger regime. It requires a
  designated money good, initializes `MoneySystem` from `Agent.gold`, and
  attaches the credit-disabled shadow counterfactual.
- `menger-gold-money` promotes at tick 3, converting 16 physical stock-gold
  units into `Agent.gold`. After that promotion, the state is already compatible
  with M3's designated-gold ledger construction.
- `MoneySystem::from_agents_with_banks` records each agent's `Agent.gold` as
  public specie unless a bank starts with demand deposits.
- `MoneySystem::debit_plan` spends public fiat first, then bank demand claims,
  then public specie. That existing composition order is the M7 Gresham proxy:
  when fiat and gold are both spendable at par, bad money is paid out first and
  good money is retained.
- `FiatPrint` already routes new fiat to named first receivers through
  `CantillonRoute::Agents`, records Cantillon receipts, and updates the money
  audit tape.
- `shadow::run_credit_disabled_shadow` already removes `FiatPrint` events and
  disables issuer policies for M3 shadows.

The architectural constraint is also clear: do not make `builtin_market_scenario`
run a V2 simulation while constructing an M3 scenario. Scenario construction must
remain static and cheap. Use a static bridge seed that is tested against the M6
promotion state.

## Milestone Boundary

### In Scope

- Add an M3 sound-gold control seeded from the M6 `menger-gold-money` promotion
  state.
- Add an M3 fiat-displacement scenario using the same emerged-gold seed.
- Start the fiat-displacement scenario in `Regime::SoundGold`, then apply an
  explicit tick-0 end-of-standard event sequence:
  - `SetRegime(Regime::Fiat)`;
  - `SetIssuerPolicy` enabling fiscal fiat;
  - `FiatPrint` to named first receivers.
- Use existing `MoneySystem` composition ordering to spend fiat before specie.
- Prove that the fiat run preserves first-receiver public specie during the
  first purchases that the sound control pays for with specie.
- Expose the result through existing table/CSV, `--money-tape`, `--spot-tape`,
  and M4 metrics surfaces.
- Keep M6 salt/gold emergence outputs pinned.

### Out of Scope

- No mixed V2+M3 step runner.
- No scenario construction that calls `Society::run`.
- No fractional-reserve bank in the M7 displacement scenario.
- No bank-demand-claim displacement yet.
- No issuer-credit boom, project credit expansion, or ABCT replay from emerged
  money yet.
- No legal-tender law model, redemption model, gold confiscation model, or price
  control rule.
- No new payment-composition tape unless implementation proves the existing
  money audit cannot test the behavior. Prefer using the existing `--money-tape`.
- No global rename of `Gold` or `Agent.gold`.

M8 should build on this bridge with the fractional-bank and fiat-credit ladder.

## Economic Semantics

### The Bridge

M7 treats the M6 promotion tick as historical prelude. The M3 scenario begins
after the market has already selected gold:

- `money = MarketMoneyConfig::Designated(DesignatedMoney { good: GOLD })`;
- `current_money_good() == Some(GOLD)`;
- every unit of money at construction is public specie derived from
  `Agent.gold`;
- `stock[GOLD] == 0` for every agent;
- no fiat, demand claims, bank reserves, or fiduciary media exist at
  construction.

This makes the M3 ledger state a continuation of M6's market-selected gold, not
an arbitrary designated-gold starting point.

### Fiat Displacement

The fiat-displacement scenario models the end of the gold standard as a policy
event, not as spontaneous money emergence:

1. The bridge society starts under `Regime::SoundGold`.
2. At tick 0, the state sets `Regime::Fiat`.
3. At tick 0, an issuer policy enables fiscal fiat.
4. At tick 0, new fiat is printed to named first receivers.
5. Those first receivers spend through ordinary CDA spot trades.
6. `MoneySystem::transfer_spendable` debits fiat before claims before specie.

The M7 Gresham claim is intentionally narrow:

> In mixed fiat/specie spendable balances, ordinary payments use fiat first, so
> gold is retained by buyers while fiat circulates to sellers.

Do not claim legal-tender coercion or full historical Gresham dynamics. This is
the simulator's first operational displacement control.

## Built-In Scenarios

Add two built-in scenarios.

### `emerged-gold-sound-control`

Purpose: M3 ledger control using the M6 emerged-gold endowment and no fiat.

Requirements:

- `ScenarioName::EmergedGoldSoundControl`.
- CLI name: `emerged-gold-sound-control`.
- `ScenarioKind::MarketM3`.
- Initial regime: `Regime::SoundGold`.
- `money: MarketMoneyConfig::Designated(DesignatedMoney { good: GOLD })`.
- No banks and no issuers.
- No events.
- Same agents, value scales, expectations, and stock/gold endowment as the M6
  bridge seed.
- Run enough periods to show at least the first post-promotion spot trades.

This control proves the same post-promotion economy spends public specie when no
fiat exists.

### `emerged-gold-fiat-displacement`

Purpose: same emerged-gold seed, but fiat is introduced at tick 0 and first
receivers spend fiat before touching specie.

Requirements:

- `ScenarioName::EmergedGoldFiatDisplacement`.
- CLI name: `emerged-gold-fiat-displacement`.
- `ScenarioKind::MarketM3`.
- Initial regime: `Regime::SoundGold`.
- `money: MarketMoneyConfig::Designated(DesignatedMoney { good: GOLD })`.
- No banks.
- One issuer from `issuers_for_scenario`.
- Tick-0 event order must be exactly:
  1. `SetRegime(Regime::Fiat)`;
  2. `SetIssuerPolicy` with fiscal enabled and a tick capacity at least equal to
     the printed amount;
  3. `FiatPrint` to `CantillonRoute::Agents(vec![AgentId(7), AgentId(8)])`.
- Recommended fiat amount: `Gold(8)`, split deterministically as 4 fiat units to
  agent 7 and 4 fiat units to agent 8.
- Run enough periods to show first-receiver spending and later circulation.

Agents 7 and 8 are the natural first receivers because they are the immediate
post-promotion buyers in the M6 gold run.

## Bridge Seed

Add a static seed helper in `scenario.rs`, for example:

```rust
fn emerged_gold_bridge_agents() -> Vec<Agent>
```

or:

```rust
fn menger_gold_promotion_seed_agents() -> Vec<Agent>
```

The helper must not run `Society`. It should encode the M6 promotion-tick state
and tests must compare it against an actual `menger-gold-money` run through the
promotion tick.

Expected money/stock endowment at the bridge point:

| agent | gold | food | wood | cloth | ore |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 2 | 1 | 0 | 0 | 0 |
| 2 | 2 | 1 | 0 | 0 | 0 |
| 3 | 2 | 0 | 1 | 0 | 0 |
| 4 | 1 | 0 | 2 | 0 | 0 |
| 5 | 1 | 0 | 0 | 2 | 0 |
| 6 | 0 | 0 | 1 | 0 | 0 |
| 7 | 4 | 2 | 1 | 0 | 1 |
| 8 | 4 | 2 | 1 | 1 | 0 |
| 9 | 0 | 2 | 2 | 1 | 0 |
| 10 | 0 | 0 | 0 | 1 | 3 |

All agents must have `stock[GOLD] == 0`. Total `Agent.gold` must be 16.

Keep the M6 value scales unless the fiat-displacement scenario needs a narrow
documented retune to force first-receiver spending. If retuned, tests must still
prove the bridge endowment matches M6 and only value scales or expectations were
changed for the M7 scenario.

## Implementation Details

### Scenario Wiring

Add scenario metadata and dispatch entries for both new scenarios:

- `BUILTIN_SCENARIOS`;
- `ScenarioName::kind`;
- `ScenarioName::regime`;
- `builtin_scenario` panic arm for market scenarios;
- `builtin_market_scenario`.

Add `issuers_for_scenario(ScenarioName::EmergedGoldFiatDisplacement)` returning
one issuer with default accounting and policy disabled at construction. The
tick-0 `SetIssuerPolicy` event enables fiscal printing.

Do not add a bank for M7. `banks_for_scenario` should return empty for both new
scenarios.

Add the new scenario names to CLI help/listing tests and README examples.

### M3 Runner

The new scenarios must use the existing M3 path:

- `Society::try_from_scenario` initializes `MoneySystem`.
- `MoneySystem::from_agents_with_banks` records the 16 emerged gold units as
  public specie.
- `run_m3_tick` applies tick-0 events before trading.
- `build_m3_record` reports the post-event regime and money composition.
- `run_m3_with_shadow_impl` attaches the shadow series for normal table/CSV and
  metrics commands.

Do not special-case the new scenario in the runner except for the already
scenario-name-based `issuers_for_scenario`, `banks_for_scenario`, and possibly
`project_lines_for_scenario` if a default line causes unrelated project noise.
Prefer no project lines or no labor capacity rather than adding bespoke runtime
branches.

### Gresham / Displacement Verification

Use the existing composition order as source of truth:

```rust
MoneySystem::debit_plan: fiat -> demand claims -> specie
```

Add a clearly named unit test around `MoneySystem::transfer_spendable` if the
existing composition test is not explicit enough:

- an agent with `public_fiat = 2` and `public_specie = 3` pays 1;
- the returned composition is fiat 1, claims 0, specie 0;
- the payer's public specie remains 3.

Then add scenario-level tests proving the same rule in the M7 run.

## Tests

Add an integration test file such as:

```text
praxsim-core/tests/m7_emerged_gold_bridge.rs
```

Required tests:

- `bridge_seed_matches_menger_gold_promotion_state`
  - run `menger-gold-money` through the promotion tick;
  - compare sorted `(agent, gold, stock positives)` against
    `emerged_gold_bridge_agents()`;
  - assert total gold is 16 and all `stock[GOLD] == 0`.

- `emerged_gold_sound_control_initializes_m3_ledgers_from_emerged_gold`
  - `ScenarioKind::MarketM3`;
  - `current_money_good() == Some(GOLD)`;
  - initial `MoneySystem` snapshot has `public_specie == Gold(16)`,
    `public_fiat == Gold::ZERO`, `demand_claims == Gold::ZERO`,
    `fiduciary == Gold::ZERO`, and `tms == Gold(16)`.

- `emerged_gold_sound_control_spends_specie_without_fiat`
  - run one tick;
  - assert spot trades occur;
  - assert first buyers 7 and/or 8 lose public specie because no fiat exists.

- `emerged_gold_fiat_displacement_starts_from_sound_gold_then_switches_to_fiat`
  - before `step()`, `society.regime == Regime::SoundGold`;
  - after one step, `m3_records[0].regime == Regime::Fiat`;
  - `fiat_fiscal_issued == Gold(8)`;
  - `public_fiat == Gold(8)`;
  - `public_specie == Gold(16)`;
  - `tms == Gold(24)`.

- `fiat_first_receivers_spend_fiat_before_specie`
  - run one tick with money audit enabled or inspect `MoneySystem`;
  - agents 7 and 8 start with public specie 4 each;
  - after their first purchases, their public specie remains 4 each while their
    public fiat falls;
  - the same seed's sound control pays for those purchases with specie.

- `fiat_displacement_uses_existing_money_transfer_order`
  - test the direct `MoneySystem::transfer_spendable` fiat-first composition
    behavior, unless a stronger existing test is renamed/extended.

- `fiat_displacement_shadow_removes_fiat_print`
  - `run_m3_with_shadow_without_metrics(emerged-gold-fiat-displacement)` has
    shadow gaps attached;
  - add a `shadow.rs` module test, or another narrow helper, proving the
    neutralized scenario contains no `FiatPrint` event for this scenario;
  - the shadow run's debug invariant remains true: bank credit, fiat credit,
    fiat fiscal issuance, bank loan trades, and fiat loan trades are all zero in
    the shadow.

- `m6_gold_and_salt_pins_remain_stable`
  - gold still promotes at tick 3 with 16 units;
  - salt still promotes at tick 3 with 16 units.

- `m3_golden_series_is_stable_or_intentionally_updated`
  - the existing M3 golden hash must stay `0x27c2_820c_7db0_795a` unless the
    implementation deliberately includes the new scenarios in that hash. Prefer
    leaving the existing golden unchanged.

CLI tests:

- scenario listing includes both new names and descriptions;
- `run emerged-gold-sound-control -f csv` has the stable M3 CSV header;
- `run emerged-gold-fiat-displacement -f table` includes `fiat` regime at tick
  0 and positive fiat fiscal issuance;
- `run emerged-gold-fiat-displacement --money-tape` has the existing stable
  money-tape header and rows for agents 7 and 8;
- `run emerged-gold-fiat-displacement --spot-tape` shows spot trades;
- `metrics emerged-gold-fiat-displacement -f table` works because the scenario
  is M3.

## Documentation Updates

Update `praxsim/README.md`:

- Add M7 to the milestone list.
- Add both new scenarios to the M3 scenario table or a new "Emerged-gold M3
  bridge" subsection.
- Explain the bridge:
  - M6 selected gold;
  - M7 starts M3 from that promoted gold endowment;
  - fiat is introduced by a tick-0 policy event;
  - payments spend fiat before specie.
- Include example commands:

```bash
cargo run -p praxsim -- run emerged-gold-sound-control -f table
cargo run -p praxsim -- run emerged-gold-fiat-displacement -f table
cargo run -p praxsim -- run emerged-gold-fiat-displacement --money-tape
cargo run -p praxsim -- run emerged-gold-fiat-displacement --spot-tape
cargo run -p praxsim -- metrics emerged-gold-fiat-displacement -f table
```

Keep the wording honest: M7 demonstrates fiat-first displacement against
emerged gold. It does not yet demonstrate fractional-reserve banking or ABCT
from emergent money.

`plan.md` lives outside the `praxsim` repository. If the implementation run is
repo-scoped, update only `praxsim/README.md`; update `plan.md` separately after
the code lands.

## Verification Commands

Implementation agents must run:

```bash
cd /home/master/p/praxsim
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
cargo run -p praxsim -- run emerged-gold-sound-control -f table
cargo run -p praxsim -- run emerged-gold-fiat-displacement -f table
cargo run -p praxsim -- run emerged-gold-fiat-displacement -f csv
cargo run -p praxsim -- run emerged-gold-fiat-displacement --money-tape
cargo run -p praxsim -- run emerged-gold-fiat-displacement --spot-tape
cargo run -p praxsim -- metrics emerged-gold-fiat-displacement -f table
cargo run -p praxsim -- run menger-gold-money -f csv
cargo run -p praxsim -- run menger-salt-money -f csv
cargo run -p praxsim -- run fiat-credit-expansion -f csv
cargo run -p praxsim -- metrics fiat-credit-expansion -f table
```

Final implementation report should include:

- confirmation that the bridge seed matches the M6 promotion state;
- the initial public specie total for both M7 scenarios;
- the tick-0 fiat amount and first receivers;
- the first-receiver public specie and public fiat balances after the first
  spending tick;
- the sound-control comparison showing specie is spent when fiat is absent;
- confirmation that the credit-disabled shadow removes fiat printing;
- confirmation that M6 salt/gold pins did not change;
- confirmation that the M3 golden hash did not change.

## Handoff Notes

This milestone is a bridge, not a new monetary theory layer. Keep it small.

Do not import V2 barter or Mengerian saleability into bank, issuer, ledger,
timemarket, or shadow modules. Tests may run the M6 scenario to prove the static
bridge seed, but production scenario construction must not execute a V2 prelude.

Do not add a new "gresham engine." The first implementation should use the
existing ledger composition order and make it visible through tests and the
money tape.

Do not add bank credit in M7. The next milestone can add
`emerged-gold-fractional-reserve` and `emerged-gold-fiat-credit-expansion` once
this bridge proves that M3 can honestly start from market-emerged gold.
