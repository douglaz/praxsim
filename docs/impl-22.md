# Implementation Spec 22: M20 Adopt the Recommended Emergence Envelope

## Purpose

The M19 study (`docs/emergence-study.md`) recommended one change and the
project owner accepted it (2026-06-12): make **demand-breadth asymmetry the
default worldgen condition** — `demand_breadth_skew_bps = 7500` — and keep
every promotion floor exactly as it is. The study's grounds: asymmetry is
the Goodhart-safe lever (rate roughly doubles WHILE quality improves and
false positives stay at zero), whereas floor relaxation buys rate at
quality cost. Symmetric worlds are Mengerian deserts; a world with a
saleability differential is the representative case, not the skewed one.

M20 is the deliberately tiny re-defaulting milestone that M19 explicitly
deferred. One constant moves; everything else is test repointing and
documentation honesty.

## Verified Base Facts (2026-06-12, post-M19 tree, 686 tests green)

1. The skew fallback has exactly ONE site: `worldgen.rs:223`
   (`tuning.demand_breadth_skew_bps.unwrap_or(0)`); the only other
   non-doc use is the CLI `--vary` parser (emergence.rs:660).
2. The forked-stream design (M19) means explicit skew 0 reproduces the
   M18 worlds byte-identically REGARDLESS of the default — the M18
   baseline stays reachable as `--vary demand-breadth-skew-bps=0` and its
   golden (`M18_BASELINE_PERWORLD_FNV1A`) stays valid on that path.
3. The new default calibration (run before this spec was written):
   `--vary demand-breadth-skew-bps=7500`, 200 worlds, seed 18 →
   **45 promoted, 2250 bps, 5 distinct winners, promotion tick median 3 /
   p90 4, money-use 10000 bps, winner-share median 5000 bps, 0 degenerate
   promotions, 0 conservation failures.**
4. Default-pinning tests that must repoint: m19
   `default_run_reproduces_m18_baseline` (golden + 1050/21/histogram) and
   m18 `baseline_calibration_is_pinned` (21/1050/5); m18
   `winners_are_diverse` floor (5) holds at the new default (fact 3).

## Changes

1. `worldgen.rs`: add
   `pub const DEFAULT_DEMAND_BREADTH_SKEW_BPS: u16 = 7_500;` (doc comment
   cites `docs/emergence-study.md` §Recommended G5 worldgen envelope);
   `unwrap_or(0)` → `unwrap_or(DEFAULT_DEMAND_BREADTH_SKEW_BPS)`; update
   the field and `WorldProfile::skew_target` doc comments (skew 0 is no
   longer "the default"; it is the M18-baseline reference reachable by
   explicit override).
2. Tests:
   - m19: rename `default_run_reproduces_m18_baseline` →
     `skew_zero_reproduces_m18_baseline` with explicit `Some(0)` tuning —
     golden and all semantic assertions UNCHANGED;
   - m19: add `default_run_matches_m20_baseline` — default tuning, new
     per-world-rows FNV golden + the fact-3 semantics (45 / 2250 / 5 /
     histogram pinned at implementation);
   - m18: `baseline_calibration_is_pinned` becomes explicitly skew-0
     (rename to say so); property tests that run the default corpus
     (determinism, seed purity, no-designated-winner, conservation,
     diversity, classification) stay on the default and must pass at
     skew 7500 — the per-world-random skew target preserves the
     no-global-winner property by construction.
3. Documentation:
   - README emergence section: the new default baseline table (fact 3),
     plus "the M18 symmetric baseline remains reachable:
     `--vary demand-breadth-skew-bps=0`";
   - `docs/emergence-study.md`: a short dated addendum — recommendation
     accepted, default moved by M20, and the REPRODUCTION NOTE: the
     study's H1/H2/H4 tables were measured against the skew-0 baseline,
     so reproducing them post-M20 requires adding
     `--vary demand-breadth-skew-bps=0` to those commands;
   - `plan.md`: Phase 2O entry;
   - CLI help: note the default skew on the `emergence` command.

## Boundary

No promotion-rule, floor, formula, envelope-range, periods, or scenario
change. No M5/M6/M3 surface is touched; all four goldens must hold. The
ONLY behavioral change is the default value of one `Option` fallback,
observable solely through `prax emergence` without `--vary`.

## Acceptance

- Full `cargo test` green; `clippy --workspace --all-targets -- -D
  warnings`; `fmt --check`.
- `skew_zero_reproduces_m18_baseline` passes with the OLD golden constant
  (proves the M18 baseline survived re-defaulting).
- `default_run_matches_m20_baseline` pins the new default.
- All four series goldens (M0/M1/M2/M3) unchanged.
