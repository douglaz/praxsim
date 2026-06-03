//! Read-only M2 measurements.

use std::collections::BTreeMap;

use crate::agent::AgentId;
use crate::agio::AgioSchedule;
use crate::capital::{M2Project, M2ProjectState, ProjectOutputLot};
use crate::good::Gold;
use crate::project::Tick;
use crate::purpose::{CreditLender, CreditSource, LoanPurpose};
use crate::timemarket::{DebtId, LoanOrder, LoanSide, LoanTrade};

pub fn agio_bps_per_tick(present: Gold, future: Gold, horizon: u8) -> Option<i64> {
    if present == Gold::ZERO || future < present || horizon == 0 {
        return None;
    }
    let premium = i128::from(future.0.saturating_sub(present.0));
    let denom = i128::from(present.0).checked_mul(i128::from(horizon))?;
    let bps = premium.checked_mul(10_000)?.checked_div(denom)?;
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

#[cfg(test)]
mod tests {
    use super::structure_length_ticks_x100;
    use crate::agent::AgentId;
    use crate::capital::{build_fish_trap_line, start_project, M2ProjectId};
    use crate::good::Gold;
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
}
