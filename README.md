# praxsim

A praxeology-consistent agent-based society simulator (Rust CLI). It starts from the
Crusoe model — one acting man, scarce means, ordinal wants, labor/leisure, saving, and
capital formation — and grows from there. The full theory and roadmap live in the parent
directory's `plan.md`; this repository is the executable kernel.

## Milestones

- M0 is the Crusoe/autarky kernel: one agent, ordinal value scales, labor/leisure
  choice, saving, capital formation, project completion, project abandonment, and
  physical capital consumption.
- M1 adds a designated-gold spot market society: multiple agents, per-good order
  books for non-money goods, ordinal reservation bids/asks, adaptive posting
  beliefs, market records, and trade tape output.
- M2 adds sound-money intertemporal exchange and capital structure: present
  gold for future gold loans, debt settlement by transfer of existing gold,
  ordinal agio schedules, labor hiring, timed capitalist projects, project sale
  proceeds, and read-only rate/structure metrics.
- M2.5 adds ordinal project-bundle appraisal: a cash-poor entrepreneur borrows
  real commodity credit to fund a roundabout project it values — appraised by an
  ordinal borrow/build/sell/repay counterfactual, never a scalar present-value —
  reserves that gold for the chosen project, sells real output, and settles the
  project debt. Still sound commodity money (banks/fiat begin in M3).
- M3 adds ledger-tracked money composition: public specie, bank demand claims,
  fiat, reserves, time deposits, TMS, commodity credit vs circulation credit,
  banks and fiduciary media, an issuer and fiat base, named first-receiver
  Cantillon routing, a sound/fractional/suspended/fiat regime ladder, a
  credit-disabled shadow counterfactual, and ABCT boom/bust records.
- M4 adds a read-only quantitative instrument for M3: distribution, price, labor,
  money-audit, bank-audit, and parameter-sweep reports. These measurements never
  feed back into agent decisions.
- M5 adds a barter-to-commodity-money V2 milestone: agents start with no
  designated money, trade goods for goods, derive saleability only from realized
  barter acceptance, promote SALT to commodity money, and then trade other goods
  against the emerged salt money. This is the non-gold control.
- M6 adds the physical-gold emergence control: gold starts as ordinary stock,
  participates in barter like FOOD, WOOD, SALT, CLOTH, and ORE, wins saleability,
  and is promoted into the existing gold money-balance representation. This is a
  sound-gold emergence control, not a fiat displacement claim.
- M7 bridges emerged gold into M3: the ledger starts from the exact M6
  gold-promotion endowment, then a separate fiat-displacement scenario applies a
  tick-0 fiscal fiat event. Ordinary payments spend fiat before specie, so first
  receivers retain emerged gold while fiat circulates.
- M8 adds the emerged-gold credit ladder: the M6 bridge remains intact while a
  separate credit-cycle cohort is appended so bank fiduciary credit and fiat
  circulation credit can run through the existing M3 shadow-gap and boom/bust
  machinery.
- M9 adds emerged-gold reserve-leash and suspension scenarios: a nonzero-reserve
  convertible bank is constrained by its reserve ratio, then suspended
  convertibility cuts that capacity leash and widens bank credit without fiat.
- M10 adds demand-claim redemption and deterministic bank-run queues: claim
  holders request specie, convertible banks honor requests until reserves are
  exhausted, and suspended redemption refuses conversion without fiat.
- M11 adds explicit public spot tender acceptance: a specie-only refusal control
  and a fiat-and-specie legal-tender scenario share the same emerged-gold fiat
  print, then the payment tape shows which medium settled spot trades.
- M12 adds explicit public commodity-debt discharge tender: a specie-only
  refusal control and a fiat-and-specie legal-tender scenario share the same
  emerged-gold fiat print and seeded commodity debt, then the debt-payment tape
  shows which medium discharged the debt.
- M13 adds explicit suspended bank-claim commodity-debt discharge tender: after
  redemption is suspended and refused, one unredeemable bank claim either cannot
  or can discharge a public commodity debt depending on the debt-tender rule.
- M14 adds explicit suspended bank-claim spot tender: after redemption is
  suspended and refused, one unredeemable bank claim either cannot or can buy a
  public spot good depending on the spot-tender rule.
- M15 adds explicit bank-loan repayment tender after suspended redemption: an
  already-existing bank debt is made due after refused redemption, and tendering
  the bank's own claim retires the claim and bank principal instead of making a
  public transfer.
- M16 adds explicit issuer fiat-credit repayment tender: an already-existing
  issuer fiat-credit debt is made due, fiat tender retires returned fiat and
  issuer credit principal, and fiat refusal leaves the overhang in circulation.
- M17 adds explicit labor-wage tender: fiat-credit employers either cannot pay
  workers with fiat at the wage surface, severing the credit-to-structure boom,
  or can pay fiat wages exactly as in the base run.
- M18 adds the emergence-robustness harness: a deterministic randomized world
  generator plus a batch runner that measures whether commodity money emerges
  from the unchanged barter/promotion machinery on untuned multi-agent casts,
  and correctly fails to emerge on degenerate worlds. Measurement only — it
  changes no promotion rule and asserts no target on the rate (see
  [Emergence robustness](#emergence-robustness)).
- M19 adds the emergence-conditions study: a `--vary` Cartesian sweep mode and a
  new demand-breadth-skew worldgen axis, used to map the dose-response of money
  emergence across promotion floors, patience, demand asymmetry, and time budget.
  Still measurement only — nothing re-defaults in M19 itself; the M18 baseline
  reproduces bit-for-bit. Findings and the recommended G5 envelope are written
  up in [`docs/emergence-study.md`](docs/emergence-study.md).
- M20 adopts the study's recommended envelope as the harness default: the
  demand-breadth skew fallback becomes 7500 bps (rate 2250 bps with quality
  intact and zero false positives) while every promotion floor, formula, and
  the tick budget stay untouched. The M18 symmetric baseline remains
  reachable byte-for-byte via an explicit `--vary demand-breadth-skew-bps=0`
  and keeps its own golden.
- M21 adds tax receivability, the state's counter-lever: a per-agent tax
  liability payable only in the media the state names, levied on agents who
  never agreed to anything. The tax is an ordinary `DebtContract` (issuer
  lender, zero principal, the levy as `due`), so the existing payables view is
  the demand mechanism — no parallel liability system. The headline scenario
  closes a full chartalist circuit by composition of already-proven parts: the
  issuer prints fiat to an employer, spot tender refuses fiat everywhere, wages
  may settle in fiat, and a fiat-only tax falls due on a worker who would
  otherwise stay leisured — pulling them into fiat-wage work that makes fiat
  circulate and return to the issuer. Remove the tax and the worker never works
  (the falsification twin). See [Emerged-gold tax
  receivability](#emerged-gold-tax-receivability).

## V2 scenario

| Scenario | Description | Example |
| --- | --- | --- |
| `menger-salt-money` | Non-gold control where salt becomes commodity money through realized saleability. | `cargo run -p praxsim -- run menger-salt-money -f table` |
| `menger-gold-money` | Physical-gold control where gold starts as stock and emerges as commodity money. | `cargo run -p praxsim -- run menger-gold-money -f table` |

V2 reports include the barter phase, the promotion tick, the emerged money good,
post-promotion spot trades, live quote counts, and the conserved money-unit total.
In `menger-gold-money`, all 16 gold units are physical `stock[GOLD]` before
promotion; every `Agent.gold` money balance is zero and records show
`money_good = None` with `total_money_units = 0`. At tick 3, gold promotes once:
the 16 stock units move into `Agent.gold`, `GOLD` leaves the traded-good books,
and later spot trades are WOOD, CLOTH, or ORE priced in gold. Gold's promotion
snapshot is 9 acceptances, 5000 bps share, 6 acceptor agents, and 4 counterpart
goods; the runner-up is FOOD with 4 acceptances, 2222 bps share, 2 acceptor
agents, and 1 counterpart good. The V2 tapes expose realized barter swaps,
saleability snapshots, and post-money spot trades:

```bash
cargo run -p praxsim -- run menger-salt-money -f table
cargo run -p praxsim -- run menger-salt-money -f csv
cargo run -p praxsim -- run menger-salt-money --barter-tape
cargo run -p praxsim -- run menger-salt-money --saleability-tape
cargo run -p praxsim -- run menger-salt-money --spot-tape
cargo run -p praxsim -- run menger-gold-money -f table
cargo run -p praxsim -- run menger-gold-money -f csv
cargo run -p praxsim -- run menger-gold-money --barter-tape
cargo run -p praxsim -- run menger-gold-money --saleability-tape
cargo run -p praxsim -- run menger-gold-money --spot-tape
```

## Emergence robustness

The M5/M6 results above run on a hand-built ten-agent cast authored so the proof
is clean. The `prax emergence` harness asks the harder question: does commodity
money emerge from the **unchanged** barter / saleability / promotion machinery on
worlds nobody tuned, and does it correctly **fail** to emerge where it shouldn't?
It is a measurement instrument in the M4 tradition — it changes no promotion rule,
no `MengerianConfig` default, and no existing scenario, and it asserts no target on
the emergence rate. The rate is reported as the baseline.

**What it measures.** A deterministic randomized generator builds many V2 casts and
runs each 40 ticks through the existing machinery, then extracts a per-world outcome
(promoted? which good? at which tick? money units conserved?) from the public V2
surfaces only. All randomness is consumed at world-generation time from the
`Rng` (xorshift64\*), sub-seeded per world index; the tick loop draws nothing, so two
runs with the same arguments are byte-identical. The generator privileges no good: it
draws a candidate subset of the static pool `{gold, food, wood, salt, cloth, ore}` and
distributes endowments and wants across the draw uniformly — there is no per-good bias
constant anywhere in it.

**The envelope** (default parameter ranges, drawn uniformly per world):

| Parameter | Range |
| --- | --- |
| population | 6–40 |
| candidate goods | 3–6 |
| endowed goods per agent | 1–2 |
| endowment quantity | 1–4 |
| wants per agent | 1–6 |
| future-want share | 3000 bps |

The generated `MengerianConfig` is the salt config with two floors scaled to
population so a 40-agent world cannot promote on a 6-agent quorum:
`min_total_acceptances = max(12, population)` and
`min_acceptor_agents = max(3, population * 3 / 10)`.

**The two families.** `random` seeds gains from trade by construction of preferences
(wants sit on non-held goods; a `future_want_share` fraction of agents carry a larger
`Later`-horizon store-of-value want on a randomly drawn good). `degenerate` is the
true-negative control: identical endowments and self-satisfied wants, zero gains from
barter — a mechanically valid world in which no good should ever promote. Worlds are
classified, never resampled (`InEnvelope` iff `surplus_goods >= 2`); the rate is
computed over the in-envelope subset.

**Default baseline (M20 envelope: demand-breadth skew 7500 bps, all floors
unchanged)** — adopted from the M19 study's recommendation
(`docs/emergence-study.md`): asymmetry is the Goodhart-safe lever, raising
the rate while *improving* quality. (`cargo run -p praxsim -- emergence
--worlds 200 -s 18`):

| Metric | Value |
| --- | --- |
| worlds / in-envelope / out-of-envelope | 200 / 200 / 0 |
| promotions (in-envelope) | 45 |
| emergence rate | 2250 bps (22.5%) |
| distinct winners | 5 (gold 27, food 10, wood 5, cloth 2, salt 1; ore 0) |
| promotion tick — median / p90 | 3 / 4 |
| money-use share / winner-share median | 10000 bps / 5000 bps |
| degenerate promotions | 0 (must be 0) |
| conservation failures | 0 (must be 0) |

**The M18 symmetric baseline remains reachable** with an explicit
`--vary demand-breadth-skew-bps=0` (the skew target is drawn from a forked
per-world stream, so skew 0 reproduces the M18 worlds byte-identically):
1050 bps (21/200), winners gold 9 / food 5 / wood 4 / cloth 2 / salt 1,
tick median 4 / p90 6 — golden-pinned in `m19_emergence_study.rs`.
Reproduction note: the M19 study's H1/H2/H4 tables were measured against
the skew-0 baseline; reproducing them after M20 requires adding
`--vary demand-breadth-skew-bps=0` to those commands.

The degenerate control (`emergence --worlds 50 --family degenerate`) yields 0
in-envelope worlds and 0 promotions. The harness also reproduces the hand-built
anchors exactly — salt and gold each promote at tick 3 with 16 conserved money units —
proving the extractor against known truth.

```bash
cargo run -p praxsim -- emergence --worlds 200 -s 18 -f table
cargo run -p praxsim -- emergence --worlds 50 --family degenerate -f table
cargo run -p praxsim -- emergence --worlds 200 -s 18 -f csv -o emergence-baseline.csv
```

**Caveat.** This is a mechanism-level measurement on a single shared barter book with
no spatial structure, encounter topology, spoilage, or transport frictions. The
baseline rate is therefore a property of the kernel's preference/saleability mechanics,
not a prediction about a spatial economy. Its game-side analogue is `game-spec.md`
§10.3's G5 gate, which re-runs this same emergence measurement under those frictions and
applies a post-tuning acceptance target (M18 itself applies none).

### Emergence-conditions study (`--vary`)

M19 extends the harness with a deterministic Cartesian sweep mode that answers
M18's open question — **under what conditions does money emerge?** — without
changing any default. Every studied variation flows through `--vary KEY=V1,V2,...`
(repeatable); the shipped defaults still reproduce the M18 baseline bit-for-bit.

```bash
cargo run -p praxsim -- emergence --vary demand-breadth-skew-bps=0,2500,5000,7500 -f csv
cargo run -p praxsim -- emergence --vary promotion-threshold-bps=1500,2500,3500,4500 --vary lead-margin-bps=500,1000,1500 -f csv
```

`--vary` keys: `promotion-threshold-bps`, `lead-margin-bps`,
`min-counterpart-goods`, `stability-ticks`, `indirect-min-share-bps`,
`min-total-acceptances-floor`, `min-acceptor-share-bps`, `future-want-share-bps`,
`demand-breadth-skew-bps`, `periods`. Combos run in deterministic Cartesian order;
every combo uses the **same** master seed and world count (paired comparison) and
is paired with an automatic 50-world degenerate control. `--vary` emits one combo
row per combination:

```text
<combo key=value columns>, worlds, in_envelope, promoted, emergence_rate_bps,
distinct_winners, promotion_tick_median, promotion_tick_p90,
money_use_share_bps, winner_share_median_bps, degenerate_promotions,
conservation_failures
```

The new `demand-breadth-skew-bps` axis (default 0 → zero extra RNG draws → M18
worlds byte-identical) boosts, per world, one **randomly drawn** good's appearance
in want scales — a saleability differential, no good designated globally. The skew
target and per-want redirect rolls are drawn from an **isolated** RNG stream, so
positive-skew worlds stay paired world-for-world with the skew-0 baseline (only
redirected want values differ). The two
quality aggregates (`money_use_share_bps`, `winner_share_median_bps`) are the
Goodhart guards over promoted in-envelope worlds; empty-promotion combos report
blank quality fields, not zeros.

**Headline curves** (seed 18, in-envelope rate in bps; full tables and verdicts in
[`docs/emergence-study.md`](docs/emergence-study.md)):

| Hypothesis (axis) | dose → response | verdict |
| --- | --- | --- |
| H1 floors (promotion-threshold 4500→2500) | 1050 → 2000 | supported (Goodhart-risk lever) |
| H2 patience (future-want-share 0→9000) | 1050 = 1050 = 1050 = 1050 | refuted (null) |
| H3 asymmetry (demand-breadth-skew 0→7500) | 1050 → 2250 (monotone), winner==target ≥96% | supported (Goodhart-safe lever) |
| H4 time (periods 40→160) | 1050 = 1050 = 1050 | refuted |

H3 is a clean monotone dose-response: the skew target and redirect rolls are drawn
from an isolated stream, so positive-skew worlds are paired world-for-world with
the skew-0 baseline and the rate change is attributable to demand asymmetry alone.
H3 × H1 is roughly additive: strict floors **and** symmetric (Mengerian-desert)
worlds both depress the baseline, independently. Recommended G5 starting envelope:
a `demand-breadth-skew` floor of 5000–7500 (which roughly doubles the rate to
**2380 bps** at 500 worlds while *improving* promotion quality), default config
floors, 40 ticks. See [`docs/emergence-study.md`](docs/emergence-study.md) for the dose-response
tables, per-hypothesis verdicts, the H3×H1 reading, quality trajectories, the
recommended envelope, and future work.

## M3 scenarios

M3 table output includes money composition, bank/fiat credit, project cycle
counts, capital consumption, Cantillon deltas, and the shadow rate gap.

| Scenario | Description | Example |
| --- | --- | --- |
| `commodity-credit-neutral` | Sound-gold commodity credit without fiduciary or fiat expansion. | `cargo run -p praxsim -- run commodity-credit-neutral -f table` |
| `fractional-reserve` | Convertible bank demand-claim credit that opens a shadow loan-rate gap. | `cargo run -p praxsim -- run fractional-reserve -f table` |
| `suspension-of-convertibility` | Fractional banking followed by suspended redemption and wider credit. | `cargo run -p praxsim -- run suspension-of-convertibility -f table` |
| `fiat-credit-expansion` | Fiat credit boom, stop, abandonment, and capital consumption. | `cargo run -p praxsim -- run fiat-credit-expansion -f table` |
| `fiat-fiscal-cantillon` | Fiat fiscal issuance routed to named first receivers without forced credit bust. | `cargo run -p praxsim -- run fiat-fiscal-cantillon -f table` |
| `cantillon-isolation` | Narrow first-receiver fiat injection and realized wealth redistribution. | `cargo run -p praxsim -- run cantillon-isolation -f table` |
| `emerged-gold-sound-control` | M3 sound-gold ledger bridge from the M6 emerged-gold endowment. | `cargo run -p praxsim -- run emerged-gold-sound-control -f table` |
| `emerged-gold-fiat-displacement` | Tick-0 fiscal fiat routed to first receivers and spent before emerged-gold specie. | `cargo run -p praxsim -- run emerged-gold-fiat-displacement -f table` |
| `emerged-gold-fiat-refusal-control` | Emerged-gold fiat issue with specie-only spot acceptance. | `cargo run -p praxsim -- run emerged-gold-fiat-refusal-control --payment-tape` |
| `emerged-gold-fiat-legal-tender` | Emerged-gold fiat issue with fiat legal-tender spot acceptance. | `cargo run -p praxsim -- run emerged-gold-fiat-legal-tender --payment-tape` |
| `emerged-gold-fiat-debt-refusal-control` | Emerged-gold fiat debt with specie-only discharge. | `cargo run -p praxsim -- run emerged-gold-fiat-debt-refusal-control --debt-payment-tape` |
| `emerged-gold-fiat-debt-legal-tender` | Emerged-gold fiat debt with fiat-and-specie legal-tender discharge. | `cargo run -p praxsim -- run emerged-gold-fiat-debt-legal-tender --debt-payment-tape` |
| `emerged-gold-bank-claim-debt-refusal-control` | Suspended bank claim refused for public commodity-debt discharge. | `cargo run -p praxsim -- run emerged-gold-bank-claim-debt-refusal-control --debt-payment-tape` |
| `emerged-gold-bank-claim-debt-legal-tender` | Suspended bank claim discharges public commodity debt at par. | `cargo run -p praxsim -- run emerged-gold-bank-claim-debt-legal-tender --debt-payment-tape` |
| `emerged-gold-bank-claim-spot-refusal-control` | Suspended bank claim refused for public spot purchase. | `cargo run -p praxsim -- run emerged-gold-bank-claim-spot-refusal-control --payment-tape` |
| `emerged-gold-bank-claim-spot-legal-tender` | Suspended bank claim buys a public spot good at par. | `cargo run -p praxsim -- run emerged-gold-bank-claim-spot-legal-tender --payment-tape` |
| `emerged-gold-bank-loan-repayment-refusal-control` | Suspended bank loan repayment refuses the unredeemable claim. | `cargo run -p praxsim -- run emerged-gold-bank-loan-repayment-refusal-control --bank-repayment-tape` |
| `emerged-gold-bank-loan-repayment-claim-tender` | Suspended bank accepts its own claim in loan repayment. | `cargo run -p praxsim -- run emerged-gold-bank-loan-repayment-claim-tender --bank-repayment-tape` |
| `emerged-gold-fractional-reserve` | Emerged-gold bridge with convertible bank fiduciary credit. | `cargo run -p praxsim -- run emerged-gold-fractional-reserve -f table` |
| `emerged-gold-fiat-credit-expansion` | Emerged-gold bridge with fiat credit boom, stop, bust, and capital consumption. | `cargo run -p praxsim -- run emerged-gold-fiat-credit-expansion -f table` |
| `emerged-gold-issuer-repayment-fiat-refusal-control` | Issuer refuses fiat repayment, leaving the fiat-credit overhang. | `cargo run -p praxsim -- run emerged-gold-issuer-repayment-fiat-refusal-control --issuer-repayment-tape` |
| `emerged-gold-issuer-repayment-fiat-tender` | Issuer accepts returned fiat, retiring fiat credit principal. | `cargo run -p praxsim -- run emerged-gold-issuer-repayment-fiat-tender --issuer-repayment-tape` |
| `emerged-gold-fiat-wage-refusal-control` | Fiat-credit employers face specie-only labor-wage tender. | `cargo run -p praxsim -- run emerged-gold-fiat-wage-refusal-control --wage-payment-tape` |
| `emerged-gold-fiat-wage-legal-tender` | Fiat-credit employers can pay fiat wages at par. | `cargo run -p praxsim -- run emerged-gold-fiat-wage-legal-tender --wage-payment-tape` |
| `emerged-gold-tax-specie-control` | Specie-only tax settles into the issuer vault; public specie and TMS fall, the commodity base is conserved. | `cargo run -p praxsim -- run emerged-gold-tax-specie-control --tax-tape` |
| `emerged-gold-tax-fiat-unpayable-defaults` | Fiat-only tax defaults on a specie-rich, fiat-less agent: receivability, not wealth, gates discharge. | `cargo run -p praxsim -- run emerged-gold-tax-fiat-unpayable-defaults --tax-tape` |
| `emerged-gold-tax-drives-fiat-labor` | A fiat-only tax pulls a leisured worker into fiat-wage labor; the wage and the tax settle in fiat and the fiat returns to the issuer. | `cargo run -p praxsim -- run emerged-gold-tax-drives-fiat-labor --tax-tape` |
| `emerged-gold-no-tax-idle-control` | The falsification twin: with the levy removed and nothing else changed, the worker stays idle and the employer's fiat sits unused. | `cargo run -p praxsim -- run emerged-gold-no-tax-idle-control --labor-tape` |
| `emerged-gold-reserve-leash-control` | Emerged-gold bridge with a reserve-ratio-constrained convertible bank. | `cargo run -p praxsim -- run emerged-gold-reserve-leash-control -f table` |
| `emerged-gold-suspension-of-convertibility` | Emerged-gold bridge where suspended redemption widens bank credit. | `cargo run -p praxsim -- run emerged-gold-suspension-of-convertibility -f table` |
| `emerged-gold-redemption-run` | Emerged-gold bank run where demand-claim redemption exhausts reserves. | `cargo run -p praxsim -- run emerged-gold-redemption-run --redemption-tape` |
| `emerged-gold-suspended-redemption` | Emerged-gold suspended redemption refuses demand-claim conversion. | `cargo run -p praxsim -- run emerged-gold-suspended-redemption --redemption-tape` |

### Emerged-gold M3 bridge

M6 selected gold through realized barter saleability and promoted 16 physical
gold units into `Agent.gold`. M7 starts M3 from that promoted endowment: all
16 units enter the public-specie ledger, `stock[GOLD]` is zero, and no bank
claims or fiat exist at construction.

The fiat-displacement scenario starts from the same sound-gold bridge state,
then applies three tick-0 events: switch the regime to fiat, enable fiscal
issuance, and print 8 fiat units to agents 7 and 8. The existing ledger payment
order spends fiat before demand claims before specie, so their first purchases
pay out fiat while their public specie remains 4 each. This is a narrow
fiat-first displacement control against emerged gold; it is not fractional
banking, an ABCT replay from emergent money, or a legal-tender, redemption, or
confiscation model.

```bash
cargo run -p praxsim -- run emerged-gold-sound-control -f table
cargo run -p praxsim -- run emerged-gold-fiat-displacement -f table
cargo run -p praxsim -- run emerged-gold-fiat-displacement --money-tape
cargo run -p praxsim -- run emerged-gold-fiat-displacement --spot-tape
cargo run -p praxsim -- metrics emerged-gold-fiat-displacement -f table
```

### Emerged-gold tender acceptance

The tender-acceptance pair starts from the same emerged-gold bridge and the same
tick-0 fiscal fiat issue as `emerged-gold-fiat-displacement`: 8 fiat units go to
agents 7 and 8 while the bridge keeps 16 public-specie units. The refusal
control then sets public spot exchange to `specie-only`, so fiat remains in
balances and TMS but does not settle spot trades. The legal-tender scenario sets
public spot exchange to `fiat-and-specie`, so fiat is accepted at par for spot
settlement and is spent before specie.

This proves a forced spot-acceptance rule in the spot-good market only. It does
not model debt-discharge legal tender, bank-claim legal tender, tax
receivability, endogenous seller psychology, bank closure, capital controls, or
price controls.

```bash
cargo run -p praxsim -- run emerged-gold-fiat-refusal-control --payment-tape
cargo run -p praxsim -- run emerged-gold-fiat-legal-tender --payment-tape
cargo run -p praxsim -- run emerged-gold-fiat-legal-tender --money-tape
```

### Emerged-gold debt-discharge tender

The debt-discharge pair starts from the same emerged-gold bridge and tick-0
fiscal fiat issue as the M11 spot-tender pair. Both then keep public spot
exchange at `specie-only` and seed one existing commodity debt: agent 7 owes
agent 1 four gold units, due at tick 0. The debt seed is only a scenario
fixture; it creates a debt contract and does not transfer money, reserve future
money, or create a loan trade.

`emerged-gold-fiat-debt-refusal-control` sets public commodity-debt discharge to
`specie-only`, so the seeded debt is paid with four public-specie units.
`emerged-gold-fiat-debt-legal-tender` sets public commodity-debt discharge to
`fiat-and-specie`, so the same debtor pays the same debt with four fiat units
before specie. Aggregate public fiat remains eight units in both cases; only the
composition of the debt payment changes.

M12 is limited to legal tender for public agent-to-agent commodity debt
discharge. It is not bank-claim tender, bank or issuer repayment, labor wages,
tax receivability, spot acceptance, or a combined crisis scenario.

```bash
cargo run -p praxsim -- run emerged-gold-fiat-debt-refusal-control --debt-payment-tape
cargo run -p praxsim -- run emerged-gold-fiat-debt-legal-tender --debt-payment-tape
cargo run -p praxsim -- run emerged-gold-fiat-debt-legal-tender --spot-tape
```

### Emerged-gold bank-claim debt tender

The bank-claim debt-tender pair starts from
`emerged-gold-suspended-redemption`. At tick 4 the bank first enters suspended
convertibility, is marked non-convertible, stops credit, and refuses all four
demand-claim redemption requests. Then both scenarios keep public spot exchange
at `specie-only` and seed one public commodity debt: agent 121 owes agent 1 one
gold unit, due at tick 4.

`emerged-gold-bank-claim-debt-refusal-control` keeps public commodity-debt
discharge at `specie-only`, so agent 121's unredeemable bank claim cannot settle
the seeded debt and the row defaults with zero paid.
`emerged-gold-bank-claim-debt-legal-tender` sets public commodity-debt discharge
to `bank-claims-and-specie`, so the same unredeemable claim settles the same debt
at par. The claim transfers from agent 121 to agent 1; aggregate demand claims,
bank reserves, public fiat, TMS, and the commodity base do not change because no
redemption or claim retirement occurs.

M13 is limited to legal tender for public agent-to-agent commodity-debt
discharge after suspended redemption. It is not bank-claim spot tender, bank or
issuer repayment tender, labor wages, redemption, or a combined crisis scenario.

```bash
cargo run -p praxsim -- run emerged-gold-bank-claim-debt-refusal-control --redemption-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-debt-refusal-control --debt-payment-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-debt-legal-tender --redemption-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-debt-legal-tender --debt-payment-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-debt-legal-tender --money-tape
```

### Emerged-gold bank-claim spot tender

The bank-claim spot-tender pair also starts from
`emerged-gold-suspended-redemption`. At tick 4 the bank first enters suspended
convertibility, is marked non-convertible, stops credit, and refuses all four
demand-claim redemption requests. Then both scenarios create one public spot
opportunity: agent 400 receives one FOOD unit as a fixture, and agent 121 wants
that FOOD while holding an unredeemable demand claim and no public fiat or
specie.

`emerged-gold-bank-claim-spot-refusal-control` keeps public spot exchange at
`specie-only`, so agent 121 cannot spend the refused bank claim on the seeded
FOOD unit. `emerged-gold-bank-claim-spot-legal-tender` sets public spot exchange
to `bank-claims-and-specie`, so that same unredeemable claim buys the same FOOD
unit at par. The claim transfers from agent 121 to agent 400; aggregate demand
claims, bank reserves, public fiat, TMS, and the commodity base do not change.

M14 is limited to spot-good bank-claim tender after suspended redemption. It is
not public debt discharge, bank or issuer repayment, labor wages, redemption, or
a combined bank-and-fiat crisis.

```bash
cargo run -p praxsim -- run emerged-gold-bank-claim-spot-refusal-control --redemption-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-spot-refusal-control --payment-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-spot-legal-tender --redemption-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-spot-legal-tender --payment-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-spot-legal-tender --money-tape
```

### Emerged-gold bank-loan repayment tender

The bank-loan repayment pair starts from
`emerged-gold-suspended-redemption`. At tick 4 the bank first enters suspended
convertibility, is marked non-convertible, stops credit, and refuses all four
demand-claim redemption requests. Then both scenarios make already-existing
bank-fiduciary debt 4 due immediately: agent 124 owes bank 1 one gold unit and
holds one refused demand claim on bank 1.

`emerged-gold-bank-loan-repayment-refusal-control` sets bank-loan repayment to
`specie-only`, so agent 124 cannot repay the bank with the unredeemable claim
and the debt defaults with zero paid. `emerged-gold-bank-loan-repayment-claim-tender`
sets bank-loan repayment to `bank-claims-and-specie`, so bank 1 accepts its own
claim back against the loan. That repayment retires the claim and one unit of
bank principal: aggregate demand claims, fiduciary credit, bank loans
outstanding, bank demand deposits, and TMS fall by one while bank reserves do
not move.

M15 is limited to bank-loan repayment after suspended redemption. It is not
public commodity debt, public spot exchange, issuer repayment, labor wages, tax
receivability, bank closure, or a combined crisis scenario.

```bash
cargo run -p praxsim -- run emerged-gold-bank-loan-repayment-refusal-control --redemption-tape
cargo run -p praxsim -- run emerged-gold-bank-loan-repayment-refusal-control --bank-repayment-tape
cargo run -p praxsim -- run emerged-gold-bank-loan-repayment-claim-tender --redemption-tape
cargo run -p praxsim -- run emerged-gold-bank-loan-repayment-claim-tender --bank-repayment-tape
cargo run -p praxsim -- run emerged-gold-bank-loan-repayment-claim-tender --bank-tape
```

### Emerged-gold issuer fiat-credit repayment tender

The issuer repayment pair starts from `emerged-gold-fiat-credit-expansion`.
Both scenarios use already-existing fiat-credit debt 10 from the credit ladder:
borrower 212 owes issuer 1 one unit, and the scenario makes that debt due at
tick 13.

`emerged-gold-issuer-repayment-fiat-refusal-control` sets issuer repayment to
`fiat-refused`, so debt 10 defaults, the borrower keeps the fiat unit, and that
issuer credit overhang remains in circulation.
`emerged-gold-issuer-repayment-fiat-tender` sets issuer repayment to
`fiat-only`, so the returned fiat is retired into issuer accounting and one
unit of issuer credit principal is retired. Specie is not accepted for
fiat-credit repayment in M16; only returned fiat can retire fiat credit.

```bash
cargo run -p praxsim -- run emerged-gold-issuer-repayment-fiat-refusal-control --issuer-repayment-tape
cargo run -p praxsim -- run emerged-gold-issuer-repayment-fiat-tender --issuer-repayment-tape
cargo run -p praxsim -- run emerged-gold-issuer-repayment-fiat-tender --loan-tape
```

### Emerged-gold labor-wage tender

The labor-wage tender pair starts from `emerged-gold-fiat-credit-expansion`.
In that base, every credit-boom wage is borrowed fiat: the project-cluster
capitalists hold zero specie, zero demand claims, and zero stock, so issuer
fiat credit enters the real economy only by paying workers.

`emerged-gold-fiat-wage-refusal-control` sets labor wages to `specie-only`.
The issuer still creates fiat credit and the loan-rate channel still opens, but
fiat-only employers cannot post executable wage bids. No labor trade clears, no
structure lengthens, no boom or bust project consumes capital, and the unspent
fiat remains with the borrowers until maturity, where it repays and retires its
own issuer debt. `emerged-gold-fiat-wage-legal-tender` sets labor wages to
`fiat-and-specie`; because the base has no bank claims and wages are already
paid in fiat, it reproduces the base boom/bust byte-for-byte. The
`--wage-payment-tape` shows the committed wage-settlement media.

M17 is labor-wage tender only. Bank-claim wages and tax receivability are not
modeled here.

```bash
cargo run -p praxsim -- run emerged-gold-fiat-wage-refusal-control --wage-payment-tape
cargo run -p praxsim -- run emerged-gold-fiat-wage-legal-tender --wage-payment-tape
cargo run -p praxsim -- run emerged-gold-fiat-wage-refusal-control --labor-tape
cargo run -p praxsim -- run emerged-gold-fiat-wage-refusal-control -f table
```

### Emerged-gold tax receivability

M21 adds the state's counter-lever to the voluntary-exchange tender surfaces: a
**tax liability**, payable only in the media the state names, levied per-agent
on subjects who never agreed to anything. A tax is an ordinary `DebtContract`
with the issuer as lender, `principal = ZERO` (no loan was made), and the levy
as `due`. Entering it into the debt book with the taxed agent as borrower feeds
the **existing** payables-accounting labor behaviour (the same machinery that
makes an agent earn to cover a future debt) with no new decision logic. The
`TaxReceivability` policy (`specie-only` default, `fiat-only`, `fiat-and-specie`;
bank claims are never accepted) gates discharge at the due tick; the `--tax-tape`
records `tick,debt,agent,issuer,owed,paid,remaining,paid_fiat,paid_specie,receivability,state`.
Fiat receipts return to the issuer and leave circulation; specie receipts vault.
A default moves no money and triggers no enforcement — a measurable policy
weakness, not a TODO. Tax receipts never touch `credit_retired` or
`fiat_credit_outstanding`: a tax is not credit.

`emerged-gold-tax-specie-control` levies a specie-only tax on a specie holder.
At the due tick the levy settles into the issuer gold vault: public specie and
TMS fall by exactly the levy, the commodity base is conserved, and no fiat
moves. `emerged-gold-tax-fiat-unpayable-defaults` levies a fiat-only tax on a
specie-rich, fiat-less agent under specie-only spot tender: the agent is wealthy
and still defaults, because receivability — not ability to pay — gates discharge.

`emerged-gold-tax-drives-fiat-labor` is the headline chartalist circuit, produced
entirely by composing already-proven gates. The issuer prints fiat to a fixture
employer that holds nothing else; spot tender is `specie-only`, so fiat is
refused in every market; the wage tender keeps its `par-all` default, which
admits fiat; and a fiat-only tax falls due on a fixture worker whose single
future-money want is provisioned by one held specie unit, so absent the levy it
stays leisured. The levy pushes the worker's future money capacity below the
want, the existing payable-accounting behaviour posts a labor ask, the
fiat-only employer's fiat-first wage settles in fiat, the wage pays the tax, and
the fiat returns to the issuer (TMS falls by the levy). No spot trade settles
fiat anywhere in the run. `emerged-gold-no-tax-idle-control` is the falsification
twin: identical to the headline except the `LevyTax` event is removed, and with
it the worker never works, holds no fiat, and the employer's printed fiat sits
idle. The tax is the only difference between labor and leisure — the colonial
hut-tax mechanism, by composition.

**Known seam (declared, not hidden):** the payable-accounting labor pull is
amount-based; media enter only at settlement. The worker works to cover the
levy's *amount* and is paid in fiat solely because the employer holds nothing
else and the ledger debit order is fiat-first — the demand-for-fiat is real but
flows through cast construction plus the debit order, not through any
media-aware planning. An agent earning specie wages against a fiat-only tax
would default. Media-targeted acquisition — an agent *seeking* the tax medium —
is endogenous-acceptance territory and out of M21 scope.

```bash
cargo run -p praxsim -- run emerged-gold-tax-specie-control --tax-tape
cargo run -p praxsim -- run emerged-gold-tax-fiat-unpayable-defaults --tax-tape
cargo run -p praxsim -- run emerged-gold-tax-drives-fiat-labor --tax-tape
cargo run -p praxsim -- run emerged-gold-tax-drives-fiat-labor --labor-tape
cargo run -p praxsim -- run emerged-gold-no-tax-idle-control --labor-tape
```

### Emerged-gold credit ladder

M8 keeps agents 1 through 10 exactly equal to `emerged_gold_bridge_agents()`.
Those bridge agents carry the 16 public-specie units selected in M6, and their
`stock[GOLD]` remains zero. The credit scenarios then append a separate
credit-cycle add-on cohort with non-overlapping agent IDs. Any add-on specie is
accounted separately from the 16-unit bridge base.

The claim is: the M6 bridge remains intact and the credit layer is introduced on
top. It is not a claim that every specie unit in the enlarged M8 society emerged
in M6.

`emerged-gold-fractional-reserve` switches from sound gold to fractional
convertibility at tick 0, enables one bank, and issues bank fiduciary credit
through crossed loan orders. `emerged-gold-fiat-credit-expansion` switches from
sound gold to fiat at tick 0, enables issuer credit without fiscal printing, then
stops issuer credit and lets the long-project bust occur through the existing
M3 capital/project machinery.

```bash
cargo run -p praxsim -- run emerged-gold-fractional-reserve -f table
cargo run -p praxsim -- run emerged-gold-fractional-reserve --bank-tape
cargo run -p praxsim -- run emerged-gold-fractional-reserve --loan-tape
cargo run -p praxsim -- metrics emerged-gold-fractional-reserve -f table
cargo run -p praxsim -- sweep emerged-gold-fractional-reserve --vary bank-credit-per-tick=0,1,2 -f csv
cargo run -p praxsim -- run emerged-gold-fiat-credit-expansion -f table
cargo run -p praxsim -- run emerged-gold-fiat-credit-expansion --money-tape
cargo run -p praxsim -- run emerged-gold-fiat-credit-expansion --loan-tape
cargo run -p praxsim -- metrics emerged-gold-fiat-credit-expansion -f table
cargo run -p praxsim -- sweep emerged-gold-fiat-credit-expansion --vary issuer-credit-per-tick=0,1,2,3 -f csv
```

### Emerged-gold suspension

M9 reuses the M8 fractional add-on cohort and starts both new scenarios from
the exact M6 bridge prefix. The control adds one bank with `Gold(2)` reserves,
switches to fractional convertibility at tick 0, sets a 50 percent reserve
ratio, and reaches the resulting 4-unit demand-claim capacity. The suspension
scenario follows the same path through tick 3, then at tick 4 switches to
suspended convertibility, marks the bank non-convertible, and widens bank credit
without adding any fiat issuer. The M9 horizon is intentionally single-phase:
it stops once the control has visibly stayed at the cap and the suspended path
has moved beyond the would-have-applied convertible cap. Later bust dynamics
remain the job of the existing credit-boom scenarios.

The reserve leash is only the bank capacity rule already exposed by the audit
tape: while convertible, deposits are capped by reserves and the reserve ratio.
M9 does not model depositor redemption requests, bank runs, legal tender, or
forced refusal to redeem. The bank reserve specie is accounted separately from
the 16 public-specie units in the M6 bridge; it is an institutional reserve
layer, not additional emerged bridge gold. Because those reserves cover the
first claims, `bank_credit_issued` can rise before the `fiduciary` metric does;
`fiduciary` reports demand claims above bank reserves.

```bash
cargo run -p praxsim -- run emerged-gold-reserve-leash-control -f table
cargo run -p praxsim -- run emerged-gold-reserve-leash-control --bank-tape
cargo run -p praxsim -- metrics emerged-gold-reserve-leash-control -f table
cargo run -p praxsim -- run emerged-gold-suspension-of-convertibility -f table
cargo run -p praxsim -- run emerged-gold-suspension-of-convertibility --bank-tape
cargo run -p praxsim -- run emerged-gold-suspension-of-convertibility --loan-tape
cargo run -p praxsim -- metrics emerged-gold-suspension-of-convertibility -f table
cargo run -p praxsim -- sweep emerged-gold-suspension-of-convertibility --vary bank-credit-per-tick=0,1,3 -f csv
```

### Emerged-gold redemption runs

M10 models redemption requests from demand-claim holders. The
`emerged-gold-redemption-run` scenario follows the M9 reserve-leash control
through tick 3, then all claim holders ask the bank for specie at tick 4. Honored
redemption transfers bank reserves to public specie without changing the
commodity base; failed redemption exposes reserve exhaustion once the bank's
`Gold(2)` reserves are spent against `Gold(4)` claims.

`emerged-gold-suspended-redemption` uses the same prefix and request stock, but
switches to suspended convertibility, marks the bank non-convertible, and stops
bank credit before the requests. The requests are recorded and refused; reserves
stay in the bank and claims remain outstanding. This does not model legal
tender, forced acceptance, depositor panic, or an endogenous bank-closure
reaction.

```bash
cargo run -p praxsim -- run emerged-gold-redemption-run -f table
cargo run -p praxsim -- run emerged-gold-redemption-run --redemption-tape
cargo run -p praxsim -- run emerged-gold-redemption-run --bank-tape
cargo run -p praxsim -- run emerged-gold-redemption-run --money-tape
cargo run -p praxsim -- run emerged-gold-suspended-redemption -f table
cargo run -p praxsim -- run emerged-gold-suspended-redemption --redemption-tape
cargo run -p praxsim -- run emerged-gold-suspended-redemption --bank-tape
cargo run -p praxsim -- run emerged-gold-suspended-redemption --money-tape
```

## Commands

```bash
cargo test
cargo run -p praxsim -- run crusoe-capital
cargo run -p praxsim -- run crusoe-abandon -f csv
cargo run -p praxsim -- run market-barterish-gold -f table
cargo run -p praxsim -- run market-price-discovery --tape
cargo run -p praxsim -- run market-no-mutual-benefit -f csv
cargo run -p praxsim -- run time-market-basic -f table
cargo run -p praxsim -- run roundabout-capital -f table
cargo run -p praxsim -- run sound-money-100pct -f table
cargo run -p praxsim -- run sound-money-100pct --loan-tape
cargo run -p praxsim -- run sound-money-100pct --labor-tape
cargo run -p praxsim -- run sound-money-100pct --spot-tape
cargo run -p praxsim -- run borrow-to-build -f table
cargo run -p praxsim -- run borrow-to-build --loan-tape
cargo run -p praxsim -- run commodity-credit-neutral -f table
cargo run -p praxsim -- run fractional-reserve -f table
cargo run -p praxsim -- run fractional-reserve --bank-tape
cargo run -p praxsim -- run suspension-of-convertibility -f table
cargo run -p praxsim -- run fiat-credit-expansion -f table
cargo run -p praxsim -- run fiat-credit-expansion --money-tape
cargo run -p praxsim -- run fiat-fiscal-cantillon -f table
cargo run -p praxsim -- run cantillon-isolation -f table
cargo run -p praxsim -- run emerged-gold-sound-control -f table
cargo run -p praxsim -- run emerged-gold-fiat-displacement -f table
cargo run -p praxsim -- run emerged-gold-fiat-displacement --money-tape
cargo run -p praxsim -- run emerged-gold-fiat-displacement --spot-tape
cargo run -p praxsim -- run emerged-gold-fractional-reserve -f table
cargo run -p praxsim -- run emerged-gold-fractional-reserve --bank-tape
cargo run -p praxsim -- run emerged-gold-fractional-reserve --loan-tape
cargo run -p praxsim -- run emerged-gold-fiat-credit-expansion -f table
cargo run -p praxsim -- run emerged-gold-fiat-credit-expansion --money-tape
cargo run -p praxsim -- run emerged-gold-fiat-credit-expansion --loan-tape
cargo run -p praxsim -- run emerged-gold-fiat-wage-refusal-control --wage-payment-tape
cargo run -p praxsim -- run emerged-gold-fiat-wage-legal-tender --wage-payment-tape
cargo run -p praxsim -- run emerged-gold-tax-specie-control --tax-tape
cargo run -p praxsim -- run emerged-gold-tax-fiat-unpayable-defaults --tax-tape
cargo run -p praxsim -- run emerged-gold-tax-drives-fiat-labor --tax-tape
cargo run -p praxsim -- run emerged-gold-tax-drives-fiat-labor --labor-tape
cargo run -p praxsim -- run emerged-gold-no-tax-idle-control --labor-tape
cargo run -p praxsim -- run emerged-gold-reserve-leash-control -f table
cargo run -p praxsim -- run emerged-gold-reserve-leash-control --bank-tape
cargo run -p praxsim -- run emerged-gold-suspension-of-convertibility -f table
cargo run -p praxsim -- run emerged-gold-suspension-of-convertibility --bank-tape
cargo run -p praxsim -- run emerged-gold-suspension-of-convertibility --loan-tape
cargo run -p praxsim -- run emerged-gold-redemption-run -f table
cargo run -p praxsim -- run emerged-gold-redemption-run --redemption-tape
cargo run -p praxsim -- run emerged-gold-redemption-run --bank-tape
cargo run -p praxsim -- run emerged-gold-redemption-run --money-tape
cargo run -p praxsim -- run emerged-gold-suspended-redemption -f table
cargo run -p praxsim -- run emerged-gold-suspended-redemption --redemption-tape
cargo run -p praxsim -- run emerged-gold-suspended-redemption --bank-tape
cargo run -p praxsim -- run emerged-gold-suspended-redemption --money-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-debt-refusal-control --redemption-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-debt-refusal-control --debt-payment-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-debt-legal-tender --redemption-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-debt-legal-tender --debt-payment-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-debt-legal-tender --money-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-spot-refusal-control --redemption-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-spot-refusal-control --payment-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-spot-legal-tender --redemption-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-spot-legal-tender --payment-tape
cargo run -p praxsim -- run emerged-gold-bank-claim-spot-legal-tender --money-tape
cargo run -p praxsim -- run emerged-gold-bank-loan-repayment-refusal-control --redemption-tape
cargo run -p praxsim -- run emerged-gold-bank-loan-repayment-refusal-control --bank-repayment-tape
cargo run -p praxsim -- run emerged-gold-bank-loan-repayment-claim-tender --redemption-tape
cargo run -p praxsim -- run emerged-gold-bank-loan-repayment-claim-tender --bank-repayment-tape
cargo run -p praxsim -- run emerged-gold-bank-loan-repayment-claim-tender --bank-tape
cargo run -p praxsim -- run menger-salt-money -f table
cargo run -p praxsim -- run menger-salt-money -f csv
cargo run -p praxsim -- run menger-salt-money --barter-tape
cargo run -p praxsim -- run menger-salt-money --saleability-tape
cargo run -p praxsim -- run menger-salt-money --spot-tape
cargo run -p praxsim -- run menger-gold-money -f table
cargo run -p praxsim -- run menger-gold-money -f csv
cargo run -p praxsim -- run menger-gold-money --barter-tape
cargo run -p praxsim -- run menger-gold-money --saleability-tape
cargo run -p praxsim -- run menger-gold-money --spot-tape
cargo run -p praxsim -- metrics emerged-gold-fiat-displacement -f table
cargo run -p praxsim -- metrics emerged-gold-fractional-reserve -f table
cargo run -p praxsim -- metrics emerged-gold-fiat-credit-expansion -f table
cargo run -p praxsim -- metrics emerged-gold-reserve-leash-control -f table
cargo run -p praxsim -- metrics emerged-gold-suspension-of-convertibility -f table
cargo run -p praxsim -- metrics fiat-credit-expansion -f table
cargo run -p praxsim -- metrics fiat-fiscal-cantillon -f csv
cargo run -p praxsim -- sweep emerged-gold-fractional-reserve --vary bank-credit-per-tick=0,1,2 -f csv
cargo run -p praxsim -- sweep emerged-gold-suspension-of-convertibility --vary bank-credit-per-tick=0,1,3 -f csv
cargo run -p praxsim -- sweep emerged-gold-fiat-credit-expansion --vary issuer-credit-per-tick=0,1,2,3 -f csv
cargo run -p praxsim -- sweep fiat-credit-expansion --vary issuer-credit-per-tick=0,1,2,3 -f csv
cargo run -p praxsim -- emergence --worlds 200 -s 18 -f table
cargo run -p praxsim -- emergence --worlds 50 --family degenerate -f table
cargo run -p praxsim -- emergence --worlds 200 -s 18 -f csv -o emergence-baseline.csv
cargo run -p praxsim -- emergence --vary demand-breadth-skew-bps=0,2500,5000,7500 -f csv
cargo run -p praxsim -- emergence --vary promotion-threshold-bps=2500,4500 --vary lead-margin-bps=500,1500 -f csv
```

Sweep keys are `issuer-credit-per-tick`, `bank-credit-per-tick`,
`reserve-ratio-bps`, and `fiscal-print`. The `emergence` command takes no
scenario argument — it owns its world generation — and rejects the `run` tape
flags; its envelope, families, and calibration baseline are documented under
[Emergence robustness](#emergence-robustness). The `emergence --vary` study mode
(M19) Cartesian-sweeps a whitelisted parameter set
(`promotion-threshold-bps`, `lead-margin-bps`, `min-counterpart-goods`,
`stability-ticks`, `indirect-min-share-bps`, `min-total-acceptances-floor`,
`min-acceptor-share-bps`, `future-want-share-bps`, `demand-breadth-skew-bps`,
`periods`) and emits one summary row per combo; the dose-response findings are in
[`docs/emergence-study.md`](docs/emergence-study.md). `--vary` is incompatible with
`--family` (it drives its own random corpus plus a degenerate control).
