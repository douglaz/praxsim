# M19 — Emergence-Conditions Study

**Instrument:** `prax emergence --vary` (M19), built on the unchanged M5/M6
barter/saleability/promotion kernel and the M18 randomized-worldgen harness.
**Master seed:** 18 for every run. **World count:** 200 unless stated;
confirmation runs at 500. **Nothing is re-defaulted** — every number below comes
from an explicit `--vary` override; the shipped defaults still reproduce the M18
baseline bit-for-bit (golden-pinned in `m19_emergence_study.rs`).

This document is the milestone deliverable. It answers M18's open question —
**under what conditions does commodity money emerge?** — with a dose-response
sweep over four falsification-shaped hypotheses and a recommended worldgen
envelope for the game's G5 gate. The study chases no rate and asserts none in
code.

All rates are in basis points of the in-envelope subset
(`promoted_in_envelope / in_envelope`). The M18 baseline is **1050 bps (10.5%)**:
200/200 worlds in-envelope, 21 promotions, 5 distinct winners, promotion-tick
median 4 / p90 6, 0 degenerate promotions, 0 conservation failures.

Two quality aggregates guard against Goodhart (relaxing a floor until noise
promotes):

- **`money_use_share_bps`** — of promoted in-envelope worlds, the share whose
  winner settles ≥1 post-promotion spot trade. A config that promotes goods
  nobody then uses as money is promoting noise.
- **`winner_share_median_bps`** — median winner acceptance share at promotion.
  Collapsing medians under relaxed floors are the noise-promotion signature.

Empty statistics stay empty: a combo with zero promotions reports blank quality
fields, never `0`.

---

## H1 — Floors

**Hypothesis.** The promotion floors were scaled for an authored 10-agent cast and
starve diffuse random demand; the emergence rate rises as the floors relax.

### H1a — promotion threshold × lead margin (200 worlds)

| promotion-threshold-bps \ lead-margin-bps | 500 | 1000 | 1500 (default) |
| --- | --- | --- | --- |
| 1500 | 3300 | 2600 | 2000 |
| 2500 | 3300 | 2600 | 2000 |
| 3500 | 3100 | 2550 | 2000 |
| 4500 (default) | 1400 | 1350 | **1050** |

Quality across this block: `money_use` 9047–9615 bps; `winner_share_median`
4285–4750 bps; 5 distinct winners throughout; 0 degenerate promotions.

The dominant lever is the **promotion threshold**: dropping it from 4500 to ≤3500
(at the default lead margin) roughly doubles the rate, 1050 → 2000. Below 3500 the
threshold saturates and the **lead margin** becomes binding — relaxing it from
1500 to 500 lifts the rate to 3300. `winner_share_median` falls from 4750 to 4285
at the most aggressive corner (1500 / 500): the Goodhart signature, faint but
real.

### H1b — acceptor share × total-acceptances floor (200 worlds)

| min-acceptor-share-bps \ min-total-acceptances-floor | 4 | 8 | 12 (default) |
| --- | --- | --- | --- |
| 1000 | 2350 | 2350 | 2200 |
| 2000 | 2100 | 2100 | 1950 |
| 3000 (default) | 1200 | 1200 | **1050** |

Quality: `money_use` 8750–9545 bps; `winner_share_median` 4687–4843 bps; 5–6
distinct winners; 0 degenerate promotions.

The acceptor-share quorum (the *number* of distinct acceptor agents) is the lever
here: 3000 → 1000 bps roughly doubles the rate (1050 → 2200). The
total-acceptances floor (12 → 4) barely moves it (≤150 bps) — at these
populations the floor is rarely binding. Quality holds or even rises
(`winner_share_median` up to 4843).

### Verdict — **SUPPORTED.**

Relaxing floors monotonically raises the rate. The effective levers are the
promotion threshold and the acceptor-share quorum (each ~2×); the lead margin is a
secondary lever and the total-acceptances floor is nearly inert. Quality degrades
only mildly and never collapses in the studied range — the floors are
conservative enough that even halved thresholds still promote *real* money
(`money_use` ≥ 87% everywhere). The Goodhart risk is genuine but has not yet
materialized as noise promotion at these settings.

---

## H2 — Patience

**Hypothesis.** Future-horizon (store-of-value) wants are the demand ingredient the
salt cast hand-authored; the rate rises with `future_want_share_bps`.

| future-want-share-bps | 0 | 3000 (default) | 6000 | 9000 |
| --- | --- | --- | --- | --- |
| emergence-rate-bps | 1050 | **1050** | 1050 | 1050 |
| distinct-winners | 5 | 5 | 5 | 5 |
| money-use-share-bps | 9047 | 9047 | 9523 | 9523 |
| winner-share-median-bps | 4750 | 4750 | 4750 | 4750 |

### Verdict — **REFUTED (null).**

There is no trend at all: with paired generated worlds, changing the future-want
share from 0 to 9000 bps leaves the same 21 worlds promoted and the same 1050 bps
rate. The mechanism explains why — the store-of-value want lands on a
**uniformly random** good, so it adds patience demand but **no saleability
differential**: it concentrates on no good, so it moves no good toward money.
Patience matters in the hand-built salt cast only *because* that cast
concentrated the patient demand on salt. Diffuse patience does nothing.

---

## H3 — Asymmetry (the Mengerian hypothesis)

**Hypothesis.** Emergence feeds on a *saleability differential*. The M18 generator
distributes demand uniformly to avoid designating a winner, which may make its
worlds Mengerian deserts. The `demand_breadth_skew_bps` axis boosts one randomly
drawn good's probability of appearing in agents' want scales (the target is a
per-world seed draw — no good is designated globally). Prediction: the rate rises
with skew, and the winner usually *is* the skew target.

| demand-breadth-skew-bps | 0 | 2500 | 5000 | 7500 |
| --- | --- | --- | --- | --- |
| emergence-rate-bps (200w) | **1050** | 1400 | 1550 | 2250 |
| winner == skew-target | — | 64% | 97% | 96% |
| distinct-winners | 5 | 5 | 3 | 5 |
| promotion-tick median / p90 | 4 / 6 | 4 / 6 | 3 / 4 | 3 / 4 |
| money-use-share-bps | 9047 | 9285 | 10000 | 10000 |
| winner-share-median-bps | 4750 | 4736 | 4800 | 5000 |

All six pool goods appear as skew targets across the corpus (targets
`[gold, food, wood, salt, cloth, ore]` all observed) — the target is genuinely
per-world random, not a disguised global winner.

### Verdict — **SUPPORTED, monotone.**

The rate rises at every step with skew (1050 → 1400 → 1550 → 2250, more than
doubling at 7500), and the winner *is* the skew target in a sharply rising share
of promoted worlds — 64% at a weak skew, ≥ 96% once the differential is strong
enough to seat a clear saleability leader (skew ≥ 5000). Promotion is also faster
(tick median 4 → 3, p90 6 → 4). This is Menger's theory working, not a rigged
generator: no good is designated globally; the per-world target is a seed draw and
the winner *follows the demand*.

The dose-response is **clean and monotone** because the comparison is **paired**.
The skew target and the per-want redirect rolls are drawn from an *isolated*
stream that never touches the main generation RNG, so every skew level runs on the
*same* generated worlds as the skew-0 baseline — identical population, endowments,
and base wants — and the only thing that changes is the demand asymmetry. The rate
delta is therefore attributable to skew alone. (An earlier draft drew the skew
machinery from the main stream; that shifted every downstream endowment and
produced a spurious non-monotone "dip" at skew 2500. Isolating the stream removed
the confound and the dip with it.)

Crucially, skew **raises** quality where floor-relaxation lowers it: `money_use`
rises to 100% (10000) and `winner_share_median` to 5000. Asymmetry is the
**Goodhart-safe** lever — it promotes *more* money *and* cleaner money.

The implementation faithfully realizes "boost the target's appearance in want
scales" while consuming **zero** RNG draws at skew 0 (so the M18 baseline is
byte-identical, golden-pinned), and at skew > 0 perturbs **only** redirected
near-want values (the main stream is untouched). The redirect lands only on goods
the agent does not already hold, so the boost concentrates *real* demand breadth
rather than inert self-satisfied wants. One subtlety the kernel surfaced:
redirecting *direct* near-wants — not endowments — is what moves saleability,
because a good everyone *holds* cannot bootstrap as an indirect medium.

---

## H3 × H1 — Interaction (the Mengerian question)

**Question.** Is the M18 baseline rate low because the thresholds are strict, or
because symmetric worlds are not Mengerian environments?

| demand-breadth-skew-bps \ promotion-threshold-bps | 2500 | 4500 (default) |
| --- | --- | --- |
| 0 | 2000 | **1050** |
| 5000 | 2350 | 1550 |

Quality at the four corners (skew/threshold), `money_use` / `winner_share_median`:
0/2500 → 9250 / 4375; 0/4500 → 9047 / 4750; 5000/2500 → 9574 / 4687;
5000/4500 → 10000 / 4800. The winner is the skew target in 96% of the
skew-5000 / threshold-2500 promotions.

**Reading.** The two levers are roughly **additive, not substitutes**. Relaxing
the threshold (4500 → 2500) adds ~800–950 bps at either skew level (1050 → 2000 at
skew 0; 1550 → 2350 at skew 5000); adding skew (0 → 5000) adds ~350–500 bps at
either threshold. So the baseline 10.5% is low for **both** reasons the question
posed — strict thresholds *and* near-symmetric worlds — and they contribute
independently.

But the levers are **qualitatively different**. Relaxing the floor raises the rate
while *degrading* quality (`winner_share_median` 4750 → 4375 at skew 0). Injecting
asymmetry raises the rate while *improving* it (`money_use` 9047 → 10000,
`winner_share_median` 4750 → 4800). So the Mengerian answer is: symmetric worlds
being non-Mengerian environments is a **real** part of the story, not an artifact
of strict floors. A genuine saleability differential lifts the rate and makes the
winner the demanded good ~90–97% of the time, at no quality cost. The M18
baseline's 10.5% correctly reflects that uniform-demand worlds are Mengerian
deserts — it is not merely a strict-floor artifact.

---

## H4 — Time budget

**Hypothesis.** 40 ticks may truncate slow promotions; sweeping `periods` should
raise the rate.

| periods | 40 (default) | 80 | 160 |
| --- | --- | --- | --- |
| emergence-rate-bps | **1050** | 1050 | 1050 |

Every statistic is byte-identical across the three budgets.

### Verdict — **REFUTED.**

Quadrupling the budget changes nothing. Promotions that happen, happen by tick 6
(p90); the rest of each run is settled trade in the already-promoted money. The
"just run longer" objection is dead — 40 ticks is not truncating emergence.

---

## Quality-criteria trajectories — where noise-promotion begins

- **`money_use_share_bps` never falls below ~8750** in any studied combo. Even at
  the most relaxed floors, promoted winners go on to settle spot trades — the
  kernel does not promote unusable goods in this range.
- **`winner_share_median_bps` is the sensitive signal.** Baseline 4750. It is
  pushed *down* only by aggressive *floor* relaxation (promotion-threshold ≤ 2500
  **and** lead-margin ≤ 500 → 4285; combined skew+threshold → 4687–4722) and
  pushed *up* by *asymmetry* (skew 5000 → 4800, skew 7500 → 5000). Noise-promotion
  (a collapsing winner share) begins faintly at the floor-relaxation corner but
  never collapses in the swept range.
- **The degenerate control promotes 0 in every single combo.** As fact 6 predicts,
  this is a weak guard on its own (no trades → no acceptances → nothing can
  promote), but it is never violated — the relaxed floors do not manufacture
  promotions out of trade-free worlds.

The clean conclusion: **asymmetry buys rate by improving quality; floor relaxation
buys rate by spending it.** Prefer asymmetry.

---

## Confirmation at 500 worlds

| combo | emergence-rate-bps | distinct-winners | money-use | winner-share-median | tick med/p90 | winner==target |
| --- | --- | --- | --- | --- | --- | --- |
| skew 0 (baseline) | 1200 | 5 | 9666 | 4843 | 3 / 6 | — |
| skew 5000 | 1920 | 6 | 9583 | 4807 | 3 / 4 | 85% |
| **skew 7500** | **2380** | 6 | 9831 | 5000 | 3 / 4 | 91% |
| skew 5000 × threshold 2500 | 2700 | 6 | 9481 | 4722 | 3 / 5 | 89% |

The 500-world runs confirm the 200-world dose-response (the baseline reads 1200
rather than 1050 — ordinary sampling variation, both ≈ 10–12%). Skew 7500 more
than doubles the rate to **2380 bps (23.8%)** while *improving* quality (median
winner share 5000, money-use 98%) and accelerating promotion (p90 tick 4); the
winner is the demanded good in 91% of promoted worlds. Adding a threshold
relaxation on top pushes the rate to 2700 bps but begins to erode the winner-share
median (5000 → 4722) — the expected quality cost of the floor lever.

---

## Recommended G5 worldgen envelope

The Goodhart-safe route to a higher emergence rate is **demand-breadth asymmetry**,
not floor relaxation. Recommended starting envelope for the game's G5 robustness
gate (`game-spec.md` §10.3):

| Parameter | Recommendation | Rationale |
| --- | --- | --- |
| population band | keep **6–40** (lab) | H1b shows the total-acceptances floor barely binds; no evidence to change. (Game §10.3 uses 30–200; this is the kernel-side proxy.) |
| **demand-breadth-skew floor** | **≥ 5000 bps, target 7500** | The headline lever: roughly doubles the rate (500w: 1200 → 2380) while raising quality and making the winner the demanded good ~90% of the time. |
| promotion-threshold-bps | keep **4500** (or ≤ 3500 if more rate is needed) | Relaxing buys rate at a quality cost; asymmetry buys rate at a quality gain — prefer asymmetry. 3500 keeps `winner_share_median` ≥ 4375. |
| lead-margin-bps | keep **1500** | Secondary lever; relax only after the threshold. |
| min-acceptor-share-bps | keep **3000** | Relaxing to 1000 doubles the rate but is a pure floor-relaxation (quality-spending) lever. |
| min-total-acceptances-floor | keep **12** | Nearly inert at these populations. |
| periods | keep **40** | H4: no benefit beyond 40 ticks. |

**Measured rate at 500 worlds for the recommended envelope (skew 7500, default
floors): 2380 bps (23.8%)**, money-use 9831 bps, winner-share-median 5000 bps, 6
distinct winners, promotion-tick median 3 / p90 4, 0 degenerate promotions, 0
conservation failures.

**Honest caveat.** Even the most favorable studied envelope (~24–27%) is far below
the game §10.3 target of ≥ 80%. That gap is *expected*: this lab kernel runs a
single shared barter book with no spatial structure, encounter topology, spoilage,
or transport friction. Closing the gap to 80% is the **game's** G5 job — those
frictions concentrate trade and saleability spatially, which the lab kernel cannot
model. The recommendation above is the lab-side **starting** envelope for G5, not a
finished gate. Re-defaulting it (if the project owner accepts it) is a separate,
deliberately tiny follow-up milestone that cites this document; M19 ships nothing
re-defaulted.

---

## Future work

- **Endowment skew (supply-side asymmetry).** This study skewed *demand* breadth
  only. Skewing which good agents are *endowed* with is a separate hypothesis — a
  good that is both widely held and widely wanted may monetize differently.
  Deferred.
- **Encounter topology / spatial structure.** The single shared barter book is the
  ceiling on the lab rate. Spatial encounter graphs, transport cost, and spoilage
  are the game §10.3 / G5 mechanisms expected to lift the rate toward the 80%
  gate.
- **Intensive-margin demand.** This study used the extensive margin (how *many*
  agents want the target). Quantity skew (how *much* each wants) is untested.
- **Re-defaulting.** A tiny follow-up milestone may re-default the worldgen skew
  floor and re-pin the golden, citing this study. It is out of M19 scope.

---

## Reproducing the study

```bash
# H1a — promotion floors
prax emergence --worlds 200 -s 18 --vary promotion-threshold-bps=1500,2500,3500,4500 --vary lead-margin-bps=500,1000,1500 -f csv
# H1b — quorum floors
prax emergence --worlds 200 -s 18 --vary min-acceptor-share-bps=1000,2000,3000 --vary min-total-acceptances-floor=4,8,12 -f csv
# H2 — patience
prax emergence --worlds 200 -s 18 --vary future-want-share-bps=0,3000,6000,9000 -f csv
# H3 — asymmetry (headline)
prax emergence --worlds 200 -s 18 --vary demand-breadth-skew-bps=0,2500,5000,7500 -f csv
# H3 × H1 — interaction
prax emergence --worlds 200 -s 18 --vary demand-breadth-skew-bps=0,5000 --vary promotion-threshold-bps=2500,4500 -f csv
# H4 — time budget
prax emergence --worlds 200 -s 18 --vary periods=40,80,160 -f csv
# Confirmation (500 worlds)
prax emergence --worlds 500 -s 18 --vary demand-breadth-skew-bps=0,5000,7500 -f csv
prax emergence --worlds 500 -s 18 --vary demand-breadth-skew-bps=5000 --vary promotion-threshold-bps=2500 -f csv
```

Every run is deterministic and uses the same master seed across combos (paired
comparison: across combos, world *i* differs only by the swept parameters). Each
combo also runs an automatic 50-world degenerate control (reported as
`degenerate_promotions`).

### Note on the `skew_target` column

The per-world skew target is carried on `WorldProfile` and `EmergenceOutcome` for
programmatic and test access, but it is **not rendered** as a per-world CSV column:
the default no-vary per-world output is frozen byte-for-byte against the M18 golden
(the RNG-stream tripwire), and `--vary` mode emits aggregate combo rows only (a
combo's skew level is its key column). The "winner == skew target" figures above
are computed from the struct for this writeup; CI pins that skew targets are
per-world random and drawn from each world's candidate subset.

---

## Addendum — recommendation accepted (M20, 2026-06-12)

The project owner accepted the recommended envelope and M20 (impl-22)
re-defaulted `demand_breadth_skew_bps` to **7500**
(`worldgen::DEFAULT_DEMAND_BREADTH_SKEW_BPS`), keeping every floor, formula,
and the 40-tick budget unchanged. New default calibration (200 worlds,
seed 18): **45 promotions → 2250 bps**, 5 distinct winners (gold 27,
food 10, wood 5, cloth 2, salt 1), tick median 3 / p90 4, money-use
10000 bps, winner-share median 5000 bps, 0/0 on the must-be-zero guards.

Two consequences for reproducing this document's tables after M20:

1. The H1/H2/H4 tables (and every "baseline 1050 bps" reference) were
   measured against the SKEW-0 baseline. Add
   `--vary demand-breadth-skew-bps=0` to those commands to reproduce them;
   the forked-stream design makes the skew-0 worlds byte-identical to the
   originals (golden: `skew_zero_reproduces_m18_baseline`).
2. The "Note on the `skew_target` column" above predates M20: the
   FROZEN-against-the-M18-golden output is now the explicit skew-0 run;
   the default no-vary output is pinned by its own M20 golden
   (`default_run_matches_m20_baseline`).
