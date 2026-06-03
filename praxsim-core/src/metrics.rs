//! Read-only simulation measurements.

use std::collections::BTreeMap;

use crate::agent::AgentId;
use crate::agio::AgioSchedule;
use crate::capital::{M2Project, M2ProjectState, ProjectOutputLot};
use crate::good::Gold;
use crate::market::Trade;
use crate::project::Tick;
use crate::purpose::{CreditLender, CreditSource, LoanPurpose};
use crate::record::M3Record;
use crate::timemarket::{DebtId, LoanOrder, LoanSide, LoanTrade};

const BPS_SCALE: u128 = 10_000;

pub fn agio_bps_per_tick(present: Gold, future: Gold, horizon: u8) -> Option<i64> {
    if present == Gold::ZERO || future < present || horizon == 0 {
        return None;
    }
    let premium = i128::from(future.0.saturating_sub(present.0));
    let denom = i128::from(present.0).checked_mul(i128::from(horizon))?;
    let bps = premium
        .checked_mul(i128::try_from(BPS_SCALE).ok()?)?
        .checked_div(denom)?;
    i64::try_from(bps).ok()
}

pub fn weighted_loan_bps(trades: &[LoanTrade]) -> Option<i64> {
    let mut weighted = 0i128;
    let mut weight = 0i128;
    for trade in trades {
        let bps = i128::from(agio_bps_per_tick(
            trade.present,
            trade.future_due,
            trade.horizon,
        )?);
        let present = i128::from(trade.present.0);
        weighted = weighted.checked_add(bps.checked_mul(present)?)?;
        weight = weight.checked_add(present)?;
    }
    if weight == 0 {
        None
    } else {
        i64::try_from(weighted / weight).ok()
    }
}

pub fn proxy_trades_from_schedules(
    tick: u64,
    schedules: &[(AgentId, AgioSchedule)],
) -> Vec<LoanTrade> {
    let mut lends = Vec::new();
    let mut borrows = Vec::new();
    let mut seq = 0u64;
    for (agent, schedule) in schedules {
        for horizon in [1u8, 2, 4, 7] {
            if let Some(future_limit) = schedule.min_future_due_for_lending(Gold(1), horizon) {
                seq += 1;
                lends.push(LoanOrder {
                    agent: *agent,
                    lender: CreditLender::Agent(*agent),
                    side: LoanSide::Lend,
                    present: Gold(1),
                    future_limit,
                    horizon,
                    seq,
                    expires_tick: tick.saturating_add(3),
                    purpose: LoanPurpose::Consumption,
                    funding: CreditSource::Commodity,
                });
            }
            if let Some(future_limit) = schedule.max_future_due_for_borrowing(Gold(1), horizon) {
                seq += 1;
                borrows.push(LoanOrder {
                    agent: *agent,
                    lender: CreditLender::Agent(*agent),
                    side: LoanSide::Borrow,
                    present: Gold(1),
                    future_limit,
                    horizon,
                    seq,
                    expires_tick: tick.saturating_add(3),
                    purpose: LoanPurpose::Consumption,
                    funding: CreditSource::Commodity,
                });
            }
        }
    }

    // Mirror the live loan book's resting-lend pricing: every lend order rests
    // first, then each borrow order (in arrival/seq order) crosses against the
    // best resting lend (lowest future_limit, earliest seq) and trades at that
    // resting order's limit.
    borrows.sort_by_key(|order| order.seq);
    let mut trades = Vec::new();
    let mut resting_lends: BTreeMap<(Gold, u8), BTreeMap<(Gold, u64), LoanOrder>> = BTreeMap::new();
    for lend in lends {
        resting_lends
            .entry((lend.present, lend.horizon))
            .or_default()
            .insert((lend.future_limit, lend.seq), lend);
    }
    for borrow in &borrows {
        let Some(book) = resting_lends.get_mut(&(borrow.present, borrow.horizon)) else {
            continue;
        };
        let selected = book
            .range(..=(borrow.future_limit, u64::MAX))
            .find(|(_, lend)| lend.agent != borrow.agent)
            .map(|(key, _)| *key);
        if let Some(key) = selected {
            let lend = book.remove(&key).expect("selected lend exists");
            trades.push(LoanTrade {
                tick,
                lender: CreditLender::Agent(lend.agent),
                borrower: borrow.agent,
                present: lend.present,
                future_due: lend.future_limit,
                horizon: lend.horizon,
                debt: DebtId(0),
                purpose: LoanPurpose::Consumption,
                project: None,
                funding: CreditSource::Commodity,
            });
        }
    }
    trades
}

pub fn structure_length_ticks_x100(projects: &[M2Project], tick: Tick) -> u64 {
    let mut weighted = 0u128;
    let mut total_weight = 0u128;
    for project in projects {
        if !matches!(
            project.state,
            M2ProjectState::Forming | M2ProjectState::Waiting
        ) {
            continue;
        }
        let remaining = project.maturity.0.saturating_sub(tick.0);
        let weight =
            u128::from(project.advanced_gold.0).saturating_add(u128::from(project.labor_advanced));
        if weight == 0 {
            continue;
        }
        weighted = weighted.saturating_add(u128::from(remaining).saturating_mul(weight));
        total_weight = total_weight.saturating_add(weight);
    }
    weighted
        .saturating_mul(100)
        .checked_div(total_weight)
        .and_then(|value| u64::try_from(value).ok())
        .unwrap_or(0)
}

pub fn cumulative_project_revenue(lots: &[ProjectOutputLot]) -> Gold {
    lots.iter()
        .fold(Gold::ZERO, |total, lot| total.saturating_add(lot.proceeds))
}

pub fn cumulative_project_profit(projects: &[M2Project], lots: &[ProjectOutputLot]) -> i64 {
    let mut profit = 0i128;
    for project in projects {
        if project.state != M2ProjectState::Sold {
            continue;
        }
        let revenue = lots
            .iter()
            .filter(|lot| lot.project == project.id)
            .fold(Gold::ZERO, |total, lot| total.saturating_add(lot.proceeds));
        profit += i128::from(revenue.0);
        profit -= i128::from(project.advanced_gold.0);
        profit -= i128::from(project.input_cost_basis.0);
    }
    i64::try_from(profit).unwrap_or_else(|_| {
        if profit.is_negative() {
            i64::MIN
        } else {
            i64::MAX
        }
    })
}

/// Total absolute project forecast error for projects that reached sale or abandonment.
///
/// Returns `None` instead of saturating if an extreme finished run exceeds `u128`.
pub fn aggregate_project_forecast_error(
    projects: &[M2Project],
    lots: &[ProjectOutputLot],
) -> Option<u128> {
    let mut realized_by_project = BTreeMap::new();
    for lot in lots {
        let realized = realized_by_project.entry(lot.project).or_insert(0u128);
        *realized = realized.checked_add(u128::from(lot.proceeds.0))?;
    }

    let mut total = 0u128;
    for project in projects {
        if !matches!(
            project.state,
            M2ProjectState::Sold | M2ProjectState::Abandoned
        ) {
            continue;
        }
        let realized = realized_by_project.get(&project.id).copied().unwrap_or(0);
        let expected = u128::from(project.expected_revenue.0);
        total = total.checked_add(expected.abs_diff(realized))?;
    }
    Some(total)
}

/// Population variance of per-tick TMS changes, computed with integer arithmetic.
pub fn tms_growth_variance(records: &[M3Record]) -> Option<u128> {
    let n = u128::try_from(records.len().saturating_sub(1)).ok()?;
    let sum = records.windows(2).try_fold(0i128, |sum, window| {
        sum.checked_add(signed_gold_delta(window[0].tms, window[1].tms))
    })?;
    integer_population_variance_from_parts(
        records
            .windows(2)
            .map(|window| signed_gold_delta(window[0].tms, window[1].tms)),
        n,
        sum,
    )
}

/// Run-wide realized price instability, measured as each trade's relative
/// deviation from its own good's volume-weighted average price.
///
/// The final basket is weighted by raw traded quantity across goods. That is a
/// deliberately simple realized-volume basket for the M3 hard/soft-money
/// direction test, not an equal-weighted index.
/// Returns `None` instead of saturating if an extreme tape exceeds `u128`.
pub fn basket_relative_price_dispersion(trades: &[Trade]) -> Option<u128> {
    let mut totals_by_good = BTreeMap::new();
    for trade in trades {
        if trade.qty == 0 {
            continue;
        }
        let qty = u128::from(trade.qty);
        let value = u128::from(trade.price.0).checked_mul(qty)?;
        let (total_value, total_qty) = totals_by_good.entry(trade.good).or_insert((0u128, 0u128));
        *total_value = total_value.checked_add(value)?;
        *total_qty = total_qty.checked_add(qty)?;
    }

    let mut weighted_bps = 0u128;
    let mut total_qty = 0u128;
    for trade in trades {
        if trade.qty == 0 {
            continue;
        }
        let (baseline_value, baseline_qty) = totals_by_good.get(&trade.good).copied()?;
        if baseline_qty == 0 {
            return None;
        }
        let qty = u128::from(trade.qty);
        if baseline_value == 0 {
            // Zero-price goods still count in the realized basket weight; they
            // contribute no within-good price dispersion.
            total_qty = total_qty.checked_add(qty)?;
            continue;
        }
        let diff_bps = scaled_relative_deviation_bps(trade.price, baseline_qty, baseline_value)?;
        weighted_bps = weighted_bps.checked_add(diff_bps.checked_mul(qty)?)?;
        total_qty = total_qty.checked_add(qty)?;
    }
    Some(weighted_bps.checked_div(total_qty).unwrap_or(0))
}

fn scaled_relative_deviation_bps(
    price: Gold,
    baseline_qty: u128,
    baseline_value: u128,
) -> Option<u128> {
    if baseline_value == 0 {
        return None;
    }
    let realized_value_at_baseline_qty = u128::from(price.0).checked_mul(baseline_qty)?;
    let deviation = realized_value_at_baseline_qty.abs_diff(baseline_value);
    mul_div_floor(deviation, BPS_SCALE, baseline_value)
}

fn signed_gold_delta(previous: Gold, next: Gold) -> i128 {
    i128::from(next.0) - i128::from(previous.0)
}

#[cfg(test)]
fn integer_population_variance(values: &[i128]) -> Option<u128> {
    let n = u128::try_from(values.len()).ok()?;
    let sum = values
        .iter()
        .try_fold(0i128, |sum, value| sum.checked_add(*value))?;
    integer_population_variance_from_parts(values.iter().copied(), n, sum)
}

fn integer_population_variance_from_parts(
    values: impl IntoIterator<Item = i128>,
    n: u128,
    sum: i128,
) -> Option<u128> {
    if n < 2 {
        return Some(0);
    }
    let n_i128 = i128::try_from(n).ok()?;
    let center = sum.div_euclid(n_i128);
    let residual = u128::try_from(sum.rem_euclid(n_i128)).ok()?;

    let mut mean_square = 0u128;
    let mut remainder_sum = 0u128;
    for value in values {
        let distance = value.checked_sub(center)?.unsigned_abs();
        let (quotient, remainder) = square_div_rem(distance, n)?;
        mean_square = mean_square.checked_add(quotient)?;
        remainder_sum = remainder_sum.checked_add(remainder)?;
        if remainder_sum >= n {
            let carry = remainder_sum / n;
            mean_square = mean_square.checked_add(carry)?;
            remainder_sum %= n;
        }
    }

    let residual_square = residual.checked_mul(residual)?;
    let scaled_remainder = remainder_sum.checked_mul(n)?;
    Some(if scaled_remainder >= residual_square {
        mean_square
    } else {
        mean_square.saturating_sub(1)
    })
}

fn square_div_rem(value: u128, denominator: u128) -> Option<(u128, u128)> {
    if denominator == 0 {
        return None;
    }
    let quotient = value / denominator;
    let remainder = value % denominator;

    let whole_square = quotient.checked_mul(quotient)?.checked_mul(denominator)?;
    let cross = quotient.checked_mul(remainder)?.checked_mul(2)?;
    let remainder_square = remainder.checked_mul(remainder)?;
    let divided_remainder = remainder_square / denominator;
    let square_remainder = remainder_square % denominator;
    let square_quotient = whole_square
        .checked_add(cross)?
        .checked_add(divided_remainder)?;
    Some((square_quotient, square_remainder))
}

fn mul_div_floor(multiplicand: u128, multiplier: u128, denominator: u128) -> Option<u128> {
    mul_div_rem(multiplicand, multiplier, denominator).map(|(quotient, _)| quotient)
}

fn mul_div_rem(
    multiplicand: u128,
    mut multiplier: u128,
    denominator: u128,
) -> Option<(u128, u128)> {
    if denominator == 0 {
        return None;
    }

    let mut quotient = 0u128;
    let mut remainder = 0u128;
    let mut term_quotient = multiplicand / denominator;
    let mut term_remainder = multiplicand % denominator;

    while multiplier > 0 {
        if multiplier & 1 == 1 {
            (quotient, remainder) = add_quotient_remainder(
                quotient,
                remainder,
                term_quotient,
                term_remainder,
                denominator,
            )?;
        }

        multiplier >>= 1;
        if multiplier == 0 {
            break;
        }
        (term_quotient, term_remainder) =
            double_quotient_remainder(term_quotient, term_remainder, denominator)?;
    }

    Some((quotient, remainder))
}

fn double_quotient_remainder(
    quotient: u128,
    remainder: u128,
    denominator: u128,
) -> Option<(u128, u128)> {
    let quotient = quotient.checked_mul(2)?;
    let (remainder, carry) = add_remainders(remainder, remainder, denominator);
    Some((quotient.checked_add(carry)?, remainder))
}

fn add_quotient_remainder(
    quotient: u128,
    remainder: u128,
    add_quotient: u128,
    add_remainder: u128,
    denominator: u128,
) -> Option<(u128, u128)> {
    let quotient = quotient.checked_add(add_quotient)?;
    let (remainder, carry) = add_remainders(remainder, add_remainder, denominator);
    Some((quotient.checked_add(carry)?, remainder))
}

fn add_remainders(left: u128, right: u128, denominator: u128) -> (u128, u128) {
    debug_assert!(denominator > 0);
    debug_assert!(left < denominator);
    debug_assert!(right < denominator);
    let wrap_threshold = denominator - right;
    if left >= wrap_threshold {
        (left - wrap_threshold, 1)
    } else {
        (left + right, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        aggregate_project_forecast_error, basket_relative_price_dispersion,
        integer_population_variance, scaled_relative_deviation_bps, structure_length_ticks_x100,
    };
    use crate::agent::AgentId;
    use crate::capital::{
        build_fish_trap_line, start_project, M2ProjectId, M2ProjectState, ProjectOutputLot,
    };
    use crate::good::{Gold, FOOD, WOOD};
    use crate::market::Trade;
    use crate::project::Tick;

    #[test]
    fn structure_length_is_derived_from_projects() {
        let line = build_fish_trap_line();
        let mut project = start_project(
            AgentId(1),
            &line,
            M2ProjectId(1),
            Tick(0),
            Gold(9),
            Gold::ZERO,
        );
        project.advanced_gold = Gold(3);
        project.labor_advanced = 1;

        assert_eq!(structure_length_ticks_x100(&[project], Tick(1)), 300);
    }

    #[test]
    fn variance_handles_large_practical_common_offset() {
        let high = i128::from(u64::MAX);
        assert_eq!(integer_population_variance(&[high - 2, high]), Some(1));
    }

    #[test]
    fn variance_scales_before_accumulating_large_squares() {
        let high = i128::from(u64::MAX);
        let values = (0..256)
            .map(|index| if index % 2 == 0 { 0 } else { high })
            .collect::<Vec<_>>();
        let high_u128 = u128::from(u64::MAX);
        let expected = high_u128
            .checked_mul(high_u128)
            .and_then(|value| value.checked_div(4))
            .expect("u64 square fits in u128");

        assert_eq!(integer_population_variance(&values), Some(expected));
    }

    #[test]
    fn variance_handles_large_total_displacement_from_center() {
        let high = u64::MAX / 32;
        let mut values = vec![i128::from(high); 256];
        values.push(0);
        let high_u128 = u128::from(high);
        let expected = high_u128
            .checked_mul(high_u128)
            .and_then(|value| value.checked_mul(256))
            .and_then(|value| value.checked_div(257 * 257))
            .expect("scaled u64 square fits in u128");

        assert_eq!(integer_population_variance(&values), Some(expected));
    }

    #[test]
    fn variance_handles_large_symmetric_deltas() {
        let high = i128::from(u64::MAX);
        let expected = u128::from(u64::MAX)
            .checked_mul(u128::from(u64::MAX))
            .expect("u64 square fits in u128");

        assert_eq!(integer_population_variance(&[-high, high]), Some(expected));
    }

    #[test]
    fn variance_handles_odd_valid_gold_swings() {
        let high = i128::from(u64::MAX);
        let high_u128 = u128::from(u64::MAX);
        let square = high_u128
            .checked_mul(high_u128)
            .expect("u64 square fits in u128");
        let expected = (square / 9)
            .checked_mul(8)
            .and_then(|value| value.checked_add((square % 9) * 8 / 9))
            .expect("scaled u64 square fits in u128");

        assert_eq!(
            integer_population_variance(&[-high, high, high]),
            Some(expected)
        );
    }

    #[test]
    fn variance_reports_impractical_intermediate_overflow() {
        assert_eq!(integer_population_variance(&[i128::MIN, i128::MAX]), None);
    }

    #[test]
    fn forecast_error_aggregates_finished_projects_only() {
        let line = build_fish_trap_line();
        let mut sold = start_project(
            AgentId(1),
            &line,
            M2ProjectId(1),
            Tick(0),
            Gold(20),
            Gold::ZERO,
        );
        sold.state = M2ProjectState::Sold;
        let mut abandoned = start_project(
            AgentId(1),
            &line,
            M2ProjectId(2),
            Tick(0),
            Gold(7),
            Gold::ZERO,
        );
        abandoned.state = M2ProjectState::Abandoned;
        let waiting = start_project(
            AgentId(1),
            &line,
            M2ProjectId(3),
            Tick(0),
            Gold(50),
            Gold::ZERO,
        );
        let lots = [
            ProjectOutputLot {
                project: M2ProjectId(1),
                owner: AgentId(1),
                good: FOOD,
                qty_remaining: 0,
                proceeds: Gold(12),
            },
            ProjectOutputLot {
                project: M2ProjectId(1),
                owner: AgentId(1),
                good: FOOD,
                qty_remaining: 0,
                proceeds: Gold(5),
            },
        ];

        assert_eq!(
            aggregate_project_forecast_error(&[sold, abandoned, waiting], &lots),
            Some(10)
        );
    }

    #[test]
    fn basket_dispersion_uses_realized_average_price_baseline() {
        let trades = [
            Trade {
                tick: 0,
                good: FOOD,
                buyer: AgentId(1),
                seller: AgentId(2),
                price: Gold(10),
                qty: 1,
            },
            Trade {
                tick: 1,
                good: FOOD,
                buyer: AgentId(2),
                seller: AgentId(1),
                price: Gold(30),
                qty: 1,
            },
        ];

        assert_eq!(basket_relative_price_dispersion(&trades), Some(5_000));
    }

    #[test]
    fn basket_dispersion_keeps_fractional_average_baseline() {
        let trades = [
            Trade {
                tick: 0,
                good: FOOD,
                buyer: AgentId(1),
                seller: AgentId(2),
                price: Gold(1),
                qty: 1,
            },
            Trade {
                tick: 1,
                good: FOOD,
                buyer: AgentId(2),
                seller: AgentId(1),
                price: Gold(2),
                qty: 1,
            },
        ];

        assert_eq!(basket_relative_price_dispersion(&trades), Some(3_333));
    }

    #[test]
    fn basket_dispersion_handles_zero_price_baseline() {
        let trades = [
            Trade {
                tick: 0,
                good: FOOD,
                buyer: AgentId(1),
                seller: AgentId(2),
                price: Gold::ZERO,
                qty: 1,
            },
            Trade {
                tick: 1,
                good: FOOD,
                buyer: AgentId(2),
                seller: AgentId(1),
                price: Gold::ZERO,
                qty: 1,
            },
        ];

        assert_eq!(basket_relative_price_dispersion(&trades), Some(0));
    }

    #[test]
    fn basket_dispersion_counts_zero_price_goods_in_basket_weight() {
        let trades = [
            Trade {
                tick: 0,
                good: FOOD,
                buyer: AgentId(1),
                seller: AgentId(2),
                price: Gold(10),
                qty: 1,
            },
            Trade {
                tick: 1,
                good: FOOD,
                buyer: AgentId(2),
                seller: AgentId(1),
                price: Gold(30),
                qty: 1,
            },
            Trade {
                tick: 0,
                good: WOOD,
                buyer: AgentId(1),
                seller: AgentId(2),
                price: Gold::ZERO,
                qty: 3,
            },
            Trade {
                tick: 1,
                good: WOOD,
                buyer: AgentId(2),
                seller: AgentId(1),
                price: Gold::ZERO,
                qty: 3,
            },
        ];

        assert_eq!(basket_relative_price_dispersion(&trades), Some(1_250));
    }

    #[test]
    fn basket_dispersion_preserves_positive_subunit_baseline() {
        let trades = [
            Trade {
                tick: 0,
                good: FOOD,
                buyer: AgentId(1),
                seller: AgentId(2),
                price: Gold(1),
                qty: 1,
            },
            Trade {
                tick: 0,
                good: FOOD,
                buyer: AgentId(2),
                seller: AgentId(1),
                price: Gold::ZERO,
                qty: 20_000,
            },
        ];

        assert_eq!(basket_relative_price_dispersion(&trades), Some(19_999));
    }

    #[test]
    fn relative_deviation_avoids_scaled_trade_value_overflow() {
        let baseline_qty = u128::from(u64::MAX) + 1;
        let baseline_value = u128::from(u64::MAX);
        let expected = u128::from(u64::MAX)
            .checked_mul(10_000)
            .expect("scaled u64 max fits in u128");

        assert_eq!(
            scaled_relative_deviation_bps(Gold(u64::MAX), baseline_qty, baseline_value),
            Some(expected)
        );
    }
}
