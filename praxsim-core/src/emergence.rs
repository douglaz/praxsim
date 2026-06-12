//! Emergence-robustness batch runner and per-world outcome extraction.
//!
//! This is a MEASUREMENT instrument in the M4 tradition: it generates many
//! untuned V2 worlds (see [`crate::worldgen`]), runs each through the existing
//! barter/saleability/promotion machinery unchanged, and reads outcomes from
//! the public V2 surfaces only. It changes no promotion rule and asserts no
//! target on the emergence rate — the rate is REPORTED as the baseline.

use crate::good::{good_name, GoodId};
use crate::rng::Rng;
use crate::society::Society;
use crate::worldgen::{
    generate_world, generate_world_from_seed, GeneratedWorld, WorldClass, WorldEnvelope,
    WorldFamily, GOOD_POOL,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmergenceFormat {
    Table,
    Csv,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmergenceOutcome {
    pub world_index: u32,
    pub world_seed: u64,
    pub family: WorldFamily,
    pub class: WorldClass,
    pub population: u16,
    pub candidate_goods: u8,
    pub surplus_goods: u8,
    pub promoted: bool,
    pub winner: Option<GoodId>,
    pub promotion_tick: Option<u64>,
    pub winner_share_bps: u16,
    pub runner_up_share_bps: u16,
    pub money_units: u32,
    pub money_conserved: bool,
    pub barter_trades: u32,
    pub post_promotion_spot_trades: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmergenceSummary {
    pub worlds: u32,
    pub in_envelope: u32,
    pub out_of_envelope: u32,
    pub degenerate: u32,
    pub promoted_in_envelope: u32,
    pub emergence_rate_bps: u32,
    pub distinct_winners: u32,
    pub winner_histogram: Vec<(GoodId, u32)>,
    pub promotion_tick_median: Option<u64>,
    pub promotion_tick_p90: Option<u64>,
    pub degenerate_promotions: u32,
    pub conservation_failures: u32,
}

/// Promotion facts read purely from a society's public V2 surfaces. Works on
/// any `Society` that ran an emergent-money scenario — generated or hand-built
/// — which is what lets the harness reproduce the salt/gold anchors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PromotionFacts {
    pub promoted: bool,
    pub winner: Option<GoodId>,
    pub promotion_tick: Option<u64>,
    pub winner_share_bps: u16,
    pub runner_up_share_bps: u16,
    pub money_units: u32,
    pub money_conserved: bool,
    pub barter_trades: u32,
    pub post_promotion_spot_trades: u32,
}

/// Extract promotion facts from a finished society's public surfaces only:
/// `v2_records`, `barter_trades`, and the spot tape (`trades`). No
/// instrumentation is added inside the tick loop.
pub fn promotion_facts(society: &Society) -> PromotionFacts {
    let barter_trades = u32::try_from(society.barter_trades.len()).unwrap_or(u32::MAX);

    let promotion_records = society
        .v2_records
        .iter()
        .filter(|record| record.promoted_this_tick)
        .collect::<Vec<_>>();
    let Some(promotion) = promotion_records
        .iter()
        .copied()
        .min_by_key(|record| record.tick)
    else {
        return PromotionFacts {
            promoted: false,
            winner: None,
            promotion_tick: None,
            winner_share_bps: 0,
            runner_up_share_bps: 0,
            money_units: 0,
            money_conserved: true,
            barter_trades,
            post_promotion_spot_trades: 0,
        };
    };

    let promotion_tick = promotion.tick;
    let total_at_promotion = promotion.total_money_units;
    let money_conserved = society
        .v2_records
        .iter()
        .filter(|record| record.tick >= promotion_tick)
        .all(|record| record.total_money_units == total_at_promotion)
        && society.total_gold() == total_at_promotion
        && promotion_records.len() == 1;
    let post_promotion_spot_trades = u32::try_from(
        society
            .trades
            .iter()
            .filter(|trade| trade.tick > promotion_tick)
            .count(),
    )
    .unwrap_or(u32::MAX);

    PromotionFacts {
        promoted: true,
        winner: promotion.money_good,
        promotion_tick: Some(promotion_tick),
        winner_share_bps: promotion.candidate_share_bps.unwrap_or(0),
        runner_up_share_bps: promotion.runner_up_share_bps.unwrap_or(0),
        money_units: u32::try_from(total_at_promotion.0).unwrap_or(u32::MAX),
        money_conserved,
        barter_trades,
        post_promotion_spot_trades,
    }
}

/// Generate, run, and return one world's society together with its generated
/// metadata. Exposed so tests can inspect the runtime surfaces directly.
pub fn run_generated_world(
    master_seed: u64,
    world_index: u32,
    family: WorldFamily,
    envelope: &WorldEnvelope,
) -> (GeneratedWorld, Society) {
    let world = generate_world(master_seed, world_index, family, envelope);
    let periods = world.scenario.periods;
    let mut society = Society::from_scenario(world.scenario.clone());
    society.run(periods);
    (world, society)
}

fn outcome_for(
    world_index: u32,
    world: &GeneratedWorld,
    family: WorldFamily,
    society: &Society,
) -> EmergenceOutcome {
    let facts = promotion_facts(society);
    EmergenceOutcome {
        world_index,
        world_seed: world.world_seed,
        family,
        class: world.profile.class,
        population: world.profile.population,
        candidate_goods: world.profile.candidate_goods,
        surplus_goods: world.profile.surplus_goods,
        promoted: facts.promoted,
        winner: facts.winner,
        promotion_tick: facts.promotion_tick,
        winner_share_bps: facts.winner_share_bps,
        runner_up_share_bps: facts.runner_up_share_bps,
        money_units: facts.money_units,
        money_conserved: facts.money_conserved,
        barter_trades: facts.barter_trades,
        post_promotion_spot_trades: facts.post_promotion_spot_trades,
    }
}

/// Run the whole corpus: a deterministic, seed-pure batch of generated worlds.
/// Two runs with the same arguments are byte-identical. Worlds are never
/// resampled; the rate is computed over the in-envelope subset.
pub fn run_emergence_corpus(
    master_seed: u64,
    worlds: u32,
    family: WorldFamily,
    envelope: &WorldEnvelope,
) -> (Vec<EmergenceOutcome>, EmergenceSummary) {
    let mut outcomes = Vec::with_capacity(worlds as usize);
    let mut seed_rng = Rng::new(master_seed);
    for world_index in 0..worlds {
        let world_seed = seed_rng.next_u64();
        let world = generate_world_from_seed(world_seed, family, envelope);
        let periods = world.scenario.periods;
        let mut society = Society::from_scenario(world.scenario.clone());
        society.run(periods);
        outcomes.push(outcome_for(world_index, &world, family, &society));
    }
    let summary = summarize(&outcomes);
    (outcomes, summary)
}

fn summarize(outcomes: &[EmergenceOutcome]) -> EmergenceSummary {
    let worlds = u32::try_from(outcomes.len()).unwrap_or(u32::MAX);
    let mut in_envelope = 0u32;
    let mut out_of_envelope = 0u32;
    let mut degenerate = 0u32;
    let mut promoted_in_envelope = 0u32;
    let mut degenerate_promotions = 0u32;
    let mut conservation_failures = 0u32;

    // Winner histogram over the static pool, in id order (no HashMap).
    let mut histogram: Vec<(GoodId, u32)> = GOOD_POOL.iter().map(|good| (*good, 0u32)).collect();
    let mut promotion_ticks: Vec<u64> = Vec::new();

    for outcome in outcomes {
        match outcome.class {
            WorldClass::InEnvelope => in_envelope = in_envelope.saturating_add(1),
            WorldClass::OutOfEnvelope => out_of_envelope = out_of_envelope.saturating_add(1),
        }
        if outcome.family == WorldFamily::Degenerate {
            degenerate = degenerate.saturating_add(1);
            if outcome.promoted {
                degenerate_promotions = degenerate_promotions.saturating_add(1);
            }
        }
        if outcome.promoted {
            if outcome.class == WorldClass::InEnvelope {
                promoted_in_envelope = promoted_in_envelope.saturating_add(1);
                if let Some(tick) = outcome.promotion_tick {
                    promotion_ticks.push(tick);
                }
            }
            if !outcome.money_conserved {
                conservation_failures = conservation_failures.saturating_add(1);
            }
            if let Some(winner) = outcome.winner {
                if let Some(entry) = histogram.iter_mut().find(|(good, _)| *good == winner) {
                    entry.1 = entry.1.saturating_add(1);
                } else {
                    histogram.push((winner, 1));
                }
            }
        }
    }

    let winner_histogram: Vec<(GoodId, u32)> = histogram
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .collect();
    let distinct_winners = u32::try_from(winner_histogram.len()).unwrap_or(u32::MAX);

    let emergence_rate_bps = if in_envelope == 0 {
        0
    } else {
        u32::try_from(u64::from(promoted_in_envelope) * 10_000 / u64::from(in_envelope))
            .unwrap_or(u32::MAX)
    };

    promotion_ticks.sort_unstable();
    let promotion_tick_median = percentile(&promotion_ticks, 50);
    let promotion_tick_p90 = percentile(&promotion_ticks, 90);

    EmergenceSummary {
        worlds,
        in_envelope,
        out_of_envelope,
        degenerate,
        promoted_in_envelope,
        emergence_rate_bps,
        distinct_winners,
        winner_histogram,
        promotion_tick_median,
        promotion_tick_p90,
        degenerate_promotions,
        conservation_failures,
    }
}

/// Nearest-rank percentile over an ascending-sorted slice. Returns `None` for
/// an empty set. `p` is a whole percent in `0..=100`.
fn percentile(sorted: &[u64], p: u64) -> Option<u64> {
    if sorted.is_empty() {
        return None;
    }
    let n = sorted.len() as u64;
    let rank = (n * p).div_ceil(100).max(1);
    let index = (rank - 1).min(n - 1) as usize;
    Some(sorted[index])
}

pub const EMERGENCE_CSV_HEADER: &str = "world_index,world_seed,family,class,population,candidate_goods,surplus_goods,promoted,winner,promotion_tick,winner_share_bps,runner_up_share_bps,money_units,money_conserved,barter_trades,post_promotion_spot_trades";

pub const EMERGENCE_SUMMARY_CSV_HEADER: &str = "worlds,in_envelope,out_of_envelope,degenerate,promoted_in_envelope,emergence_rate_bps,distinct_winners,promotion_tick_median,promotion_tick_p90,degenerate_promotions,conservation_failures";

const EMERGENCE_TABLE_COLUMNS: [(&str, usize); 16] = [
    ("world", 5),
    ("seed", 20),
    ("family", 10),
    ("class", 12),
    ("pop", 3),
    ("cands", 5),
    ("surplus", 7),
    ("promoted", 8),
    ("winner", 6),
    ("tick", 4),
    ("share", 5),
    ("runner", 6),
    ("units", 5),
    ("conserved", 9),
    ("barter", 6),
    ("post_spot", 9),
];

pub fn render_emergence(
    outcomes: &[EmergenceOutcome],
    summary: &EmergenceSummary,
    format: EmergenceFormat,
) -> String {
    match format {
        EmergenceFormat::Csv => render_csv(outcomes, summary),
        EmergenceFormat::Table => render_table(outcomes, summary),
    }
}

fn winner_field(winner: Option<GoodId>) -> String {
    winner.map(good_name).unwrap_or("").to_string()
}

fn tick_field(tick: Option<u64>) -> String {
    tick.map(|tick| tick.to_string()).unwrap_or_default()
}

fn render_csv(outcomes: &[EmergenceOutcome], summary: &EmergenceSummary) -> String {
    let mut out = String::new();
    out.push_str(EMERGENCE_CSV_HEADER);
    out.push('\n');
    for outcome in outcomes {
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            outcome.world_index,
            outcome.world_seed,
            outcome.family.as_str(),
            outcome.class.as_str(),
            outcome.population,
            outcome.candidate_goods,
            outcome.surplus_goods,
            outcome.promoted,
            winner_field(outcome.winner),
            tick_field(outcome.promotion_tick),
            outcome.winner_share_bps,
            outcome.runner_up_share_bps,
            outcome.money_units,
            outcome.money_conserved,
            outcome.barter_trades,
            outcome.post_promotion_spot_trades,
        ));
    }

    out.push('\n');
    out.push_str(EMERGENCE_SUMMARY_CSV_HEADER);
    out.push('\n');
    out.push_str(&format!(
        "{},{},{},{},{},{},{},{},{},{},{}\n",
        summary.worlds,
        summary.in_envelope,
        summary.out_of_envelope,
        summary.degenerate,
        summary.promoted_in_envelope,
        summary.emergence_rate_bps,
        summary.distinct_winners,
        tick_field(summary.promotion_tick_median),
        tick_field(summary.promotion_tick_p90),
        summary.degenerate_promotions,
        summary.conservation_failures,
    ));

    out.push('\n');
    out.push_str("winner,promotions\n");
    for (good, count) in &summary.winner_histogram {
        out.push_str(&format!("{},{}\n", good_name(*good), count));
    }

    out
}

fn render_table(outcomes: &[EmergenceOutcome], summary: &EmergenceSummary) -> String {
    let mut out = String::new();
    let header = EMERGENCE_TABLE_COLUMNS
        .iter()
        .map(|(label, _)| (*label).to_string())
        .collect::<Vec<_>>();
    let rows = outcomes
        .iter()
        .map(emergence_table_record_values)
        .collect::<Vec<_>>();
    let widths = emergence_table_widths(&header, &rows);

    push_emergence_table_row(&mut out, &header, &widths);
    for row in &rows {
        push_emergence_table_row(&mut out, row, &widths);
    }

    out.push('\n');
    out.push_str("summary:\n");
    out.push_str(&format!("  worlds: {}\n", summary.worlds));
    out.push_str(&format!("  in_envelope: {}\n", summary.in_envelope));
    out.push_str(&format!("  out_of_envelope: {}\n", summary.out_of_envelope));
    out.push_str(&format!("  degenerate: {}\n", summary.degenerate));
    out.push_str(&format!(
        "  promoted_in_envelope: {}\n",
        summary.promoted_in_envelope
    ));
    out.push_str(&format!(
        "  emergence_rate_bps: {} (promoted/in_envelope)\n",
        summary.emergence_rate_bps
    ));
    out.push_str(&format!(
        "  distinct_winners: {}\n",
        summary.distinct_winners
    ));
    out.push_str(&format!(
        "  promotion_tick_median: {}\n",
        tick_field(summary.promotion_tick_median)
    ));
    out.push_str(&format!(
        "  promotion_tick_p90: {}\n",
        tick_field(summary.promotion_tick_p90)
    ));
    out.push_str(&format!(
        "  degenerate_promotions: {} (must be 0)\n",
        summary.degenerate_promotions
    ));
    out.push_str(&format!(
        "  conservation_failures: {} (must be 0)\n",
        summary.conservation_failures
    ));
    out.push_str("  winner_histogram:\n");
    for (good, count) in &summary.winner_histogram {
        out.push_str(&format!("    {}: {}\n", good_name(*good), count));
    }

    out
}

fn emergence_table_widths(header: &[String], rows: &[Vec<String>]) -> Vec<usize> {
    EMERGENCE_TABLE_COLUMNS
        .iter()
        .enumerate()
        .map(|(index, (label, min_width))| {
            let row_width = rows
                .iter()
                .filter_map(|row| row.get(index))
                .map(String::len)
                .max()
                .unwrap_or(0);
            (*min_width)
                .max(label.len())
                .max(header.get(index).map(String::len).unwrap_or(0))
                .max(row_width)
        })
        .collect()
}

fn push_emergence_table_row(out: &mut String, values: &[String], widths: &[usize]) {
    for (index, (value, width)) in values.iter().zip(widths).enumerate() {
        if index > 0 {
            out.push(' ');
        }
        let width = *width;
        out.push_str(&format!("{value:>width$}"));
    }
    out.push('\n');
}

fn emergence_table_record_values(outcome: &EmergenceOutcome) -> Vec<String> {
    vec![
        outcome.world_index.to_string(),
        outcome.world_seed.to_string(),
        outcome.family.as_str().to_string(),
        outcome.class.as_str().to_string(),
        outcome.population.to_string(),
        outcome.candidate_goods.to_string(),
        outcome.surplus_goods.to_string(),
        outcome.promoted.to_string(),
        winner_field(outcome.winner),
        tick_field(outcome.promotion_tick),
        outcome.winner_share_bps.to_string(),
        outcome.runner_up_share_bps.to_string(),
        outcome.money_units.to_string(),
        outcome.money_conserved.to_string(),
        outcome.barter_trades.to_string(),
        outcome.post_promotion_spot_trades.to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::{percentile, render_emergence, run_emergence_corpus, EmergenceFormat};
    use crate::worldgen::{WorldEnvelope, WorldFamily};

    #[test]
    fn percentile_uses_nearest_rank() {
        let data: Vec<u64> = (1..=10).collect();
        assert_eq!(percentile(&data, 50), Some(5));
        assert_eq!(percentile(&data, 90), Some(9));
        assert_eq!(percentile(&[], 50), None);
        assert_eq!(percentile(&[7], 90), Some(7));
    }

    #[test]
    fn corpus_is_deterministic() {
        let envelope = WorldEnvelope::default();
        let (first, summary_a) = run_emergence_corpus(18, 12, WorldFamily::Random, &envelope);
        let (second, summary_b) = run_emergence_corpus(18, 12, WorldFamily::Random, &envelope);
        assert_eq!(first, second);
        assert_eq!(summary_a, summary_b);
        let csv_a = render_emergence(&first, &summary_a, EmergenceFormat::Csv);
        let csv_b = render_emergence(&second, &summary_b, EmergenceFormat::Csv);
        assert_eq!(csv_a, csv_b);
    }
}
