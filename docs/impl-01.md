# Implementation Spec 01: M0 Crusoe/Autarky Kernel

Source architecture: `plan.md`

This spec is the first executable slice of `praxsim`. It is scoped to `M0` only:
one acting man, scarce means, ordinal wants, labor/leisure choice, saving, capital
formation, project completion, project abandonment, and physical capital
consumption. It deliberately excludes money, markets, prices, interest, banking,
fiat, and multi-agent exchange.

The goal is to give an implementation agent enough detail to create the first
Rust workspace and ship a deterministic, tested Crusoe simulator without
reopening the broader plan.

## Outcome

Build `~/p/praxsim`, a pure-std Rust workspace with:

- `praxsim-core`: all M0 simulation logic and tests.
- `praxsim`: thin CLI binary named `prax`.
- Three built-in M0 scenarios:
  - `crusoe-survival`
  - `crusoe-capital`
  - `crusoe-abandon`
- Table and CSV output for `prax run`.
- Invariant tests proving:
  - ordinal wants drive action selection;
  - labor is only used when a work end outranks leisure;
  - saving can fund capital formation;
  - a completed capital good raises physical productivity;
  - abandoned non-convertible capital creates real physical loss;
  - runs are deterministic from seed and scenario.

## Non-Goals

Do not implement these in this slice:

- Gold, fiat, money balances, ledgers, banks, claims, reserves, TMS.
- Order books, bids/asks, prices, reservation prices, continuous double auction.
- `AgioSchedule`, interest, loans, `NaturalRateEstimator`.
- Multi-agent society.
- TOML scenario parser.
- Serde or any external crate.
- `HashMap` in core logic.

Do not port these `galtsim` functions: `sigmoid`, `relu`, or `bisect`. M0 may
reuse only the deterministic `Rng` algorithm from `~/projects/galtsim/src/num.rs`.

## Workspace Layout

Create this tree:

```text
~/p/praxsim/
  Cargo.toml
  README.md
  praxsim-core/
    Cargo.toml
    src/
      lib.rs
      rng.rs
      good.rs
      agent.rs
      project.rs
      scenario.rs
      sim.rs
      record.rs
      report.rs
    tests/
      m0_invariants.rs
  praxsim/
    Cargo.toml
    src/
      main.rs
```

Top-level `Cargo.toml`:

```toml
[workspace]
members = [
    "praxsim",
    "praxsim-core",
]
resolver = "2"
```

`praxsim-core/Cargo.toml`:

```toml
[package]
name = "praxsim-core"
version = "0.1.0"
edition = "2021"

[dependencies]
```

`praxsim/Cargo.toml`:

```toml
[package]
name = "praxsim"
version = "0.1.0"
edition = "2021"

[[bin]]
name = "prax"
path = "src/main.rs"

[dependencies]
praxsim-core = { path = "../praxsim-core" }
```

## Domain Model

### `good.rs`

Use stable integer IDs now so M1 can add gold without rewriting every type.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GoodId(pub u16);

pub const FOOD: GoodId = GoodId(1);
pub const WOOD: GoodId = GoodId(2);
pub const NET: GoodId = GoodId(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Horizon {
    Now,
    Next,
    Later(u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stock {
    quantities: Vec<u32>,
}
```

Required `Stock` API:

```rust
impl Stock {
    pub fn new(max_good_id: u16) -> Self;
    pub fn get(&self, good: GoodId) -> u32;
    pub fn add(&mut self, good: GoodId, qty: u32);
    pub fn remove(&mut self, good: GoodId, qty: u32) -> bool;
    pub fn can_remove(&self, good: GoodId, qty: u32) -> bool;
}
```

Behavior:

- `remove` returns `false` and changes nothing if stock is insufficient.
- All stock quantities are `u32`. M0 has no floats in decision logic.
- Food does not perish in M0. Depreciation can be added later, but do not hide it
  in this slice.

### `agent.rs`

M0 has one agent, but keep `AgentId` so M1 can extend the model.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AgentId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WantKind {
    Good(GoodId),
    Leisure,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Want {
    pub kind: WantKind,
    pub horizon: Horizon,
    pub qty: u32,
    pub satisfied: bool,
}

#[derive(Clone, Debug)]
pub struct Agent {
    pub id: AgentId,
    pub scale: Vec<Want>,
    pub stock: Stock,
    pub labor_capacity: u32,
    pub hunger_deficit: u32,
}
```

Value-scale rules:

- Lower index means more urgent. There is no cardinal utility and no score.
- `qty` means one want entry can represent multiple marginal units only if the
  units are adjacent at the same rank. Prefer repeated one-unit wants in built-in
  scenarios when marginal ranking matters.
- `satisfied` is recomputed from current stock and tick-local choices. It is not
  persistent truth.

Required `Agent` API:

```rust
impl Agent {
    pub fn recompute_satisfaction(&mut self);
    pub fn first_unsatisfied_rank(&self, kind: WantKind) -> Option<usize>;
    pub fn first_unsatisfied_good_rank(&self, good: GoodId) -> Option<usize>;
    pub fn first_unsatisfied_leisure_rank(&self) -> Option<usize>;
    pub fn consume_now_wants(&mut self) -> Consumption;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Consumption {
    pub food_consumed: u32,
    pub hunger_deficit: u32,
}
```

`consume_now_wants`:

- Walk the scale from most urgent to least urgent.
- For each unsatisfied `Good(FOOD) @ Now`, consume food from stock if present.
- If food is missing, increment `hunger_deficit`.
- Mark satisfied when consumed.
- Do not consume `Next` or `Later` wants.
- `Leisure` wants are satisfied only by choosing rest during labor allocation.

### Want Satisfaction (Provision) Semantics

This rule is load-bearing for the whole M0 thesis: it is what makes a capital good
*necessary* rather than optional. State it explicitly and test it. (Without it, the
natural reading — "a `Good@Later` want is satisfied once `stock >= qty`" — lets Crusoe
stockpile hand-gathered food to cover the future and never build the net, so
`crusoe-capital` fails to form capital.)

Define each recipe's **reach** — the most distant horizon its output can provide for:

```rust
pub enum Reach { NearTerm, Distant }

fn recipe_reach(r: &Recipe) -> Reach {
    // Bare-hands recipes only provision the near term; a capital-using recipe
    // (one that requires a tool) reaches the distant future. This is the M0
    // encoding of MES Ch.1 §405: "capital formation lengthens the period of provision."
    if r.required_tool.is_some() { Reach::Distant } else { Reach::NearTerm }
}
// NearTerm covers Now and Next. Distant covers Now, Next, and Later(_).
```

A `Want` is `satisfied` per tick as follows (cleared once at tick start in step 3, then set
as the tick proceeds; never persistent across ticks):

- `Leisure @ _` — satisfied when a Rest hour is allocated to it this tick.
- `Good(g) @ Now` — satisfied when a unit of `g` is consumed from stock for it in the
  consumption step (step 4).
- `Good(g) @ Next` — satisfied when `stock.get(g) >= qty` (on-hand near-term provision),
  *or* a recipe of reach `NearTerm`/`Distant` is allocated to it this tick.
- `Good(g) @ Later(_)` — satisfied **only** when a `Distant`-reach recipe (a capital-using
  one such as `FishWithNet`) yields output allocated to it this tick. **Stock never satisfies
  a `Later` want, and hand-gathering can never reach it.**

The asymmetry on the last line is the crux. A `Later` want represents consumption at a
distant horizon; in M0 only a standing capital-using process reaches it. A pile of
hand-gathered food does **not** provision a `Later` want — otherwise Crusoe would stockpile
his way to the future and never build the net. This is the satisfaction-side complement to
restricting `GatherFood`'s rank to `Now`/`Next`: the restriction must bind on *provision*,
not only on *ranking*.

Allocation when a recipe executes: it provides the most-urgent currently-unprovided matching
want within its `reach`, consuming output quantity across as many such wants as the output
allows, most-urgent first. Deterministic (scale order); uses no productivity number in the
ranking — productivity affects only feasibility and the records.

## M0 Production and Capital

### Recipes

In `project.rs`, define physical recipes:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecipeId {
    GatherFood,
    CutWood,
    FishWithNet,
}

#[derive(Clone, Debug)]
pub struct Recipe {
    pub id: RecipeId,
    pub name: &'static str,
    pub labor: u32,
    pub input_good: Option<(GoodId, u32)>,
    pub required_tool: Option<GoodId>,
    pub output_good: GoodId,
    pub output_qty: u32,
    pub enabled: bool,
}
```

Built-in M0 recipes:

| Recipe | Labor | Inputs | Tool | Output |
| --- | ---: | --- | --- | --- |
| `GatherFood` | 1 | none | none | `FOOD x2` |
| `CutWood` | 1 | none | none | `WOOD x1` |
| `FishWithNet` | 1 | none | `NET x1` | `FOOD x5` |

Execution rules:

- A recipe can execute only if `enabled == true`.
- A recipe consumes exactly `labor` tick-local labor units.
- A recipe consumes `input_good` if present.
- A recipe requiring a tool does not consume the tool.
- Recipe outputs are added to `Agent.stock`.

### Projects

M0 needs one project template, `BuildNet`, but implement it generically enough to
add more templates later.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectTemplateId {
    BuildNet,
}

#[derive(Clone, Debug)]
pub struct ProjectTemplate {
    pub id: ProjectTemplateId,
    pub name: &'static str,
    pub input_goods: Vec<(GoodId, u32)>,
    pub required_labor: u32,
    pub output_good: GoodId,
    pub output_qty: u32,
    pub salvage_bps: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectState {
    Forming,
    Complete,
    Abandoned,
}

#[derive(Clone, Debug)]
pub struct Project {
    pub id: ProjectId,
    pub template: ProjectTemplateId,
    pub state: ProjectState,
    pub started_at: Tick,
    pub labor_advanced: u32,
    pub input_goods_committed: Vec<(GoodId, u32)>,
    pub output_good: GoodId,
    pub output_qty: u32,
    pub salvage_bps: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProjectId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tick(pub u64);
```

Built-in `BuildNet`:

- Inputs: `WOOD x2`, committed at project start.
- Required labor: `3`.
- Output: `NET x1`.
- Salvage: `5000` bps, meaning half of committed input goods can be recovered
  on abandonment, rounded down.

Project lifecycle:

1. `start_project` removes required input goods from stock and creates a
   `Forming` project.
2. `advance_project` consumes one labor unit and increments `labor_advanced`.
3. When `labor_advanced >= required_labor`, complete immediately:
   - add output good to stock;
   - set state to `Complete`;
   - increment completed project counters in the current `Record`.
4. `abandon_project`:
   - set state to `Abandoned`;
   - return salvage goods to stock using `floor(committed_qty * salvage_bps / 10000)`;
   - record unsalvaged committed goods as `capital_goods_consumed`;
   - record advanced labor as `capital_labor_consumed`.

Physical loss accounting is deliberately physical, not monetary. M0 has no
common value unit. The record stores separate lost labor and lost goods.

## Ordinal Action Planner

The planner is the core M0 behavior. It must choose one marginal use of one labor
unit at a time by comparing ranks on the agent's value scale.

### Candidate Actions

In `sim.rs` or `agent.rs`, use this internal shape:

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CandidateAction {
    Rest,
    GatherFood,
    CutWoodForProject(ProjectTemplateId),
    StartProject(ProjectTemplateId),
    AdvanceProject(ProjectId),
    FishWithNet,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankedCandidate {
    pub action: CandidateAction,
    pub rank: usize,
    pub tie_break: u8,
}
```

Candidate rank means: the rank of the highest currently unsatisfied want this
action would serve, directly or instrumentally. Lower is better.

Tie-break order:

1. Direct consumption production (`GatherFood`, `FishWithNet`)
2. Continue active capital (`AdvanceProject`)
3. Start active capital (`StartProject`)
4. Produce prerequisite input (`CutWoodForProject`)
5. Rest

The tie-break is not utility. It is deterministic ordering when two actions
serve the same ranked end.

### Instrumental Rank for Capital

`BuildNet` is not a final consumer end. It is valued because it can serve future
food wants through `FishWithNet`.

Implement:

```rust
fn instrumental_rank_for_net(agent: &Agent, recipes: &[Recipe]) -> Option<usize>
```

Rules:

- Return `None` if `FishWithNet` is disabled.
- Return `None` if the agent already has `NET`.
- Otherwise return the first unsatisfied `Good(FOOD)` want at `Later(_)`.
- Do not use numeric productivity in the rank. Productivity affects feasibility
  and later records, not the ordinal rank.

This is the M0 bridge from a capital good to the future consumer good it helps
produce.

### Per-Labor-Hour Selection

For each labor unit in a tick:

1. Re-derive stock-based satisfaction (Now/Next), preserving provisions already made
   earlier this tick (see Want Satisfaction). Do not erase action-set provisions.
2. Build all feasible candidates.
3. If no work candidate exists, rest.
4. Compare the best work candidate to `Rest`.
5. Execute work only if its rank is strictly lower than the best unsatisfied
   leisure rank.
6. If leisure has no unsatisfied rank, work may proceed if any work candidate
   exists.
7. If rest wins, stop labor allocation for the tick. Remaining labor becomes
   leisure.

Feasible candidates:

- `GatherFood`: feasible when `GatherFood` is enabled. Rank is the first
  unsatisfied `FOOD` want at `Now` or `Next`. In M0, hand-gathering is the
  near-term method; do not let it satisfy every distant want before capital can
  form.
- `FishWithNet`: feasible when enabled and stock has `NET x1`. Rank is first
  unsatisfied `FOOD` want at any horizon, including `Later(_)`.
- `CutWoodForProject(BuildNet)`: feasible when:
  - agent does not have enough wood to start `BuildNet`;
  - no `BuildNet` project is already forming;
  - `instrumental_rank_for_net` exists.
  Rank is `instrumental_rank_for_net`.
- `StartProject(BuildNet)`: feasible when:
  - enough wood is available;
  - no `BuildNet` project is already forming;
  - agent does not already have `NET`;
  - `instrumental_rank_for_net` exists.
  Starting is administrative plus the first advance in the same labor unit:
  remove inputs, create the project, increment `labor_advanced` by 1, decrement
  available labor by 1, and count one `project_actions`.
- `AdvanceProject`: feasible for each `Forming` project if its instrumental
  rank still exists.
- `Rest`: feasible when an unsatisfied leisure want exists. Rank is first
  unsatisfied leisure rank. If no leisure want exists, rest should not block
  work.

Abandonment rule:

- At the start of each tick after scenario events, inspect each `Forming`
  project.
- If its instrumental rank is `None`, abandon it.
- If its instrumental rank is worse than the first unsatisfied leisure rank,
  abandon it.
- Otherwise keep it forming.

This is the Crusoe version of convertibility: an unfinished capital line is
continued only while its future consumer end still outranks immediate
alternatives. Lost committed inputs and advanced labor are real capital
consumption.

## Scenarios

Implement built-ins in `scenario.rs`. Do not implement a TOML parser in M0.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScenarioName {
    CrusoeSurvival,
    CrusoeCapital,
    CrusoeAbandon,
}

#[derive(Clone, Debug)]
pub struct Scenario {
    pub name: &'static str,
    pub seed: u64,
    pub periods: u64,
    pub agent: Agent,
    pub recipes: Vec<Recipe>,
    pub project_templates: Vec<ProjectTemplate>,
    pub initial_projects: Vec<Project>,
    pub events: Vec<Event>,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub tick: Tick,
    pub kind: EventKind,
}

#[derive(Clone, Debug)]
pub enum EventKind {
    DisableRecipe(RecipeId),
}
```

### `crusoe-survival`

Purpose: prove direct production and consumption work without capital.

Configuration:

- `seed = 1`
- `periods = 12`
- initial stock: `FOOD x0`, `WOOD x0`, `NET x0`
- labor capacity: `3`
- recipes: `GatherFood` and `CutWood` enabled; `FishWithNet` enabled but
  unreachable without net.
- wants, in order:
  1. `FOOD @ Now` repeated once
  2. `FOOD @ Next` repeated once
  3. `Leisure @ Now` repeated twice
  4. `FOOD @ Later(3)` repeated once

Expected behavior:

- Crusoe gathers food when food wants outrank leisure.
- Crusoe rests once leisure outranks additional production.
- No project starts.
- No capital is consumed.

### `crusoe-capital`

Purpose: prove saving and capital formation.

Configuration:

- `seed = 2`
- `periods = 20`
- initial stock: `FOOD x1`, `WOOD x0`, `NET x0`
- labor capacity: `4`
- all recipes enabled.
- wants, in order:
  1. `FOOD @ Now` repeated once
  2. `FOOD @ Next` repeated twice
  3. `FOOD @ Later(3)` repeated six times
  4. `Leisure @ Now` repeated once
  5. `FOOD @ Later(6)` repeated three times
  6. `Leisure @ Now` repeated four times

Expected behavior:

- Crusoe first covers urgent food wants.
- Crusoe cuts enough wood for `BuildNet`.
- Crusoe starts and completes `BuildNet`.
- After net completion, at least one tick uses `FishWithNet`.
- Average food output per labor after net completion is higher than before net
  completion. This can be measured from records; do not use it in decisions.
- `capital_goods_consumed == 0` and `capital_labor_consumed == 0`.

### `crusoe-abandon`

Purpose: prove real capital consumption on an abandoned non-convertible project.

Configuration:

- `seed = 3`
- `periods = 12`
- initial stock: `FOOD x2`, `WOOD x0`, `NET x0`
- labor capacity: `1`
- all recipes initially enabled.
- wants, in order:
  1. `FOOD @ Now` repeated once
  2. `FOOD @ Later(4)` repeated once
  3. `Leisure @ Now` repeated twice
- initial projects:
  - one `Forming BuildNet` with `WOOD x2` already committed,
    `labor_advanced = 1`, `started_at = Tick(0)`, and `salvage_bps = 5000`.
- event at `Tick(1)`: `DisableRecipe(FishWithNet)`

Expected behavior:

- Crusoe begins the run with `BuildNet` already forming.
- When `FishWithNet` is disabled, the forming net loses its instrumental rank.
- The forming project is abandoned.
- Some committed wood is salvaged.
- Some committed wood and all advanced labor are recorded as consumed capital.
- No completed net exists by the end.

## Simulation Loop

Implement in `sim.rs`:

```rust
pub struct World {
    pub tick: Tick,
    pub agent: Agent,
    pub recipes: Vec<Recipe>,
    pub project_templates: Vec<ProjectTemplate>,
    pub projects: Vec<Project>,
    pub records: Vec<Record>,
    rng: Rng,
}

impl World {
    pub fn from_scenario(scenario: Scenario) -> Self;
    pub fn run(&mut self, periods: u64);
    pub fn step(&mut self);
}
```

`step` order:

1. Apply events for `tick`.
2. Abandon forming projects whose instrumental rank is gone or now worse than
   leisure.
3. Recompute satisfaction.
4. Consume `Now` food wants.
5. Allocate labor one unit at a time using the ordinal action planner.
6. Complete any project whose required labor has been met.
7. Build and append `Record`.
8. Increment `tick`.

Consumption (step 4) precedes production (step 5), so goods produced in a tick are available
for consumption only from the next tick. A scenario that starts with zero food therefore logs
a tick-0 `hunger_deficit` even though Crusoe gathers that tick; this is intended, not a bug.
`crusoe-capital` and `crusoe-abandon` seed initial food to avoid it; `crusoe-survival` does
not, and its tick-0 deficit is acceptable. `Agent.hunger_deficit` is a cumulative diagnostic
counter only — it must never enter the ordinal planner.

The `Rng` is present for deterministic future heterogeneity, but M0 built-ins
should not need random draws in the hot loop. If used during scenario
construction, consume it in a fixed order and test determinism.

## Records and Reporting

### `record.rs`

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub tick: u64,
    pub food: u32,
    pub wood: u32,
    pub nets: u32,
    pub labor_used: u32,
    pub leisure_taken: u32,
    pub food_consumed: u32,
    pub hunger_deficit: u32,
    pub active_projects: u32,
    pub completed_projects: u32,
    pub abandoned_projects: u32,
    pub capital_labor_consumed: u32,
    pub capital_goods_consumed: u32,
    pub gather_actions: u32,
    pub cut_wood_actions: u32,
    pub fish_actions: u32,
    pub project_actions: u32,
}
```

Record fields are per-tick except stock fields (`food`, `wood`, `nets`) and
active project count, which are end-of-tick snapshots.

### `report.rs`

Support:

```rust
pub enum OutputFormat {
    Table,
    Csv,
}

pub fn render(records: &[Record], format: OutputFormat) -> String;
```

Table output may be simple fixed-width text. CSV must include a header row and
one row per record.

M0 does not need JSON.

## CLI

`praxsim/src/main.rs` implements:

```text
prax help
prax scenarios
prax run <scenario> [-p PERIODS] [-s SEED] [-f table|csv] [-o FILE]
```

Rules:

- Default format is `table`.
- `-p` overrides built-in periods.
- `-s` overrides built-in seed.
- `-o` writes output to a file; otherwise print to stdout.
- Unknown scenario or flag returns non-zero and prints a concise error.
- `help` lists commands and examples.
- `scenarios` lists the three built-ins and one-line descriptions.

Examples that must work:

```bash
cargo run -p praxsim -- run crusoe-survival
cargo run -p praxsim -- run crusoe-capital -f table
cargo run -p praxsim -- run crusoe-abandon -f csv
cargo run -p praxsim -- scenarios
```

## Tests

### Unit Tests

Place module-local unit tests near the relevant code:

- `rng_is_deterministic`
  - Two `Rng::new(42)` instances produce the same first five `next_u64`
    values.
- `stock_remove_is_atomic`
  - Removing too much returns false and leaves stock unchanged.
- `consume_now_wants_respects_scale`
  - Food stock satisfies urgent `Now` food wants in scale order.
- `labor_stops_when_leisure_outranks_work`
  - With leisure ranked above future food, no extra food is produced after now
    food is satisfied.
- `capital_project_requires_saved_inputs`
  - `BuildNet` cannot start before `WOOD x2` exists.
- `abandonment_returns_only_salvage`
  - Abandoning a half-salvage project returns floor-half committed wood and
    records the rest as consumed.

### Integration Tests

Create `praxsim-core/tests/m0_invariants.rs`.

Required tests:

1. `crusoe_survival_has_no_projects`
   - Run `crusoe-survival`.
   - Assert no completed or abandoned projects.
   - Assert total `capital_labor_consumed == 0`.
   - Assert total `capital_goods_consumed == 0`.

2. `crusoe_capital_completes_net`
   - Run `crusoe-capital`.
   - Assert final `nets >= 1`.
   - Assert at least one `completed_projects > 0` record.
   - Assert total `fish_actions > 0`.
   - Assert no capital consumed.

3. `crusoe_capital_raises_productivity`
   - Run `crusoe-capital`.
   - Compute food output per food-producing labor before first `nets > 0`.
   - Compute the same after first `nets > 0`.
   - Assert post-net productivity is higher.
   - This is a metric assertion only; no decision code may read it.

4. `crusoe_abandon_consumes_capital`
   - Run `crusoe-abandon`.
   - Assert at least one abandoned project.
   - Assert final `nets == 0`.
   - Assert total `capital_labor_consumed > 0`.
   - Assert total `capital_goods_consumed > 0`.

5. `scenario_runs_are_deterministic`
   - Run `crusoe-capital` twice with the same seed and periods.
   - Assert `Vec<Record>` equality.

6. `golden_m0_series_is_stable`
   - Run `crusoe-capital` with default seed and periods.
   - Hash records with a stable hand-written FNV-1a helper in the test.
   - Store the expected hash literal after the first correct implementation.
   - The hash should change only when behavior intentionally changes.

## Purism Checks

After implementation, these searches should have no matches in `praxsim-core/src`
except where explicitly allowed:

```bash
! rg "sigmoid|bisect|saving_fraction|investment_fraction|equation" praxsim-core/src
! rg "HashMap" praxsim-core/src
! rg "Gold|Money|Bank|Ledger|Claim|Reserve|Interest|Agio|NaturalRate" praxsim-core/src
```

Allowed exceptions:

- `Agio` and `NaturalRate` may appear in comments only if the comment says they
  are out of scope for M0. Prefer not mentioning them in M0 source.
- `Money` may appear in README prose only when describing future milestones, not
  in core source.

## README

Create a short `README.md` with:

- project purpose in one paragraph;
- M0 scope;
- commands:

```bash
cargo test
cargo run -p praxsim -- run crusoe-capital
cargo run -p praxsim -- run crusoe-abandon -f csv
```

Do not turn README into a theory essay. `plan.md` holds the full theory.

## Implementation Order

1. Create workspace and empty crates.
2. Implement `rng.rs` by copying only `Rng` from `galtsim/src/num.rs`.
3. Implement `good.rs` and stock tests.
4. Implement `agent.rs` wants, satisfaction, and consumption tests.
5. Implement `project.rs` recipes, templates, project lifecycle, and loss
   accounting tests.
6. Implement `scenario.rs` built-ins.
7. Implement `sim.rs` world, tick loop, candidate planner, and records.
8. Implement `report.rs`.
9. Implement CLI.
10. Add integration tests and golden hash.
11. Run formatting, tests, and purism searches.

## Definition of Done

The M0 implementation is complete when all of these pass from `~/p/praxsim`:

```bash
cargo fmt --check
cargo build
cargo test
cargo run -p praxsim -- run crusoe-survival
cargo run -p praxsim -- run crusoe-capital -f table
cargo run -p praxsim -- run crusoe-abandon -f csv
! rg "sigmoid|bisect|saving_fraction|investment_fraction|equation" praxsim-core/src
! rg "HashMap" praxsim-core/src
! rg "Gold|Money|Bank|Ledger|Claim|Reserve|Interest|Agio|NaturalRate" praxsim-core/src
```

The three negated `rg` commands should print no matches. If one prints a match, either
remove the term or document why it is harmless M0 prose outside decision logic.

## Handoff Notes for the Agent

- Keep the implementation small. M0 should prove the action/capital kernel, not
  anticipate every later abstraction.
- Use integer quantities and ordinal ranks. Do not introduce utility scores,
  prices, rates, or money placeholders.
- The action planner can be simple, but it must be rank-driven and deterministic.
- If a choice is ambiguous, prefer the behavior that makes the invariant tests
  clearer and the later M1 extension easier.
- Known limitation, by design: M0 makes capital *necessary* by gating distant-horizon
  provision behind a capital-using recipe (the `reach` rule), not by the true reason — a
  productivity gain economizes labor and frees hours for leisure wants higher on the scale.
  A myopic one-hour planner cannot see that whole-tick trade-off. M1+ should let capital be
  chosen because it economizes labor (a path-cost comparison) and retire the horizon gate.
  Do not over-engineer that in M0.
- Do not add dependencies to avoid writing small parsers or formatters.
