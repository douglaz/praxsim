use praxsim_core::good::Gold;
use praxsim_core::money::Regime;
use praxsim_core::scenario::{builtin_market_scenario, ScenarioName};
use praxsim_core::society::Society;

const M3_SCENARIOS: [(ScenarioName, Regime); 6] = [
    (ScenarioName::CommodityCreditNeutral, Regime::SoundGold),
    (
        ScenarioName::FractionalReserve,
        Regime::FractionalConvertible,
    ),
    (
        ScenarioName::SuspensionOfConvertibility,
        Regime::SuspendedConvertibility,
    ),
    (ScenarioName::FiatCreditExpansion, Regime::Fiat),
    (ScenarioName::FiatFiscalCantillon, Regime::Fiat),
    (ScenarioName::CantillonIsolation, Regime::Fiat),
];

#[test]
fn money_ledgers_reconcile_every_tick() {
    for (name, expected_regime) in M3_SCENARIOS {
        let scenario = builtin_market_scenario(name);
        let initial_gold = scenario
            .agents
            .iter()
            .fold(Gold::ZERO, |total, agent| total.saturating_add(agent.gold));
        let periods = scenario.periods;
        let mut society = Society::from_scenario(scenario);

        for tick in 0..periods {
            society.step();
            assert!(
                society.money_ledgers_reconcile(),
                "M3 ledger failed to reconcile for {name:?} at tick {tick}"
            );
            assert_eq!(society.m2_records.len(), 0);
            assert_eq!(society.m3_records.len(), usize::try_from(tick + 1).unwrap());

            let record = society.m3_records.last().expect("M3 record per tick");
            assert_eq!(record.regime, expected_regime);
            assert_eq!(
                record.public_specie.saturating_add(record.bank_reserves),
                initial_gold
            );
            assert_eq!(record.public_fiat, Gold::ZERO);
            assert_eq!(record.time_deposits, Gold::ZERO);
            if name == ScenarioName::FractionalReserve {
                assert_eq!(
                    record.tms,
                    record.public_specie.saturating_add(record.demand_claims)
                );
                assert_eq!(record.m2.total_gold, initial_gold);
                assert!(record.fiduciary <= record.demand_claims);
            } else {
                assert_eq!(record.demand_claims, Gold::ZERO);
                assert_eq!(record.bank_reserves, Gold::ZERO);
                assert_eq!(record.fiduciary, Gold::ZERO);
                assert_eq!(record.tms, initial_gold);
                assert_eq!(record.m2.total_gold, initial_gold);
            }
        }
    }
}

#[test]
fn fractional_reserve_issues_fiduciary_claims() {
    let scenario = builtin_market_scenario(ScenarioName::FractionalReserve);
    let periods = scenario.periods;
    let initial_gold = scenario
        .agents
        .iter()
        .fold(Gold::ZERO, |total, agent| total.saturating_add(agent.gold));
    let mut society = Society::from_scenario(scenario);

    society.run(periods);

    assert!(society
        .m3_records
        .iter()
        .any(|record| record.demand_claims > Gold::ZERO));
    assert!(society
        .m3_records
        .iter()
        .any(|record| record.fiduciary > Gold::ZERO));
    assert!(society
        .m3_records
        .iter()
        .any(|record| record.bank_credit_issued > Gold::ZERO));
    assert!(society
        .m3_records
        .iter()
        .any(|record| record.bank_loan_trades > 0));
    assert!(society
        .m3_records
        .iter()
        .any(|record| record.m2.structure_length_ticks_x100 > 0));
    assert!(society.m3_records.iter().all(|record| {
        record.public_specie.saturating_add(record.bank_reserves) == initial_gold
            && record.tms == record.public_specie.saturating_add(record.demand_claims)
            && record.fiduciary <= record.demand_claims
    }));
}

#[test]
fn commodity_credit_neutral_has_no_fiduciary() {
    let scenario = builtin_market_scenario(ScenarioName::CommodityCreditNeutral);
    let periods = scenario.periods;
    let mut society = Society::from_scenario(scenario);

    society.run(periods);

    assert!(society
        .m3_records
        .iter()
        .all(|record| record.demand_claims == Gold::ZERO
            && record.fiduciary == Gold::ZERO
            && record.bank_credit_issued == Gold::ZERO
            && record.bank_loan_trades == 0));
}
