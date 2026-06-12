# Implementation Spec 20: M18 Emergence-Robustness Harness

## Purpose

Every Mengerian emergence result the lab has produced so far (M5 salt, M6
gold) runs on a HAND-BUILT cast: ten agents whose endowments and want scales
were authored so the proof is clean. That is correct for a falsification
milestone and worthless as evidence of robustness. The open question — the
single biggest risk named by both `plan.md`'s deferred "population scaling"
item and `docs/game-spec.md` §10.3 (the G5 go/no-go gate) — is:

> Does commodity money emerge from the existing barter/saleability/promotion
> machinery on worlds NOBODY tuned, and does it correctly FAIL to emerge on
> worlds where it shouldn't?

M18 builds the instrument that answers this: a deterministic randomized
world generator + a batch runner + per-world outcome extraction + a summary
report, exposed as a new `prax emergence` command. It is a MEASUREMENT
milestone in the M4 tradition: the harness must not change the behavior of
any existing scenario, and decision modules must not be able to read it.

M18 is an instrument-and-calibration milestone, NOT a tuning milestone. The
measured emergence rate is REPORTED and recorded as the baseline; it is not
asserted against a target. (The game-spec's "≥80% of 200 worlds" number is
a post-tuning gate for the game's G5, not for M18.) What M18 does assert:
determinism, seed-purity, true negatives on degenerate worlds, winner
diversity, conservation in every promoted world, and reproduction of the
known hand-built anchors.

This is emergence robustness measurement. It is not money-emergence tuning,
not demotion or re-monetization, not spatial/encounter-rate modeling, not
dynamic goods, not the game's G5 gate itself, and not a change to any
promotion rule.

## Verified Base Facts (review of 2026-06-12, post-M17 tree, 643 tests green)

These were verified against the committed code; they OVERRIDE anything
below that conflicts.

1. **The promotion rule is centralized and config-driven.**
   `MengerianConfig` (money.rs:89-98) has exactly eight knobs:
   `candidate_goods`, `min_total_acceptances`, `promotion_threshold_bps`,
   `lead_margin_bps`, `min_acceptor_agents`, `min_counterpart_goods`,
   `stability_ticks`, `indirect_min_acceptance_share_bps`, and a `Default`
   impl. `SaleabilityTracker::winner(config)` (menger.rs:128) enforces:
   strict un-tied lead, lead margin, and the base-eligibility floors;
   `provisional_leader(config)` (menger.rs:144) gates indirect acceptance.
   `SaleabilityLeader` carries `share_bps` and `runner_up_share_bps` —
   exactly the per-world outcome fields the harness needs, already public.

2. **The hand-built casts and their configs.** `menger_salt_money()`
   (scenario.rs:1010): 10 `v2_agent(id, v2_stock(..), scale(..))` agents
   over the V2 good pool (FOOD, WOOD, SALT, CLOTH, ORE), zero money,
   12 periods, config `{min_total_acceptances: 12, promotion_threshold_bps:
   4500, lead_margin_bps: 1500, min_acceptor_agents: 3,
   min_counterpart_goods: 2, stability_ticks: 2,
   indirect_min_acceptance_share_bps: 3000}`. Pinned results: salt promotes
   at tick 3 (5000 bps vs 2222 runner-up), 16 conserved money units;
   `menger_gold_money()` (scenario.rs:1115) same shape with GOLD in stock,
   gold promotes at tick 3 / 16 units. Both pinned by existing tests.

3. **Seed plumbing already exists and is unused by built-ins.**
   `MarketScenario.seed` exists (scenario.rs:314) and
   `Society::from_scenario` constructs `rng: Rng::new(scenario.seed)`
   (society.rs:358), but no V2 built-in ever draws from it — the CLI help
   says "built-ins do not draw random numbers; -s is accepted for seed
   plumbing". `Rng` is the galtsim xorshift64* (`new(seed)`, `next_u64()`).
   The determinism doctrine (plan.md): one seed → one Rng, consumed in
   fixed order during WORLD GENERATION only, never in the tick loop. The
   harness generates worlds with `Rng` and runs them with zero in-run
   randomness — exactly the doctrine.

4. **The V2 runtime surface is sufficient for outcome extraction.**
   `Society` holds `barter_trades`, `saleability_snapshots`,
   `v2_records: Vec<V2Record>` (society.rs:208-210); `step_v2`
   (society.rs:592) clears barter with the provisional leader, observes
   trades, snapshots saleability, and calls `promote_v2_money_good` when
   `winner()` fires. Promotion is ONE-WAY and atomic (stock converts to
   money units once); there is no demotion path — so "no flapping" is
   structural, and the harness measures time-to-promotion, not stability
   of a reversible state.

5. **The sweep precedent.** `sweep.rs` (M4) is the existing deterministic
   batch driver, but its shape is wrong for this job (Cartesian product
   over M3 policy knobs on ONE fixed cast). M18 needs the inverse: ONE
   config over MANY generated casts. New module, same read-only
   discipline, same CSV conventions.

6. **Scale is a non-issue.** Worst case ~200 worlds × 40 ticks × ≤40
   agents through the barter book is far below the M3 scenario suite's
   existing test cost. No performance work is in scope.

## Current Code Review

- `praxsim-core/src/menger.rs` — tracker/winner machinery is reusable
  as-is; nothing in it knows about scenarios or casts.
- `praxsim-core/src/scenario.rs` — `v2_agent`/`v2_stock`/`scale` helpers
  build the hand-made casts; the generator should reuse or minimally
  generalize them (the gold cast already demonstrates a stock layout
  including GOLD). `MarketMoneyConfig::Emergent(MengerianConfig)` is the
  V2 entry point.
- `praxsim-core/src/society.rs` — `step_v2` is driven by the ordinary
  `step()` loop for emergent-money societies; the runner just constructs
  `Society::from_scenario` per world and steps it `periods` times, then
  reads the public V2 surfaces. No Society changes are expected.
- `praxsim-core/src/sweep.rs`, `metrics.rs` — the source-gate pattern to
  copy: decision modules must not import the new modules (extend the
  existing purism test that enforces this for `metrics`/`sweep`/`shadow`).
- `praxsim/src/main.rs` — `take()`-style dispatch; `prax emergence` joins
  `run/scenarios/explain/metrics/sweep`.

## Milestone Boundary

M18 includes:

- `praxsim-core/src/worldgen.rs` — deterministic randomized V2 world
  generation + envelope classification;
- `praxsim-core/src/emergence.rs` — batch runner, per-world
  `EmergenceOutcome` extraction, corpus summary;
- the `prax emergence` CLI command (table + CSV);
- acceptance tests in `praxsim-core/tests/m18_emergence_robustness.rs`;
- a calibration run whose numbers are recorded in README and `plan.md`
  (the baseline the game-spec's G5 tuning will be measured against);
- README, `plan.md` (Phase 2M), CLI help updates.

M18 excludes:

- NO changes to `menger.rs` promotion rules, `barter.rs` acceptance logic,
  or any `MengerianConfig` default — if the harness reveals fragility, the
  TUNING is a separate follow-up milestone with this harness as its
  instrument;
- no changes to any existing scenario, tape, record, or golden;
- no demotion / re-monetization / competing-money mechanics;
- no spatial structure, encounter topology, spoilage, or transport
  frictions (single shared barter book, as today) — the game's G5 re-runs
  this gate under those frictions later;
- no dynamic goods (the candidate pool is the existing static V2 good
  constants);
- no `export-serde`, no parallelism, no perf work;
- no new invariants asserted on the emergence RATE (reported only).

## Domain Semantics

### The world generator (`worldgen.rs`)

```rust
pub struct WorldEnvelope {            // the declared parameter ranges
    pub population: (u16, u16),       // default (6, 40)
    pub candidate_goods: (u8, u8),    // default (3, 6), drawn from the pool
    pub endowed_goods_per_agent: (u8, u8),   // default (1, 2)
    pub endowment_qty: (u8, u8),             // default (1, 4)
    pub wants_per_agent: (u8, u8),           // default (1, 6)
    pub future_want_share_bps: u16,   // share of agents given Later-horizon
                                      // wants (the patience the salt cast
                                      // hand-authored); default 3000
}

pub enum WorldFamily { Random, Degenerate }

pub fn generate_world(
    master_seed: u64,
    world_index: u32,
    family: WorldFamily,
    envelope: &WorldEnvelope,
) -> GeneratedWorld   // { scenario: MarketScenario, profile: WorldProfile }
```

Rules:

- **Good pool**: the existing V2 constants {FOOD, WOOD, SALT, CLOTH, ORE,
  GOLD}. Per world, draw a candidate subset within the envelope range. No
  good is privileged: endowments, wants, and future-horizon wants are
  distributed across the drawn goods uniformly by Rng — the generator must
  contain NOTHING that designates a winner. (This is the purism rule of
  the milestone: grep-able absence of any per-good bias constant.)
- **Sub-seed derivation**: a master `Rng::new(master_seed)` draws one u64
  per world index in order; world *i* is generated entirely from
  `Rng::new(draw_i)`. This makes each world reproducible in isolation
  (seed-purity test below) while the corpus stays a pure function of
  `(master_seed, count, family, envelope)`.
- **Random family**: per agent — draw endowed goods and quantities; draw a
  want scale listing each marginal unit separately (diminishing-MU as in
  every hand cast), wants placed predominantly on NON-held goods (gains
  from trade exist by construction of preferences, not of outcomes); a
  `future_want_share_bps` fraction of agents additionally get
  `Later(h)`-horizon wants with larger `need_qty` on a randomly drawn good
  (the demand-for-a-store-of-value ingredient the salt cast hand-authored
  for SALT — here randomized so the winner varies).
- **Degenerate family** (the true-negative control): all agents receive
  identical endowments and identical want scales whose wants are satisfied
  by their own holdings — zero gains from barter. Mechanically valid
  worlds in which NO good should ever promote.
- **MengerianConfig for generated worlds**: the salt config (fact 2) with
  the two cast-size-dependent floors scaled to population —
  `min_acceptor_agents = max(3, population * 3 / 10)` and
  `min_total_acceptances = max(12, population)` (pin the exact formulas
  during implementation and record them in the calibration report; the
  point is that floors scale so a 40-agent world cannot promote on a
  6-agent quorum).
- **Classification, never resampling**: after generation, the world is
  profiled — population, candidate count, and `surplus_goods` = the number
  of goods g where at least one agent holds g beyond its own unsatisfied
  g-wants AND at least one other agent wants g without holding it. A world
  is `InEnvelope` iff `surplus_goods >= 2` (and the draws landed inside
  the envelope ranges, which they do by construction); otherwise
  `OutOfEnvelope`. Worlds are NEVER regenerated to force a class — the
  rate is computed over the in-envelope subset and the classification
  counts are part of the report. Rejection-sampling would bias exactly the
  thing being measured.

### The runner and outcomes (`emergence.rs`)

Each world runs `periods = 40` econ ticks (a non-promoting world at tick
40 counts as non-emergent). Per world:

```rust
pub struct EmergenceOutcome {
    pub world_index: u32,
    pub world_seed: u64,
    pub family: WorldFamily,
    pub class: WorldClass,            // InEnvelope | OutOfEnvelope
    pub population: u16,
    pub candidate_goods: u8,
    pub surplus_goods: u8,
    pub promoted: bool,
    pub winner: Option<GoodId>,
    pub promotion_tick: Option<u64>,
    pub winner_share_bps: u16,        // at promotion (0 if none)
    pub runner_up_share_bps: u16,
    pub money_units: u32,             // converted at promotion (0 if none)
    pub money_conserved: bool,        // units constant from promotion to end
    pub barter_trades: u32,
    pub post_promotion_spot_trades: u32,
}
```

All fields come from existing public surfaces (`v2_records`,
`saleability_snapshots`, `barter_trades`, the spot tape, the ledger
snapshot); the runner adds no instrumentation inside the tick loop.

Corpus summary (the table footer / final CSV row group):

```text
worlds, in_envelope, out_of_envelope, degenerate,
promoted_in_envelope, emergence_rate_bps (promoted/in_envelope),
distinct_winners, winner histogram,
promotion_tick median / p90,
degenerate_promotions (MUST be 0),
conservation_failures (MUST be 0)
```

### CLI

```text
prax emergence [--worlds N] [-s SEED] [--family random|degenerate]
               [-f table|csv] [-o FILE]
```

Defaults: `--worlds 200`, `-s 18`, `--family random`. `table` prints the
per-world rows plus the summary block; `csv` emits one row per world with
the summary as a trailing comment-free section (same hand-rolled CSV style
as `metrics`/`sweep`). The command is V2-only in spirit but takes no
scenario argument — it owns its world generation. Tape flags are rejected.

## Implementation Tasks

1. Add `worldgen.rs`: `WorldEnvelope` (with `Default`), `WorldFamily`,
   `WorldProfile`/`WorldClass`, `generate_world`, sub-seed derivation,
   surplus classification.
2. Add `emergence.rs`: `run_emergence_corpus(master_seed, worlds, family,
   envelope) -> (Vec<EmergenceOutcome>, EmergenceSummary)`, outcome
   extraction, summary computation (integer bps; median/p90 by sort).
3. Extend the purism source-gate test so decision modules cannot import
   `worldgen`/`emergence` (same list as `metrics`/`sweep`/`shadow`).
4. CLI: `prax emergence` parsing, flag validation, table/CSV rendering,
   help text, CLI tests (flag rejection matrix included).
5. Tests (below).
6. Calibration run: `prax emergence --worlds 200 -s 18 -f csv` — record
   emergence rate, winner histogram, and promotion-tick spread in README
   (new section) and the plan.md Phase 2M entry. The numbers are the
   BASELINE; no code changes chase them in M18.
7. Update `plan.md` (Phase 2M, and soften the deferred "population
   scaling" item: the lab-side harness now exists; spatial-scale testing
   remains with the game), README, CLI help.

## Acceptance Tests

`praxsim-core/tests/m18_emergence_robustness.rs`:

1. `emergence_corpus_is_deterministic` — two runs of
   `(worlds=50, seed=18, random)` produce byte-identical CSV.
2. `worldgen_is_seed_pure` — regenerating world *i* alone equals world *i*
   extracted from the batch, for several indices.
3. `generator_designates_no_winner` — over a sizeable corpus, every good
   in the pool appears as an endowment and as a want with nonzero
   frequency; no good's draw frequency is structurally zero or dominant
   (bounds pinned during implementation).
4. `degenerate_worlds_never_promote` — `(worlds=50, degenerate)`: zero
   promotions, zero money units, every world classified and reported.
5. `promoted_worlds_conserve_money` — every promoted world in the default
   corpus has `money_conserved == true` and `money_units > 0`.
6. `winners_are_diverse` — the default 200-world corpus yields ≥2 distinct
   winner goods (expect more; pin the observed count as a lower bound
   during calibration).
7. `harness_reproduces_salt_and_gold_anchors` — running the outcome
   extractor over the EXISTING `menger-salt-money` and `menger-gold-money`
   scenarios yields the pinned results (promoted, tick 3, 16 units, SALT /
   GOLD winners) — proving extraction correctness against known truth.
8. `post_promotion_trades_settle_in_winner` — in promoted worlds with
   nonzero post-promotion spot trades, those trades price in the promoted
   good (count reported on the outcome row).
9. `classification_partitions_the_corpus` — in_envelope +
   out_of_envelope == worlds; rate denominator is the in-envelope count.
10. Existing suites untouched: full `cargo test` green; M3 golden
    `0x27c2_820c_7db0_795a` unchanged; M5/M6 pinned results unchanged;
    `cargo clippy -- -D warnings`; `cargo fmt --check`.

Manual checks:

```bash
cargo run -q -p praxsim -- emergence --worlds 200 -s 18 -f table | tail -20
cargo run -q -p praxsim -- emergence --worlds 50 --family degenerate -f table | tail -8
cargo run -q -p praxsim -- emergence --worlds 200 -s 18 -f csv -o emergence-baseline.csv
```

## Documentation Updates

README: an "Emergence robustness" section — what the harness measures, the
envelope, the two families, the calibration baseline table, and the
explicit caveat that the rate is a mechanism-level measurement (no spatial
frictions) whose game-side analogue is game-spec §10.3's G5 gate.

`plan.md`: Phase 2M (M18) entry when implemented; adjust the deferred
"population scaling" note.

`docs/game-spec.md`: no edits required by M18 itself; the G5 gate will
cite this harness and its baseline when the game repo exists.

## Handoff Notes

- Do not touch promotion rules, barter acceptance, or config defaults —
  measurement only. If the baseline rate is ugly, that is a RESULT, not a
  bug to fix in this milestone.
- Classification, never resampling: a generated world is never discarded.
- The generator must not privilege any good; test 3 is the guard.
- All randomness at generation time, through `Rng`, sub-seeded per world;
  zero draws inside the tick loop.
- The runner reads only public V2 surfaces; if extraction needs a new
  accessor, it must be read-only and live outside decision modules.
- Tape flags rejected on `prax emergence`; it has its own output.
- Scale floors in the generated `MengerianConfig` must scale with
  population; pin the formulas in the calibration report.
- The M3 golden and the M5/M6 pinned results are the regression tripwire:
  this milestone adds files and a command, and changes NOTHING else.
