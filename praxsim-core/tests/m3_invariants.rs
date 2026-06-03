use praxsim_core::good::Gold;
use praxsim_core::money::Regime;
use praxsim_core::purpose::CreditSource;
use praxsim_core::scenario::{builtin_market_scenario, EventKind, ScenarioName};
use praxsim_core::shadow::run_credit_disabled_shadow;
use praxsim_core::society::run_m3_with_shadow;

#[test]
fn fiduciary_expansion_opens_a_rate_gap() {
    let scenario = builtin_market_scenario(ScenarioName::FractionalReserve);
    let society = run_m3_with_shadow(scenario);

    assert!(society
        .loan_trades
        .iter()
        .any(|trade| matches!(trade.funding, CreditSource::BankFiduciary(_))));
    assert!(society
        .m3_records
        .iter()
        .any(|record| record.demand_claims > Gold::ZERO));
    assert!(society
        .m3_records
        .iter()
        .any(|record| record.fiduciary > Gold::ZERO));

    let active_positive_gap_ticks = society
        .m3_records
        .iter()
        .filter(|record| {
            record.bank_credit_issued > Gold::ZERO && record.shadow_rate_gap_bps.unwrap_or(0) > 0
        })
        .count();
    assert!(
        active_positive_gap_ticks >= 2,
        "expected at least two active bank-credit ticks with positive shadow gap"
    );
}

#[test]
fn expansion_then_stop_busts_and_consumes_capital() {
    let scenario = builtin_market_scenario(ScenarioName::FiatCreditExpansion);
    let stop_tick = scenario
        .events
        .iter()
        .find_map(|event| match event.kind {
            EventKind::StopIssuerCredit { .. } => Some(event.tick.0),
            _ => None,
        })
        .expect("fiat-credit-expansion has a stop event");
    let shadow = run_credit_disabled_shadow(&scenario);
    let society = run_m3_with_shadow(scenario);
    let records = &society.m3_records;

    let credit_tick = records
        .iter()
        .find(|record| record.fiat_credit_issued > Gold::ZERO)
        .map(|record| record.m2.tick)
        .expect("created credit rises");
    let gap_tick = records
        .iter()
        .find(|record| record.shadow_rate_gap_bps.unwrap_or(0) > 0)
        .map(|record| record.m2.tick)
        .expect("shadow gap opens");
    let structure_tick = records
        .iter()
        .enumerate()
        .find(|(index, record)| {
            record.m2.tick < stop_tick
                && record.m2.structure_length_ticks_x100
                    > shadow
                        .structure_length_ticks_x100
                        .get(*index)
                        .copied()
                        .unwrap_or(0)
        })
        .map(|(_, record)| record.m2.tick)
        .expect("boom structure rises above shadow baseline");
    let bust_tick = records
        .iter()
        .find(|record| record.m2.tick > stop_tick && record.bust_abandoned_projects > 0)
        .map(|record| record.m2.tick)
        .expect("long project is abandoned after stop");
    let consumed_tick = records
        .iter()
        .find(|record| {
            record.m2.tick >= bust_tick
                && (record.m2.capital_labor_consumed > 0 || record.m2.capital_goods_consumed > 0)
        })
        .map(|record| record.m2.tick)
        .expect("abandonment consumes real capital");
    let bad_debt_or_retirement_tick = records
        .iter()
        .find(|record| {
            record.m2.tick >= stop_tick
                && (record.m2.debts_defaulted > 0 || record.credit_retired > Gold::ZERO)
        })
        .map(|record| record.m2.tick)
        .expect("stopped credit ends in repayment retirement or bad debt");

    assert!(credit_tick <= gap_tick);
    assert!(gap_tick <= structure_tick);
    assert!(structure_tick < stop_tick);
    assert!(stop_tick < bust_tick);
    assert!(bust_tick <= consumed_tick);
    assert!(stop_tick <= bad_debt_or_retirement_tick);
    assert!(records
        .iter()
        .filter(|record| record.m2.tick >= stop_tick)
        .all(|record| record.fiat_credit_issued == Gold::ZERO));
}

#[test]
fn fractional_then_suspension_widens_gap() {
    let scenario = builtin_market_scenario(ScenarioName::SuspensionOfConvertibility);
    let suspension_tick = scenario
        .events
        .iter()
        .find_map(|event| match event.kind {
            EventKind::SetRegime(Regime::SuspendedConvertibility) => Some(event.tick.0),
            _ => None,
        })
        .expect("suspension event exists");
    let society = run_m3_with_shadow(scenario);

    let before_peak = peak_shadow_gap(&society.m3_records, |tick| tick < suspension_tick);
    let after_peak = peak_shadow_gap(&society.m3_records, |tick| tick >= suspension_tick);
    assert!(
        after_peak > before_peak,
        "suspension should widen the peak shadow gap"
    );

    let before_capacity = society
        .m3_records
        .iter()
        .filter(|record| record.m2.tick < suspension_tick)
        .map(|record| record.bank_credit_issued.0)
        .max()
        .unwrap_or(0);
    let after_capacity = society
        .m3_records
        .iter()
        .filter(|record| record.m2.tick >= suspension_tick)
        .map(|record| record.bank_credit_issued.0)
        .max()
        .unwrap_or(0);
    assert!(after_capacity > before_capacity);
}

fn peak_shadow_gap(
    records: &[praxsim_core::record::M3Record],
    tick_filter: impl Fn(u64) -> bool,
) -> i64 {
    records
        .iter()
        .filter(|record| tick_filter(record.m2.tick))
        .filter_map(|record| record.shadow_rate_gap_bps)
        .max()
        .unwrap_or(i64::MIN)
}
