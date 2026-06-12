use std::env;
use std::fs;
use std::process;

use praxsim_core::emergence::{
    parse_emergence_axis, render_emergence, render_emergence_sweep, run_emergence_corpus,
    run_emergence_sweep, EmergenceFormat, EmergenceSweepAxis,
};
use praxsim_core::metrics::build_m4_records;
use praxsim_core::report::{
    render, render_bank_repayment_tape, render_bank_tape, render_barter_tape,
    render_debt_payment_tape, render_issuer_repayment_tape, render_labor_tape, render_loan_tape,
    render_m2, render_m3, render_m4, render_market, render_money_tape, render_payment_tape,
    render_redemption_tape, render_saleability_tape, render_sweep, render_tape, render_tax_tape,
    render_v2, render_wage_payment_tape, OutputFormat,
};
use praxsim_core::scenario::{
    builtin_market_scenario, builtin_scenario, scenario_infos, ScenarioKind, ScenarioName,
};
use praxsim_core::sim::World;
use praxsim_core::society::{run_m3_with_shadow, run_m3_with_shadow_without_metrics, Society};
use praxsim_core::sweep::{run_sweep as run_core_sweep, SweepAxis, SweepKey};
use praxsim_core::worldgen::{WorldEnvelope, WorldFamily};

fn main() {
    if let Err(message) = run_cli(env::args().skip(1).collect()) {
        eprintln!("error: {message}");
        process::exit(1);
    }
}

fn run_cli(args: Vec<String>) -> Result<(), String> {
    if args.is_empty() {
        print!("{}", help_text());
        return Ok(());
    }

    match args[0].as_str() {
        "help" => {
            if args.len() != 1 {
                return Err(format!("unknown flag '{}'", args[1]));
            }
            print!("{}", help_text());
            Ok(())
        }
        "scenarios" => {
            if args.len() != 1 {
                return Err(format!("unknown flag '{}'", args[1]));
            }
            print!("{}", scenarios_text());
            Ok(())
        }
        "run" => run_scenario(&args[1..]),
        "metrics" => run_metrics(&args[1..]),
        "sweep" => run_sweep(&args[1..]),
        "emergence" => run_emergence(&args[1..]),
        other => Err(format!("unknown command '{other}'")),
    }
}

fn run_metrics(args: &[String]) -> Result<(), String> {
    let Some(name) = args.first() else {
        return Err("missing scenario".to_string());
    };
    let scenario_name =
        ScenarioName::parse(name).ok_or_else(|| format!("unknown scenario '{name}'"))?;
    if scenario_name.kind() != ScenarioKind::MarketM3 {
        return Err("metrics is available for M3 scenarios in M4".to_string());
    }

    let mut format = OutputFormat::Table;
    let mut output_file = None;
    let mut periods = None;
    let mut seed = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-p" => {
                let value = take_value(args, i, "-p", false)?;
                periods = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| "invalid period count".to_string())?,
                );
                i += 2;
            }
            "-s" => {
                let value = take_value(args, i, "-s", false)?;
                seed = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| "invalid seed".to_string())?,
                );
                i += 2;
            }
            "-f" => {
                let value = take_value(args, i, "-f", false)?;
                format = match value.as_str() {
                    "table" => OutputFormat::Table,
                    "csv" => OutputFormat::Csv,
                    _ => return Err("invalid format".to_string()),
                };
                i += 2;
            }
            "-o" => {
                output_file = Some(take_value(args, i, "-o", true)?.clone());
                i += 2;
            }
            flag => return Err(format!("unknown flag '{flag}'")),
        }
    }

    let mut scenario = builtin_market_scenario(scenario_name);
    if let Some(periods) = periods {
        scenario.periods = periods;
    }
    if let Some(seed) = seed {
        scenario.seed = seed;
    }
    let society = run_m3_with_shadow(scenario);
    let records = build_m4_records(&society)?;
    let rendered = render_m4(&records, format);

    if let Some(path) = output_file {
        fs::write(path, rendered).map_err(|err| err.to_string())?;
    } else {
        print!("{rendered}");
    }

    Ok(())
}

fn run_sweep(args: &[String]) -> Result<(), String> {
    let Some(name) = args.first() else {
        return Err("missing scenario".to_string());
    };
    let scenario_name =
        ScenarioName::parse(name).ok_or_else(|| format!("unknown scenario '{name}'"))?;
    if scenario_name.kind() != ScenarioKind::MarketM3 {
        return Err("sweep is available for M3 scenarios in M4".to_string());
    }

    let mut axes = Vec::new();
    let mut format = OutputFormat::Table;
    let mut output_file = None;
    let mut periods = None;
    let mut seed = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--vary" => {
                let value = take_value(args, i, "--vary", false)?;
                axes.push(parse_sweep_axis(value)?);
                i += 2;
            }
            "-p" => {
                let value = take_value(args, i, "-p", false)?;
                periods = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| "invalid period count".to_string())?,
                );
                i += 2;
            }
            "-s" => {
                let value = take_value(args, i, "-s", false)?;
                seed = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| "invalid seed".to_string())?,
                );
                i += 2;
            }
            "-f" => {
                let value = take_value(args, i, "-f", false)?;
                format = match value.as_str() {
                    "table" => OutputFormat::Table,
                    "csv" => OutputFormat::Csv,
                    _ => return Err("invalid format".to_string()),
                };
                i += 2;
            }
            "-o" => {
                output_file = Some(take_value(args, i, "-o", true)?.clone());
                i += 2;
            }
            flag => return Err(format!("unknown flag '{flag}'")),
        }
    }

    if axes.is_empty() {
        return Err("missing --vary".to_string());
    }

    let mut scenario = builtin_market_scenario(scenario_name);
    if let Some(periods) = periods {
        scenario.periods = periods;
    }
    if let Some(seed) = seed {
        scenario.seed = seed;
    }
    let records = run_core_sweep(scenario, &axes)?;
    let rendered = render_sweep(&records, format);

    if let Some(path) = output_file {
        fs::write(path, rendered).map_err(|err| err.to_string())?;
    } else {
        print!("{rendered}");
    }

    Ok(())
}

fn run_emergence(args: &[String]) -> Result<(), String> {
    let mut worlds = 200u32;
    let mut seed = 18u64;
    let mut family = None;
    let mut format = EmergenceFormat::Table;
    let mut output_file = None;
    let mut axes: Vec<EmergenceSweepAxis> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--vary" => {
                let value = take_value(args, i, "--vary", false)?;
                axes.push(parse_emergence_axis(value)?);
                i += 2;
            }
            "--worlds" => {
                let value = take_value(args, i, "--worlds", false)?;
                worlds = value
                    .parse::<u32>()
                    .map_err(|_| "invalid world count".to_string())?;
                if worlds == 0 {
                    return Err("world count must be positive".to_string());
                }
                i += 2;
            }
            "-s" => {
                let value = take_value(args, i, "-s", false)?;
                seed = value
                    .parse::<u64>()
                    .map_err(|_| "invalid seed".to_string())?;
                i += 2;
            }
            "--family" => {
                let value = take_value(args, i, "--family", false)?;
                family = Some(
                    WorldFamily::parse(value).ok_or_else(|| format!("unknown family '{value}'"))?,
                );
                i += 2;
            }
            "-f" => {
                let value = take_value(args, i, "-f", false)?;
                format = match value.as_str() {
                    "table" => EmergenceFormat::Table,
                    "csv" => EmergenceFormat::Csv,
                    _ => return Err("invalid format".to_string()),
                };
                i += 2;
            }
            "-o" => {
                output_file = Some(take_value(args, i, "-o", true)?.clone());
                i += 2;
            }
            flag => return Err(format!("unknown flag '{flag}'")),
        }
    }

    let envelope = WorldEnvelope::default();
    let rendered = if axes.is_empty() {
        // No-vary mode: the M18 instrument, byte-for-byte unchanged.
        let (outcomes, summary) = run_emergence_corpus(
            seed,
            worlds,
            family.unwrap_or(WorldFamily::Random),
            &envelope,
        );
        render_emergence(&outcomes, &summary, format)
    } else {
        // --vary STUDY mode: combo rows only. The random corpus and its automatic
        // degenerate control are driven internally; --family does not apply.
        if family.is_some() {
            return Err("--family cannot be combined with --vary".to_string());
        }
        let rows = run_emergence_sweep(seed, worlds, &envelope, &axes)?;
        render_emergence_sweep(&axes, &rows, format)
    };

    if let Some(path) = output_file {
        fs::write(path, rendered).map_err(|err| err.to_string())?;
    } else {
        print!("{rendered}");
    }

    Ok(())
}

fn run_scenario(args: &[String]) -> Result<(), String> {
    let Some(name) = args.first() else {
        return Err("missing scenario".to_string());
    };
    let scenario_name =
        ScenarioName::parse(name).ok_or_else(|| format!("unknown scenario '{name}'"))?;
    let mut format = OutputFormat::Table;
    let mut output_file = None;
    let mut tape = false;
    let mut loan_tape = false;
    let mut labor_tape = false;
    let mut spot_tape = false;
    let mut money_tape = false;
    let mut bank_tape = false;
    let mut redemption_tape = false;
    let mut payment_tape = false;
    let mut wage_payment_tape = false;
    let mut debt_payment_tape = false;
    let mut bank_repayment_tape = false;
    let mut issuer_repayment_tape = false;
    let mut tax_tape = false;
    let mut barter_tape = false;
    let mut saleability_tape = false;
    let mut periods = None;
    let mut seed = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-p" => {
                let value = take_value(args, i, "-p", false)?;
                periods = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| "invalid period count".to_string())?,
                );
                i += 2;
            }
            "-s" => {
                let value = take_value(args, i, "-s", false)?;
                seed = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| "invalid seed".to_string())?,
                );
                i += 2;
            }
            "-f" => {
                let value = take_value(args, i, "-f", false)?;
                format = match value.as_str() {
                    "table" => OutputFormat::Table,
                    "csv" => OutputFormat::Csv,
                    _ => return Err("invalid format".to_string()),
                };
                i += 2;
            }
            "-o" => {
                output_file = Some(take_value(args, i, "-o", true)?.clone());
                i += 2;
            }
            "--tape" => {
                tape = true;
                i += 1;
            }
            "--loan-tape" => {
                loan_tape = true;
                i += 1;
            }
            "--labor-tape" => {
                labor_tape = true;
                i += 1;
            }
            "--spot-tape" => {
                spot_tape = true;
                i += 1;
            }
            "--money-tape" => {
                money_tape = true;
                i += 1;
            }
            "--bank-tape" => {
                bank_tape = true;
                i += 1;
            }
            "--redemption-tape" => {
                redemption_tape = true;
                i += 1;
            }
            "--payment-tape" => {
                payment_tape = true;
                i += 1;
            }
            "--wage-payment-tape" => {
                wage_payment_tape = true;
                i += 1;
            }
            "--debt-payment-tape" => {
                debt_payment_tape = true;
                i += 1;
            }
            "--bank-repayment-tape" => {
                bank_repayment_tape = true;
                i += 1;
            }
            "--issuer-repayment-tape" => {
                issuer_repayment_tape = true;
                i += 1;
            }
            "--tax-tape" => {
                tax_tape = true;
                i += 1;
            }
            "--barter-tape" => {
                barter_tape = true;
                i += 1;
            }
            "--saleability-tape" => {
                saleability_tape = true;
                i += 1;
            }
            flag => return Err(format!("unknown flag '{flag}'")),
        }
    }
    let all_tape_flags = [
        tape,
        loan_tape,
        labor_tape,
        spot_tape,
        money_tape,
        bank_tape,
        redemption_tape,
        payment_tape,
        wage_payment_tape,
        debt_payment_tape,
        bank_repayment_tape,
        issuer_repayment_tape,
        tax_tape,
        barter_tape,
        saleability_tape,
    ]
    .into_iter()
    .filter(|enabled| *enabled)
    .count();
    if all_tape_flags > 1 {
        return Err("only one tape may be selected".to_string());
    }
    let scenario_kind = scenario_name.kind();
    if (barter_tape || saleability_tape) && scenario_kind != ScenarioKind::MarketV2 {
        return Err("V2 tapes are only available for V2 scenarios".to_string());
    }
    if (money_tape
        || bank_tape
        || redemption_tape
        || payment_tape
        || wage_payment_tape
        || debt_payment_tape
        || bank_repayment_tape
        || issuer_repayment_tape
        || tax_tape)
        && scenario_kind == ScenarioKind::MarketV2
    {
        return Err("M3 audit tapes are not available for V2 scenarios".to_string());
    }
    if (money_tape
        || bank_tape
        || redemption_tape
        || payment_tape
        || wage_payment_tape
        || debt_payment_tape
        || bank_repayment_tape
        || issuer_repayment_tape
        || tax_tape)
        && scenario_kind != ScenarioKind::MarketM3
    {
        return Err("M3 audit tapes are only available for M3 scenarios".to_string());
    }

    let rendered = match scenario_kind {
        ScenarioKind::AutarkyM0 => {
            if tape {
                return Err("--tape is only available for M1 market scenarios".to_string());
            }
            if loan_tape || labor_tape || spot_tape {
                return Err("M2 tapes are only available for M2 market scenarios".to_string());
            }
            let mut scenario = builtin_scenario(scenario_name);
            if let Some(periods) = periods {
                scenario.periods = periods;
            }
            if let Some(seed) = seed {
                scenario.seed = seed;
            }
            let periods = scenario.periods;
            let mut world = World::from_scenario(scenario);
            world.run(periods);
            render(&world.records, format)
        }
        ScenarioKind::MarketM1 => {
            if loan_tape || labor_tape || spot_tape {
                return Err("M2 tapes are only available for M2 market scenarios".to_string());
            }
            let mut scenario = builtin_market_scenario(scenario_name);
            if let Some(periods) = periods {
                scenario.periods = periods;
            }
            if let Some(seed) = seed {
                scenario.seed = seed;
            }
            let periods = scenario.periods;
            let mut society =
                Society::try_from_scenario(scenario).map_err(|err| err.to_string())?;
            society.run(periods);
            if tape {
                render_tape(&society.trades)
            } else {
                render_market(&society.records, format)
            }
        }
        ScenarioKind::MarketM2 => {
            if tape {
                return Err("--tape is only available for M1 market scenarios".to_string());
            }
            let mut scenario = builtin_market_scenario(scenario_name);
            if let Some(periods) = periods {
                scenario.periods = periods;
            }
            if let Some(seed) = seed {
                scenario.seed = seed;
            }
            let periods = scenario.periods;
            let mut society =
                Society::try_from_scenario(scenario).map_err(|err| err.to_string())?;
            society.run(periods);
            if loan_tape {
                render_loan_tape(&society.loan_trades)
            } else if labor_tape {
                render_labor_tape(&society.labor_trades)
            } else if spot_tape {
                render_tape(&society.trades)
            } else {
                render_m2(&society.m2_records, format)
            }
        }
        ScenarioKind::MarketM3 => {
            if tape {
                return Err("--tape is only available for M1 market scenarios".to_string());
            }
            let mut scenario = builtin_market_scenario(scenario_name);
            if let Some(periods) = periods {
                scenario.periods = periods;
            }
            if let Some(seed) = seed {
                scenario.seed = seed;
            }
            if money_tape
                || bank_tape
                || redemption_tape
                || payment_tape
                || wage_payment_tape
                || debt_payment_tape
                || bank_repayment_tape
                || issuer_repayment_tape
                || tax_tape
            {
                let periods = scenario.periods;
                let mut society =
                    Society::try_from_scenario(scenario).map_err(|err| err.to_string())?;
                if money_tape {
                    society.enable_money_audit();
                }
                if bank_tape {
                    society.enable_bank_audit();
                }
                society.run(periods);
                if money_tape {
                    render_money_tape(&society.money_audit)
                } else if bank_tape {
                    render_bank_tape(&society.bank_audit)
                } else if redemption_tape {
                    render_redemption_tape(&society.redemption_audit)
                } else if payment_tape {
                    render_payment_tape(&society.payment_audit)
                } else if wage_payment_tape {
                    render_wage_payment_tape(&society.wage_payment_audit)
                } else if debt_payment_tape {
                    render_debt_payment_tape(&society.debt_payment_audit)
                } else if bank_repayment_tape {
                    render_bank_repayment_tape(&society.bank_repayment_audit)
                } else if issuer_repayment_tape {
                    render_issuer_repayment_tape(&society.issuer_repayment_audit)
                } else if tax_tape {
                    render_tax_tape(&society.tax_audit)
                } else {
                    unreachable!("M3 tape branch requires a selected tape")
                }
            } else if loan_tape {
                let society = run_m3_with_shadow_without_metrics(scenario);
                render_loan_tape(&society.loan_trades)
            } else if labor_tape {
                let society = run_m3_with_shadow_without_metrics(scenario);
                render_labor_tape(&society.labor_trades)
            } else if spot_tape {
                let society = run_m3_with_shadow_without_metrics(scenario);
                render_tape(&society.trades)
            } else {
                let society = run_m3_with_shadow_without_metrics(scenario);
                render_m3(&society.m3_records, format)
            }
        }
        ScenarioKind::MarketV2 => {
            if tape {
                return Err("--tape is only available for M1 market scenarios".to_string());
            }
            if loan_tape || labor_tape {
                return Err("M2 tapes are only available for M2 market scenarios".to_string());
            }
            let mut scenario = builtin_market_scenario(scenario_name);
            if let Some(periods) = periods {
                scenario.periods = periods;
            }
            if let Some(seed) = seed {
                scenario.seed = seed;
            }
            let periods = scenario.periods;
            let mut society =
                Society::try_from_scenario(scenario).map_err(|err| err.to_string())?;
            society.run(periods);
            if barter_tape {
                render_barter_tape(&society.barter_trades)
            } else if saleability_tape {
                render_saleability_tape(&society.saleability_snapshots)
            } else if spot_tape {
                render_tape(&society.trades)
            } else {
                render_v2(&society.v2_records, format)
            }
        }
    };

    if let Some(path) = output_file {
        fs::write(path, rendered).map_err(|err| err.to_string())?;
    } else {
        print!("{rendered}");
    }

    Ok(())
}

fn take_value<'a>(
    args: &'a [String],
    index: usize,
    flag: &str,
    allow_leading_hyphen: bool,
) -> Result<&'a String, String> {
    let value = args
        .get(index + 1)
        .ok_or_else(|| format!("missing value for {flag}"))?;
    if !allow_leading_hyphen && value.starts_with('-') {
        return Err(format!("missing value for {flag}"));
    }
    Ok(value)
}

fn parse_sweep_axis(value: &str) -> Result<SweepAxis, String> {
    let (key, raw_values) = value
        .split_once('=')
        .ok_or_else(|| "invalid --vary".to_string())?;
    let key = SweepKey::parse(key).ok_or_else(|| format!("unknown sweep key '{key}'"))?;
    if raw_values.is_empty() {
        return Err("empty sweep value list".to_string());
    }

    let mut values = Vec::new();
    for raw in raw_values.split(',') {
        if raw.is_empty() {
            return Err("empty sweep value list".to_string());
        }
        if raw.starts_with('-') {
            return Err("sweep values must be unsigned integers".to_string());
        }
        values.push(
            raw.parse::<u64>()
                .map_err(|_| "invalid sweep value".to_string())?,
        );
    }
    Ok(SweepAxis { key, values })
}

fn help_text() -> String {
    [
        "prax commands:",
        "  prax help",
        "  prax scenarios",
        "  prax run <scenario> [-p PERIODS] [-s SEED] [-f table|csv] [--tape] [--loan-tape] [--labor-tape] [--spot-tape] [--money-tape] [--bank-tape] [--redemption-tape] [--payment-tape] [--wage-payment-tape] [--debt-payment-tape] [--bank-repayment-tape] [--issuer-repayment-tape] [--tax-tape] [--barter-tape] [--saleability-tape] [-o FILE]",
        "  prax metrics <scenario> [-p PERIODS] [-s SEED] [-f table|csv] [-o FILE]",
        "  prax sweep <scenario> --vary KEY=VALUES [--vary KEY=VALUES ...] [-p PERIODS] [-s SEED] [-f table|csv] [-o FILE]",
        "  prax emergence [--worlds N] [-s SEED] [--family random|degenerate] [-f table|csv] [-o FILE]",
        "  prax emergence --vary KEY=VALUES [--vary KEY=VALUES ...] [--worlds N] [-s SEED] [-f table|csv] [-o FILE]",
        "  sweep keys: issuer-credit-per-tick, bank-credit-per-tick, reserve-ratio-bps, fiscal-print",
        "  emergence --vary keys: promotion-threshold-bps, lead-margin-bps, min-counterpart-goods, stability-ticks, indirect-min-share-bps, min-total-acceptances-floor, min-acceptor-share-bps, future-want-share-bps, demand-breadth-skew-bps, periods",
        "  emergence default: demand-breadth-skew-bps=7500 (M20 envelope); --vary demand-breadth-skew-bps=0 reproduces the M18 symmetric baseline",
        "  note: built-ins do not draw random numbers; -s is accepted for seed plumbing.",
        "",
        "examples:",
        "  prax run crusoe-survival",
        "  prax run crusoe-capital -f table",
        "  prax run crusoe-abandon -f csv",
        "  prax run market-price-discovery --tape",
        "  prax run menger-salt-money --barter-tape",
        "  prax run menger-salt-money --saleability-tape",
        "  prax run menger-salt-money --spot-tape",
        "  prax run menger-gold-money -f table",
        "  prax run menger-gold-money --saleability-tape",
        "  prax run menger-gold-money --spot-tape",
        "  prax run emerged-gold-sound-control -f table",
        "  prax run emerged-gold-fiat-displacement -f table",
        "  prax run emerged-gold-fiat-displacement --money-tape",
        "  prax run emerged-gold-fiat-displacement --spot-tape",
        "  prax run emerged-gold-fiat-refusal-control --payment-tape",
        "  prax run emerged-gold-fiat-legal-tender --payment-tape",
        "  prax run emerged-gold-fiat-legal-tender --money-tape",
        "  prax run emerged-gold-fiat-debt-refusal-control --debt-payment-tape",
        "  prax run emerged-gold-fiat-debt-legal-tender --debt-payment-tape",
        "  prax run emerged-gold-bank-claim-debt-refusal-control --debt-payment-tape",
        "  prax run emerged-gold-bank-claim-debt-legal-tender --debt-payment-tape",
        "  prax run emerged-gold-bank-claim-spot-refusal-control --payment-tape",
        "  prax run emerged-gold-bank-claim-spot-legal-tender --payment-tape",
        "  prax run emerged-gold-bank-loan-repayment-refusal-control --bank-repayment-tape",
        "  prax run emerged-gold-bank-loan-repayment-claim-tender --bank-repayment-tape",
        "  prax run emerged-gold-issuer-repayment-fiat-refusal-control --issuer-repayment-tape",
        "  prax run emerged-gold-issuer-repayment-fiat-tender --issuer-repayment-tape",
        "  prax run emerged-gold-fiat-wage-refusal-control --wage-payment-tape",
        "  prax run emerged-gold-fiat-wage-legal-tender --wage-payment-tape",
        "  prax run emerged-gold-tax-specie-control --tax-tape",
        "  prax run emerged-gold-tax-fiat-unpayable-defaults --tax-tape",
        "  prax run emerged-gold-tax-drives-fiat-labor --tax-tape",
        "  prax run emerged-gold-tax-drives-fiat-labor --labor-tape",
        "  prax run emerged-gold-no-tax-idle-control --labor-tape",
        "  prax run emerged-gold-fractional-reserve --bank-tape",
        "  prax run emerged-gold-fiat-credit-expansion --money-tape",
        "  prax run sound-money-100pct --loan-tape",
        "  prax run fiat-credit-expansion --money-tape",
        "  prax run fractional-reserve --bank-tape",
        "  prax metrics emerged-gold-fiat-displacement -f table",
        "  prax metrics emerged-gold-fractional-reserve -f table",
        "  prax metrics emerged-gold-fiat-credit-expansion -f table",
        "  prax run emerged-gold-reserve-leash-control --bank-tape",
        "  prax run emerged-gold-suspension-of-convertibility --bank-tape",
        "  prax run emerged-gold-redemption-run --redemption-tape",
        "  prax run emerged-gold-suspended-redemption --redemption-tape",
        "  prax metrics emerged-gold-suspension-of-convertibility -f table",
        "  prax metrics fiat-credit-expansion -f table",
        "  prax sweep emerged-gold-fractional-reserve --vary bank-credit-per-tick=0,1,2 -f csv",
        "  prax sweep emerged-gold-suspension-of-convertibility --vary bank-credit-per-tick=0,1,3 -f csv",
        "  prax sweep emerged-gold-fiat-credit-expansion --vary issuer-credit-per-tick=0,1,2,3 -f csv",
        "  prax sweep fiat-credit-expansion --vary issuer-credit-per-tick=0,1,2,3 -f csv",
        "  prax emergence --worlds 200 -s 18 -f table",
        "  prax emergence --worlds 50 --family degenerate -f table",
        "  prax emergence --worlds 200 -s 18 -f csv -o emergence-baseline.csv",
        "  prax emergence --vary demand-breadth-skew-bps=0,2500,5000,7500 -f csv",
        "  prax emergence --vary promotion-threshold-bps=1500,2500,3500,4500 --vary lead-margin-bps=500,1000,1500 -f csv",
        "",
    ]
    .join("\n")
}

fn scenarios_text() -> String {
    let mut out = String::new();
    for info in scenario_infos() {
        out.push_str(info.name);
        out.push_str(" - ");
        out.push_str(info.description);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{help_text, run_cli, scenarios_text, take_value};
    use praxsim_core::report::M3_CSV_HEADER;
    use std::fs;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn run_to_temp(values: &[&str], label: &str) -> String {
        let path =
            std::env::temp_dir().join(format!("praxsim-cli-{}-{label}.csv", std::process::id()));
        let path_string = path.to_string_lossy().into_owned();
        let mut command = args(values);
        command.push("-o".to_string());
        command.push(path_string);

        run_cli(command).unwrap();

        let output = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_file(&path);
        output
    }

    fn assert_agent7_or8_money_row(output: &str, agent: &str) {
        let prefix = format!("0,{agent},");
        let row = output
            .lines()
            .find(|line| line.starts_with(&prefix))
            .unwrap_or_else(|| panic!("missing tick 0 money row for agent {agent}"));
        let fields = row.split(',').collect::<Vec<_>>();
        assert_eq!(fields[2], "4");
        assert!(fields[3].parse::<u64>().expect("fiat field parses") < 4);
    }

    fn header_index(headers: &[&str], name: &str) -> usize {
        headers
            .iter()
            .position(|header| *header == name)
            .unwrap_or_else(|| panic!("missing header {name}"))
    }

    fn sum_csv_column(lines: &[&str], column: usize) -> u64 {
        lines.iter().skip(1).fold(0u64, |sum, line| {
            let value = line
                .split(',')
                .nth(column)
                .unwrap_or("0")
                .parse::<u64>()
                .unwrap();
            sum.saturating_add(value)
        })
    }

    #[test]
    fn run_writes_csv_file() {
        let path = std::env::temp_dir().join(format!(
            "praxsim-cli-{}-run-writes-csv-file.csv",
            std::process::id()
        ));
        let path_string = path.to_string_lossy().into_owned();

        run_cli(args(&[
            "run",
            "crusoe-abandon",
            "-p",
            "1",
            "-f",
            "csv",
            "-o",
            &path_string,
        ]))
        .unwrap();

        let output = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_file(&path);
        let mut lines = output.lines();
        assert_eq!(
            lines.next(),
            Some("tick,food,wood,nets,labor_used,leisure_taken,food_consumed,hunger_deficit,active_projects,completed_projects,abandoned_projects,capital_labor_consumed,capital_goods_consumed,gather_actions,cut_wood_actions,fish_actions,project_actions")
        );
        assert!(lines.next().is_some());
        assert_eq!(lines.next(), None);
    }

    #[test]
    fn sound_money_table_keeps_m2_view() {
        let path = std::env::temp_dir().join(format!(
            "praxsim-cli-{}-sound-money-m2-view.csv",
            std::process::id()
        ));
        let path_string = path.to_string_lossy().into_owned();

        run_cli(args(&[
            "run",
            "sound-money-100pct",
            "-p",
            "1",
            "-f",
            "csv",
            "-o",
            &path_string,
        ]))
        .unwrap();

        let output = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_file(&path);
        let header = output.lines().next().unwrap_or_default();
        assert!(header.contains("natural_rate_proxy_bps"));
        assert!(!header.contains("public_specie"));
        assert!(!header.contains("shadow_rate_gap_bps"));
    }

    #[test]
    fn run_rejects_unknown_scenario() {
        assert_eq!(
            run_cli(args(&["run", "unknown"])),
            Err("unknown scenario 'unknown'".to_string())
        );
    }

    #[test]
    fn run_rejects_unknown_flag() {
        assert_eq!(
            run_cli(args(&["run", "crusoe-survival", "-x"])),
            Err("unknown flag '-x'".to_string())
        );
    }

    #[test]
    fn run_rejects_missing_flag_value() {
        assert_eq!(
            run_cli(args(&["run", "crusoe-survival", "-p"])),
            Err("missing value for -p".to_string())
        );
    }

    #[test]
    fn run_rejects_invalid_format() {
        assert_eq!(
            run_cli(args(&["run", "crusoe-survival", "-f", "json"])),
            Err("invalid format".to_string())
        );
    }

    #[test]
    fn output_file_value_may_begin_with_hyphen() {
        let values = args(&["-o", "-name.csv"]);

        assert_eq!(
            take_value(&values, 0, "-o", true).map(String::as_str),
            Ok("-name.csv")
        );
    }

    #[test]
    fn run_rejects_multiple_m2_tapes() {
        assert_eq!(
            run_cli(args(&[
                "run",
                "sound-money-100pct",
                "--loan-tape",
                "--labor-tape",
            ])),
            Err("only one tape may be selected".to_string())
        );
    }

    #[test]
    fn help_lists_sweep_keys() {
        let help = help_text();

        assert!(help.contains("issuer-credit-per-tick"));
        assert!(help.contains("bank-credit-per-tick"));
        assert!(help.contains("reserve-ratio-bps"));
        assert!(help.contains("fiscal-print"));
    }

    #[test]
    fn cli_lists_menger_salt_money() {
        let scenarios = scenarios_text();

        assert!(scenarios.contains("menger-salt-money"));
        assert!(scenarios.contains("salt becomes commodity money"));
    }

    #[test]
    fn cli_lists_menger_gold_money() {
        let help = help_text();
        let scenarios = scenarios_text();

        assert!(help.contains("menger-gold-money"));
        assert!(scenarios.contains("menger-gold-money"));
        assert!(scenarios.contains("physical gold emerges as commodity money"));
    }

    #[test]
    fn cli_lists_emerged_gold_m7_scenarios() {
        let help = help_text();
        let scenarios = scenarios_text();

        assert!(help.contains("emerged-gold-sound-control"));
        assert!(help.contains("emerged-gold-fiat-displacement"));
        assert!(scenarios.contains("emerged-gold-sound-control"));
        assert!(scenarios.contains("M3 sound-gold ledger bridge"));
        assert!(scenarios.contains("emerged-gold-fiat-displacement"));
        assert!(scenarios.contains("tick-0 fiat fiscal issue"));
    }

    #[test]
    fn cli_lists_emerged_gold_m11_scenarios() {
        let help = help_text();
        let scenarios = scenarios_text();

        assert!(help.contains("emerged-gold-fiat-refusal-control"));
        assert!(help.contains("emerged-gold-fiat-legal-tender"));
        assert!(scenarios.contains("emerged-gold-fiat-refusal-control"));
        assert!(scenarios.contains("specie-only spot acceptance"));
        assert!(scenarios.contains("emerged-gold-fiat-legal-tender"));
        assert!(scenarios.contains("fiat legal-tender spot acceptance"));
    }

    #[test]
    fn cli_lists_emerged_gold_m12_scenarios() {
        let help = help_text();
        let scenarios = scenarios_text();

        assert!(help.contains("emerged-gold-fiat-debt-refusal-control"));
        assert!(help.contains("emerged-gold-fiat-debt-legal-tender"));
        assert!(help.contains("--debt-payment-tape"));
        assert!(scenarios.contains("emerged-gold-fiat-debt-refusal-control"));
        assert!(scenarios.contains("specie-only discharge"));
        assert!(scenarios.contains("emerged-gold-fiat-debt-legal-tender"));
        assert!(scenarios.contains("fiat-and-specie legal-tender discharge"));
    }

    #[test]
    fn cli_lists_emerged_gold_m13_scenarios() {
        let help = help_text();
        let scenarios = scenarios_text();

        assert!(help.contains("emerged-gold-bank-claim-debt-refusal-control"));
        assert!(help.contains("emerged-gold-bank-claim-debt-legal-tender"));
        assert!(help.contains("--debt-payment-tape"));
        assert!(scenarios.contains("emerged-gold-bank-claim-debt-refusal-control"));
        assert!(scenarios.contains("bank claim refused for commodity-debt discharge"));
        assert!(scenarios.contains("emerged-gold-bank-claim-debt-legal-tender"));
        assert!(scenarios.contains("bank claim discharges commodity debt at par"));
    }

    #[test]
    fn cli_lists_emerged_gold_m14_scenarios() {
        let help = help_text();
        let scenarios = scenarios_text();

        assert!(help.contains("emerged-gold-bank-claim-spot-refusal-control"));
        assert!(help.contains("emerged-gold-bank-claim-spot-legal-tender"));
        assert!(help.contains("--payment-tape"));
        assert!(scenarios.contains("emerged-gold-bank-claim-spot-refusal-control"));
        assert!(scenarios.contains("bank claim refused for spot purchase"));
        assert!(scenarios.contains("emerged-gold-bank-claim-spot-legal-tender"));
        assert!(scenarios.contains("bank claim buys a spot good at par"));
    }

    #[test]
    fn cli_lists_emerged_gold_m15_scenarios() {
        let help = help_text();
        let scenarios = scenarios_text();

        assert!(help.contains("emerged-gold-bank-loan-repayment-refusal-control"));
        assert!(help.contains("emerged-gold-bank-loan-repayment-claim-tender"));
        assert!(help.contains("--bank-repayment-tape"));
        assert!(scenarios.contains("emerged-gold-bank-loan-repayment-refusal-control"));
        assert!(scenarios.contains("bank loan repayment refuses the unredeemable claim"));
        assert!(scenarios.contains("emerged-gold-bank-loan-repayment-claim-tender"));
        assert!(scenarios.contains("accepts its own claim in loan repayment"));
    }

    #[test]
    fn cli_emerged_gold_m15_bank_repayment_tapes_work() {
        let refusal = run_to_temp(
            &[
                "run",
                "emerged-gold-bank-loan-repayment-refusal-control",
                "--bank-repayment-tape",
            ],
            "emerged-gold-bank-loan-repayment-refusal",
        );
        let refusal_lines = refusal.lines().collect::<Vec<_>>();
        assert_eq!(
            refusal_lines.first().copied(),
            Some("tick,debt,borrower,bank,owed,paid,remaining,public_fiat,demand_claims,public_specie,credit_retired,tender,state")
        );
        assert!(refusal_lines.contains(&"4,4,124,1,1,0,1,0,0,0,0,specie-only,defaulted"));

        let claim = run_to_temp(
            &[
                "run",
                "emerged-gold-bank-loan-repayment-claim-tender",
                "--bank-repayment-tape",
            ],
            "emerged-gold-bank-loan-repayment-claim",
        );
        let claim_lines = claim.lines().collect::<Vec<_>>();
        assert_eq!(
            claim_lines.first().copied(),
            Some("tick,debt,borrower,bank,owed,paid,remaining,public_fiat,demand_claims,public_specie,credit_retired,tender,state")
        );
        assert!(claim_lines.contains(&"4,4,124,1,1,1,0,0,1,0,1,bank-claims-and-specie,settled"));
    }

    #[test]
    fn cli_lists_emerged_gold_m16_scenarios() {
        let help = help_text();
        let scenarios = scenarios_text();

        assert!(help.contains("emerged-gold-issuer-repayment-fiat-refusal-control"));
        assert!(help.contains("emerged-gold-issuer-repayment-fiat-tender"));
        assert!(help.contains("--issuer-repayment-tape"));
        assert!(scenarios.contains("emerged-gold-issuer-repayment-fiat-refusal-control"));
        assert!(scenarios.contains("issuer refuses fiat repayment"));
        assert!(scenarios.contains("emerged-gold-issuer-repayment-fiat-tender"));
        assert!(scenarios.contains("accepts returned fiat, retiring credit"));
    }

    #[test]
    fn cli_emerged_gold_m16_issuer_repayment_tapes_work() {
        let refusal = run_to_temp(
            &[
                "run",
                "emerged-gold-issuer-repayment-fiat-refusal-control",
                "--issuer-repayment-tape",
            ],
            "emerged-gold-issuer-repayment-refusal",
        );
        let refusal_lines = refusal.lines().collect::<Vec<_>>();
        assert_eq!(
            refusal_lines.first().copied(),
            Some("tick,debt,borrower,issuer,owed,paid,remaining,public_fiat,public_specie,credit_retired,tender,state")
        );
        assert!(refusal_lines.contains(&"13,10,212,1,1,0,1,0,0,0,fiat-refused,defaulted"));

        let tender = run_to_temp(
            &[
                "run",
                "emerged-gold-issuer-repayment-fiat-tender",
                "--issuer-repayment-tape",
            ],
            "emerged-gold-issuer-repayment-tender",
        );
        let tender_lines = tender.lines().collect::<Vec<_>>();
        assert_eq!(
            tender_lines.first().copied(),
            Some("tick,debt,borrower,issuer,owed,paid,remaining,public_fiat,public_specie,credit_retired,tender,state")
        );
        assert!(tender_lines.contains(&"13,10,212,1,1,1,0,1,0,1,fiat-only,settled"));
    }

    #[test]
    fn cli_lists_emerged_gold_m21_scenarios() {
        let help = help_text();
        let scenarios = scenarios_text();

        assert!(help.contains("emerged-gold-tax-specie-control"));
        assert!(help.contains("emerged-gold-tax-fiat-unpayable-defaults"));
        assert!(help.contains("emerged-gold-tax-drives-fiat-labor"));
        assert!(help.contains("emerged-gold-no-tax-idle-control"));
        assert!(help.contains("--tax-tape"));
        assert!(scenarios.contains("emerged-gold-tax-specie-control"));
        assert!(scenarios.contains("specie-only tax settles into the issuer vault"));
        assert!(scenarios.contains("emerged-gold-no-tax-idle-control"));
        assert!(scenarios.contains("falsification twin"));
    }

    #[test]
    fn cli_emerged_gold_m21_tax_tapes_work() {
        let specie = run_to_temp(
            &["run", "emerged-gold-tax-specie-control", "--tax-tape"],
            "emerged-gold-tax-specie",
        );
        let specie_lines = specie.lines().collect::<Vec<_>>();
        assert_eq!(
            specie_lines.first().copied(),
            Some(
                "tick,debt,agent,issuer,owed,paid,remaining,paid_fiat,paid_specie,receivability,state"
            )
        );
        assert!(specie_lines.contains(&"2,1,50,1,2,2,0,0,2,specie-only,settled"));

        let labor = run_to_temp(
            &["run", "emerged-gold-tax-drives-fiat-labor", "--tax-tape"],
            "emerged-gold-tax-labor",
        );
        let labor_lines = labor.lines().collect::<Vec<_>>();
        assert!(labor_lines.contains(&"5,1,61,1,2,2,0,2,0,fiat-only,settled"));
    }

    #[test]
    fn tax_tape_is_mutually_exclusive_with_every_other_tape() {
        for flag in [
            "--tape",
            "--loan-tape",
            "--labor-tape",
            "--spot-tape",
            "--money-tape",
            "--bank-tape",
            "--redemption-tape",
            "--payment-tape",
            "--wage-payment-tape",
            "--debt-payment-tape",
            "--bank-repayment-tape",
            "--issuer-repayment-tape",
            "--barter-tape",
            "--saleability-tape",
        ] {
            assert_eq!(
                run_cli(args(&[
                    "run",
                    "emerged-gold-tax-specie-control",
                    "--tax-tape",
                    flag,
                ])),
                Err("only one tape may be selected".to_string()),
                "{flag}"
            );
        }
    }

    #[test]
    fn cli_rejects_tax_tape_for_non_m3() {
        assert_eq!(
            run_cli(args(&["run", "crusoe-survival", "--tax-tape"])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "market-price-discovery", "--tax-tape"])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "sound-money-100pct", "--tax-tape"])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "menger-salt-money", "--tax-tape"])),
            Err("M3 audit tapes are not available for V2 scenarios".to_string())
        );
    }

    #[test]
    fn cli_lists_emerged_gold_m17_scenarios() {
        let help = help_text();
        let scenarios = scenarios_text();

        assert!(help.contains("emerged-gold-fiat-wage-refusal-control"));
        assert!(help.contains("emerged-gold-fiat-wage-legal-tender"));
        assert!(help.contains("--wage-payment-tape"));
        assert!(scenarios.contains("emerged-gold-fiat-wage-refusal-control"));
        assert!(scenarios.contains("specie-only labor-wage tender"));
        assert!(scenarios.contains("emerged-gold-fiat-wage-legal-tender"));
        assert!(scenarios.contains("fiat-and-specie labor-wage tender"));
    }

    #[test]
    fn cli_emerged_gold_m17_wage_payment_tapes_work() {
        let refusal = run_to_temp(
            &[
                "run",
                "emerged-gold-fiat-wage-refusal-control",
                "--wage-payment-tape",
            ],
            "emerged-gold-fiat-wage-refusal",
        );
        let refusal_lines = refusal.lines().collect::<Vec<_>>();
        assert_eq!(
            refusal_lines.first().copied(),
            Some("tick,project,employer,worker,wage,qty,amount,public_fiat,demand_claims,public_specie,tender")
        );
        assert_eq!(refusal_lines.len(), 1);

        let legal = run_to_temp(
            &[
                "run",
                "emerged-gold-fiat-wage-legal-tender",
                "--wage-payment-tape",
            ],
            "emerged-gold-fiat-wage-legal",
        );
        let legal_lines = legal.lines().collect::<Vec<_>>();
        assert_eq!(
            legal_lines.first().copied(),
            Some("tick,project,employer,worker,wage,qty,amount,public_fiat,demand_claims,public_specie,tender")
        );
        assert!(legal_lines.contains(&"1,1,200,201,1,1,1,1,0,0,fiat-and-specie"));
        assert!(legal_lines.contains(&"2,6,210,211,1,1,1,1,0,0,fiat-and-specie"));
    }

    #[test]
    fn cli_emerged_gold_m14_payment_tapes_work() {
        let refusal = run_to_temp(
            &[
                "run",
                "emerged-gold-bank-claim-spot-refusal-control",
                "--payment-tape",
            ],
            "emerged-gold-bank-claim-spot-refusal-payment",
        );
        let refusal_lines = refusal.lines().collect::<Vec<_>>();
        assert_eq!(
            refusal_lines.first().copied(),
            Some("tick,kind,from,to,amount,public_fiat,demand_claims,public_specie,tender")
        );
        assert_eq!(sum_csv_column(&refusal_lines, 6), 0);
        assert!(!refusal_lines.iter().any(|line| {
            let cols = line.split(',').collect::<Vec<_>>();
            cols.len() == 9
                && cols[0] == "4"
                && cols[1] == "spot"
                && cols[2] == "121"
                && cols[3] == "400"
                && cols[4] == "1"
        }));

        let legal = run_to_temp(
            &[
                "run",
                "emerged-gold-bank-claim-spot-legal-tender",
                "--payment-tape",
            ],
            "emerged-gold-bank-claim-spot-legal-payment",
        );
        let legal_lines = legal.lines().collect::<Vec<_>>();
        assert_eq!(
            legal_lines.first().copied(),
            Some("tick,kind,from,to,amount,public_fiat,demand_claims,public_specie,tender")
        );
        assert!(legal_lines.iter().any(|line| {
            let cols = line.split(',').collect::<Vec<_>>();
            cols.len() == 9
                && cols[0] == "4"
                && cols[1] == "spot"
                && cols[2] == "121"
                && cols[3] == "400"
                && cols[4] == "1"
                && cols[5] == "0"
                && cols[6] == "1"
                && cols[7] == "0"
                && cols[8] == "bank-claims-and-specie"
        }));
    }

    #[test]
    fn cli_rejects_barter_tape_for_m1_m2_m3() {
        for scenario in [
            "market-price-discovery",
            "sound-money-100pct",
            "fiat-credit-expansion",
        ] {
            assert_eq!(
                run_cli(args(&["run", scenario, "--barter-tape"])),
                Err("V2 tapes are only available for V2 scenarios".to_string())
            );
        }
    }

    #[test]
    fn cli_rejects_money_tape_for_v2() {
        assert_eq!(
            run_cli(args(&["run", "menger-salt-money", "--money-tape"])),
            Err("M3 audit tapes are not available for V2 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "menger-salt-money", "--redemption-tape"])),
            Err("M3 audit tapes are not available for V2 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "menger-salt-money", "--payment-tape"])),
            Err("M3 audit tapes are not available for V2 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "menger-salt-money", "--wage-payment-tape"])),
            Err("M3 audit tapes are not available for V2 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "menger-salt-money", "--debt-payment-tape"])),
            Err("M3 audit tapes are not available for V2 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "menger-salt-money", "--bank-repayment-tape"])),
            Err("M3 audit tapes are not available for V2 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&[
                "run",
                "menger-salt-money",
                "--issuer-repayment-tape",
            ])),
            Err("M3 audit tapes are not available for V2 scenarios".to_string())
        );
    }

    #[test]
    fn cli_rejects_payment_tape_for_non_m3() {
        assert_eq!(
            run_cli(args(&["run", "crusoe-survival", "--payment-tape"])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "crusoe-survival", "--wage-payment-tape"])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "crusoe-survival", "--debt-payment-tape"])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "crusoe-survival", "--bank-repayment-tape"])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(
                &["run", "crusoe-survival", "--issuer-repayment-tape",]
            )),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "market-price-discovery", "--payment-tape"])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&[
                "run",
                "market-price-discovery",
                "--wage-payment-tape",
            ])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&[
                "run",
                "market-price-discovery",
                "--debt-payment-tape",
            ])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&[
                "run",
                "market-price-discovery",
                "--bank-repayment-tape",
            ])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&[
                "run",
                "market-price-discovery",
                "--issuer-repayment-tape",
            ])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "sound-money-100pct", "--payment-tape"])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "sound-money-100pct", "--wage-payment-tape"])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "sound-money-100pct", "--debt-payment-tape"])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&[
                "run",
                "sound-money-100pct",
                "--bank-repayment-tape"
            ])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&[
                "run",
                "sound-money-100pct",
                "--issuer-repayment-tape",
            ])),
            Err("M3 audit tapes are only available for M3 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "menger-salt-money", "--payment-tape"])),
            Err("M3 audit tapes are not available for V2 scenarios".to_string())
        );
        assert_eq!(
            run_cli(args(&["run", "menger-salt-money", "--wage-payment-tape"])),
            Err("M3 audit tapes are not available for V2 scenarios".to_string())
        );
    }

    #[test]
    fn cli_rejects_multiple_m3_tapes() {
        assert_eq!(
            run_cli(args(&[
                "run",
                "emerged-gold-bank-claim-spot-legal-tender",
                "--payment-tape",
                "--bank-repayment-tape",
            ])),
            Err("only one tape may be selected".to_string())
        );
        assert_eq!(
            run_cli(args(&[
                "run",
                "emerged-gold-issuer-repayment-fiat-tender",
                "--issuer-repayment-tape",
                "--bank-repayment-tape",
            ])),
            Err("only one tape may be selected".to_string())
        );
        assert_eq!(
            run_cli(args(&[
                "run",
                "emerged-gold-fiat-wage-legal-tender",
                "--wage-payment-tape",
                "--labor-tape",
            ])),
            Err("only one tape may be selected".to_string())
        );
    }

    #[test]
    fn cli_menger_csv_has_stable_header() {
        let path =
            std::env::temp_dir().join(format!("praxsim-cli-{}-menger-v2.csv", std::process::id()));
        let path_string = path.to_string_lossy().into_owned();

        run_cli(args(&[
            "run",
            "menger-salt-money",
            "-f",
            "csv",
            "-o",
            &path_string,
        ]))
        .unwrap();

        let output = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_file(&path);
        assert_eq!(
            output.lines().next(),
            Some("tick,phase,money_good,promoted_this_tick,barter_trades,spot_trades,candidate_good,candidate_share_bps,runner_up_share_bps,total_money_units,bid_count,ask_count,expired_orders")
        );
    }

    #[test]
    fn cli_menger_tapes_have_stable_headers() {
        for (flag, header) in [
            (
                "--barter-tape",
                "tick,a,b,a_gives,b_gives,qty,a_reason,b_reason",
            ),
            (
                "--saleability-tape",
                "tick,good,acceptances,acceptance_share_bps,acceptor_agents,counterpart_goods,eligible,winner",
            ),
        ] {
            let path = std::env::temp_dir().join(format!(
                "praxsim-cli-{}-menger-{flag}.csv",
                std::process::id()
            ));
            let path_string = path.to_string_lossy().into_owned();

            run_cli(args(&[
                "run",
                "menger-salt-money",
                flag,
                "-o",
                &path_string,
            ]))
            .unwrap();

            let output = fs::read_to_string(&path).unwrap();
            let _ = fs::remove_file(&path);
            assert_eq!(output.lines().next(), Some(header));
        }
    }

    #[test]
    fn cli_menger_gold_money_commands_work() {
        let table = run_to_temp(
            &["run", "menger-gold-money", "-f", "table"],
            "menger-gold-table",
        );
        assert!(table.contains("   3 barter   gold    true"));
        assert!(table.contains("   4  money   gold   false"));

        let csv = run_to_temp(
            &["run", "menger-gold-money", "-f", "csv"],
            "menger-gold-csv",
        );
        assert_eq!(
            csv.lines().next(),
            Some("tick,phase,money_good,promoted_this_tick,barter_trades,spot_trades,candidate_good,candidate_share_bps,runner_up_share_bps,total_money_units,bid_count,ask_count,expired_orders")
        );
        assert!(csv
            .lines()
            .any(|line| line == "3,barter,gold,true,3,0,gold,5000,2222,16,0,0,0"));

        let barter = run_to_temp(
            &["run", "menger-gold-money", "--barter-tape"],
            "menger-gold-barter",
        );
        assert_eq!(
            barter.lines().next(),
            Some("tick,a,b,a_gives,b_gives,qty,a_reason,b_reason")
        );
        assert!(barter.lines().skip(1).all(|line| line
            .split(',')
            .next()
            .and_then(|tick| tick.parse::<u64>().ok())
            <= Some(3)));

        let saleability = run_to_temp(
            &["run", "menger-gold-money", "--saleability-tape"],
            "menger-gold-saleability",
        );
        assert!(saleability
            .lines()
            .any(|line| line == "3,gold,9,5000,6,4,true,true"));
        assert!(saleability
            .lines()
            .any(|line| line == "3,food,4,2222,2,1,false,false"));

        let spot = run_to_temp(
            &["run", "menger-gold-money", "--spot-tape"],
            "menger-gold-spot",
        );
        assert_eq!(
            spot.lines().next(),
            Some("tick,good,buyer,seller,price,qty")
        );
        assert!(spot.lines().skip(1).any(|line| line.starts_with("4,")));
        assert!(spot
            .lines()
            .skip(1)
            .all(|line| !line.split(',').nth(1).is_some_and(|good| good == "gold")));
    }

    #[test]
    fn cli_emerged_gold_m7_commands_work() {
        let sound_csv = run_to_temp(
            &["run", "emerged-gold-sound-control", "-f", "csv"],
            "emerged-gold-sound-csv",
        );
        assert_eq!(sound_csv.lines().next(), Some(M3_CSV_HEADER));

        let displacement_table = run_to_temp(
            &["run", "emerged-gold-fiat-displacement", "-f", "table"],
            "emerged-gold-displacement-table",
        );
        let tick0 = displacement_table
            .lines()
            .nth(1)
            .expect("tick 0 table row")
            .split_whitespace()
            .collect::<Vec<_>>();
        assert_eq!(tick0[0], "0");
        assert_eq!(tick0[1], "fiat");
        assert_eq!(tick0[15], "8");

        let displacement_csv = run_to_temp(
            &["run", "emerged-gold-fiat-displacement", "-f", "csv"],
            "emerged-gold-displacement-csv",
        );
        assert_eq!(displacement_csv.lines().next(), Some(M3_CSV_HEADER));

        let money = run_to_temp(
            &["run", "emerged-gold-fiat-displacement", "--money-tape"],
            "emerged-gold-displacement-money",
        );
        let mut money_lines = money.lines();
        assert_eq!(
            money_lines.next(),
            Some("tick,agent,public_specie,public_fiat,demand_claims,spendable_money")
        );
        assert_agent7_or8_money_row(&money, "7");
        assert_agent7_or8_money_row(&money, "8");

        let spot = run_to_temp(
            &["run", "emerged-gold-fiat-displacement", "--spot-tape"],
            "emerged-gold-displacement-spot",
        );
        assert_eq!(
            spot.lines().next(),
            Some("tick,good,buyer,seller,price,qty")
        );
        assert!(spot.lines().skip(1).any(|line| line.starts_with("0,")));

        let metrics = run_to_temp(
            &["metrics", "emerged-gold-fiat-displacement", "-f", "table"],
            "emerged-gold-displacement-metrics",
        );
        assert!(metrics
            .lines()
            .next()
            .is_some_and(|line| line.contains("regime") && line.contains("tms")));
        assert!(metrics.lines().skip(1).any(|line| line.contains("fiat")));
    }

    #[test]
    fn cli_emerged_gold_m11_payment_tapes_work() {
        let refusal = run_to_temp(
            &["run", "emerged-gold-fiat-refusal-control", "--payment-tape"],
            "emerged-gold-refusal-payment",
        );
        let refusal_lines = refusal.lines().collect::<Vec<_>>();
        assert_eq!(
            refusal_lines.first().copied(),
            Some("tick,kind,from,to,amount,public_fiat,demand_claims,public_specie,tender")
        );
        assert_eq!(sum_csv_column(&refusal_lines, 5), 0);
        assert!(refusal_lines
            .iter()
            .skip(1)
            .all(|line| line.ends_with(",specie-only")));

        let legal = run_to_temp(
            &["run", "emerged-gold-fiat-legal-tender", "--payment-tape"],
            "emerged-gold-legal-payment",
        );
        let legal_lines = legal.lines().collect::<Vec<_>>();
        assert_eq!(
            legal_lines.first().copied(),
            Some("tick,kind,from,to,amount,public_fiat,demand_claims,public_specie,tender")
        );
        assert!(sum_csv_column(&legal_lines, 5) > 0);
        assert_eq!(sum_csv_column(&legal_lines, 6), 0);
        assert!(legal_lines
            .iter()
            .skip(1)
            .all(|line| line.ends_with(",fiat-and-specie")));
    }

    #[test]
    fn cli_emerged_gold_m12_debt_payment_tapes_work() {
        let refusal = run_to_temp(
            &[
                "run",
                "emerged-gold-fiat-debt-refusal-control",
                "--debt-payment-tape",
            ],
            "emerged-gold-debt-refusal-payment",
        );
        let refusal_lines = refusal.lines().collect::<Vec<_>>();
        assert_eq!(
            refusal_lines.first().copied(),
            Some("tick,debt,from,to,owed,paid,remaining,public_fiat,demand_claims,public_specie,tender,state")
        );
        assert_eq!(refusal_lines.len(), 2);
        assert_eq!(refusal_lines[1], "0,1,7,1,4,4,0,0,0,4,specie-only,settled");

        let legal = run_to_temp(
            &[
                "run",
                "emerged-gold-fiat-debt-legal-tender",
                "--debt-payment-tape",
            ],
            "emerged-gold-debt-legal-payment",
        );
        let legal_lines = legal.lines().collect::<Vec<_>>();
        assert_eq!(
            legal_lines.first().copied(),
            Some("tick,debt,from,to,owed,paid,remaining,public_fiat,demand_claims,public_specie,tender,state")
        );
        assert_eq!(legal_lines.len(), 2);
        assert_eq!(
            legal_lines[1],
            "0,1,7,1,4,4,0,4,0,0,fiat-and-specie,settled"
        );
    }

    #[test]
    fn cli_emerged_gold_m13_debt_payment_tapes_work() {
        let refusal = run_to_temp(
            &[
                "run",
                "emerged-gold-bank-claim-debt-refusal-control",
                "--debt-payment-tape",
            ],
            "emerged-gold-bank-claim-debt-refusal-payment",
        );
        let refusal_lines = refusal.lines().collect::<Vec<_>>();
        assert_eq!(
            refusal_lines.first().copied(),
            Some("tick,debt,from,to,owed,paid,remaining,public_fiat,demand_claims,public_specie,tender,state")
        );
        assert!(refusal_lines.iter().any(|line| {
            let cols = line.split(',').collect::<Vec<_>>();
            cols.len() == 12
                && cols[0] == "4"
                && cols[2] == "121"
                && cols[3] == "1"
                && cols[4] == "1"
                && cols[5] == "0"
                && cols[6] == "1"
                && cols[7] == "0"
                && cols[8] == "0"
                && cols[9] == "0"
                && cols[10] == "specie-only"
                && cols[11] == "defaulted"
        }));

        let legal = run_to_temp(
            &[
                "run",
                "emerged-gold-bank-claim-debt-legal-tender",
                "--debt-payment-tape",
            ],
            "emerged-gold-bank-claim-debt-legal-payment",
        );
        let legal_lines = legal.lines().collect::<Vec<_>>();
        assert_eq!(
            legal_lines.first().copied(),
            Some("tick,debt,from,to,owed,paid,remaining,public_fiat,demand_claims,public_specie,tender,state")
        );
        assert!(legal_lines.iter().any(|line| {
            let cols = line.split(',').collect::<Vec<_>>();
            cols.len() == 12
                && cols[0] == "4"
                && cols[2] == "121"
                && cols[3] == "1"
                && cols[4] == "1"
                && cols[5] == "1"
                && cols[6] == "0"
                && cols[7] == "0"
                && cols[8] == "1"
                && cols[9] == "0"
                && cols[10] == "bank-claims-and-specie"
                && cols[11] == "settled"
        }));
    }

    #[test]
    fn cli_lists_emerged_gold_m8_scenarios() {
        let help = help_text();
        let scenarios = scenarios_text();

        assert!(help.contains("emerged-gold-fractional-reserve"));
        assert!(help.contains("emerged-gold-fiat-credit-expansion"));
        assert!(scenarios.contains("emerged-gold-fractional-reserve"));
        assert!(scenarios.contains("convertible bank fiduciary credit"));
        assert!(scenarios.contains("emerged-gold-fiat-credit-expansion"));
        assert!(scenarios.contains("fiat credit boom, stop, bust"));
    }

    #[test]
    fn cli_emerged_gold_fractional_reserve_commands_work() {
        let csv = run_to_temp(
            &["run", "emerged-gold-fractional-reserve", "-f", "csv"],
            "emerged-gold-fractional-csv",
        );
        assert_eq!(csv.lines().next(), Some(M3_CSV_HEADER));

        let bank = run_to_temp(
            &["run", "emerged-gold-fractional-reserve", "--bank-tape"],
            "emerged-gold-fractional-bank",
        );
        let mut bank_lines = bank.lines();
        assert_eq!(
            bank_lines.next(),
            Some("tick,bank,reserves,demand_deposits,time_deposits,loans_outstanding,fiduciary_issued,reserve_ratio_bps,convertible,policy_enabled,policy_max_new_fiduciary_per_tick")
        );
        assert!(bank_lines.any(|line| line == "0,1,0,1,0,1,1,0,true,true,1"));

        let metrics = run_to_temp(
            &["metrics", "emerged-gold-fractional-reserve", "-f", "table"],
            "emerged-gold-fractional-metrics",
        );
        assert!(metrics
            .lines()
            .next()
            .is_some_and(|line| line.contains("regime") && line.contains("tms")));
        assert!(metrics
            .lines()
            .skip(1)
            .any(|line| line.contains("fractional")));
    }

    #[test]
    fn cli_lists_emerged_gold_m9_scenarios() {
        let help = help_text();
        let scenarios = scenarios_text();

        assert!(help.contains("emerged-gold-reserve-leash-control"));
        assert!(help.contains("emerged-gold-suspension-of-convertibility"));
        assert!(scenarios.contains("emerged-gold-reserve-leash-control"));
        assert!(scenarios.contains("reserve-ratio-constrained convertible bank"));
        assert!(scenarios.contains("emerged-gold-suspension-of-convertibility"));
        assert!(scenarios.contains("suspended redemption widens bank credit"));
    }

    #[test]
    fn cli_lists_emerged_gold_m10_scenarios() {
        let help = help_text();
        let scenarios = scenarios_text();

        assert!(help.contains("--redemption-tape"));
        assert!(help.contains("emerged-gold-redemption-run"));
        assert!(help.contains("emerged-gold-suspended-redemption"));
        assert!(scenarios.contains("emerged-gold-redemption-run"));
        assert!(scenarios.contains("demand-claim redemption exhausts reserves"));
        assert!(scenarios.contains("emerged-gold-suspended-redemption"));
        assert!(scenarios.contains("refuses demand-claim conversion"));
    }

    #[test]
    fn cli_emerged_gold_reserve_leash_control_commands_work() {
        let csv = run_to_temp(
            &["run", "emerged-gold-reserve-leash-control", "-f", "csv"],
            "emerged-gold-reserve-leash-csv",
        );
        assert_eq!(csv.lines().next(), Some(M3_CSV_HEADER));

        let bank = run_to_temp(
            &["run", "emerged-gold-reserve-leash-control", "--bank-tape"],
            "emerged-gold-reserve-leash-bank",
        );
        let lines = bank.lines().collect::<Vec<_>>();
        assert_eq!(
            lines.first().copied(),
            Some("tick,bank,reserves,demand_deposits,time_deposits,loans_outstanding,fiduciary_issued,reserve_ratio_bps,convertible,policy_enabled,policy_max_new_fiduciary_per_tick")
        );
        assert!(lines.iter().skip(1).all(|line| {
            let fields = line.split(',').collect::<Vec<_>>();
            let reserves = fields[2].parse::<u64>().unwrap();
            let deposits = fields[3].parse::<u64>().unwrap();
            let ratio = fields[7].parse::<u64>().unwrap();
            fields[8] == "true"
                && reserves > 0
                && ratio > 0
                && deposits <= reserves * 10_000 / ratio
        }));

        let metrics = run_to_temp(
            &[
                "metrics",
                "emerged-gold-reserve-leash-control",
                "-f",
                "table",
            ],
            "emerged-gold-reserve-leash-metrics",
        );
        assert!(metrics
            .lines()
            .next()
            .is_some_and(|line| line.contains("regime") && line.contains("tms")));
    }

    #[test]
    fn cli_emerged_gold_suspension_commands_work() {
        let table = run_to_temp(
            &[
                "run",
                "emerged-gold-suspension-of-convertibility",
                "-f",
                "table",
            ],
            "emerged-gold-suspension-table",
        );
        let tick4 = table
            .lines()
            .find(|line| line.split_whitespace().next() == Some("4"))
            .expect("tick 4 table row")
            .split_whitespace()
            .collect::<Vec<_>>();
        assert_eq!(tick4[1], "suspended");

        let bank = run_to_temp(
            &[
                "run",
                "emerged-gold-suspension-of-convertibility",
                "--bank-tape",
            ],
            "emerged-gold-suspension-bank",
        );
        let tick4_bank = bank
            .lines()
            .find(|line| line.starts_with("4,1,"))
            .expect("tick 4 bank row")
            .split(',')
            .collect::<Vec<_>>();
        assert_eq!(tick4_bank[8], "false");

        let metrics = run_to_temp(
            &[
                "metrics",
                "emerged-gold-suspension-of-convertibility",
                "-f",
                "table",
            ],
            "emerged-gold-suspension-metrics",
        );
        assert!(metrics
            .lines()
            .skip(1)
            .any(|line| line.contains("suspended")));
    }

    #[test]
    fn cli_emerged_gold_redemption_commands_work() {
        let redemption = run_to_temp(
            &["run", "emerged-gold-redemption-run", "--redemption-tape"],
            "emerged-gold-redemption-run-redemption",
        );
        let lines = redemption.lines().collect::<Vec<_>>();
        assert_eq!(
            lines.first().copied(),
            Some("tick,bank,agent,requested,honored,failed,outcome")
        );
        assert_eq!(sum_csv_column(&lines, 3), 4);
        assert_eq!(sum_csv_column(&lines, 4), 2);
        assert_eq!(sum_csv_column(&lines, 5), 2);
        assert!(lines
            .iter()
            .skip(1)
            .any(|line| { line.ends_with(",partial") || line.ends_with(",reserve-exhausted") }));

        let bank = run_to_temp(
            &["run", "emerged-gold-redemption-run", "--bank-tape"],
            "emerged-gold-redemption-run-bank",
        );
        let tick4_bank = bank
            .lines()
            .find(|line| line.starts_with("4,1,"))
            .expect("tick 4 bank row")
            .split(',')
            .collect::<Vec<_>>();
        assert_eq!(tick4_bank[2], "0");

        let table = run_to_temp(
            &["run", "emerged-gold-redemption-run", "-f", "table"],
            "emerged-gold-redemption-run-table",
        );
        assert!(table
            .lines()
            .next()
            .is_some_and(|line| line.contains("regime") && line.contains("tms")));
    }

    #[test]
    fn cli_emerged_gold_suspended_redemption_commands_work() {
        let redemption = run_to_temp(
            &[
                "run",
                "emerged-gold-suspended-redemption",
                "--redemption-tape",
            ],
            "emerged-gold-suspended-redemption-redemption",
        );
        let lines = redemption.lines().collect::<Vec<_>>();
        assert_eq!(
            lines.first().copied(),
            Some("tick,bank,agent,requested,honored,failed,outcome")
        );
        assert_eq!(sum_csv_column(&lines, 3), 4);
        assert_eq!(sum_csv_column(&lines, 4), 0);
        assert_eq!(sum_csv_column(&lines, 5), 4);
        assert!(lines
            .iter()
            .skip(1)
            .all(|line| line.ends_with(",suspended")));

        let bank = run_to_temp(
            &["run", "emerged-gold-suspended-redemption", "--bank-tape"],
            "emerged-gold-suspended-redemption-bank",
        );
        let tick4_bank = bank
            .lines()
            .find(|line| line.starts_with("4,1,"))
            .expect("tick 4 bank row")
            .split(',')
            .collect::<Vec<_>>();
        assert_eq!(tick4_bank[2], "2");
    }

    #[test]
    fn cli_emerged_gold_fiat_credit_commands_work() {
        let table = run_to_temp(
            &["run", "emerged-gold-fiat-credit-expansion", "-f", "table"],
            "emerged-gold-fiat-credit-table",
        );
        let tick0 = table
            .lines()
            .nth(1)
            .expect("tick 0 table row")
            .split_whitespace()
            .collect::<Vec<_>>();
        assert_eq!(tick0[0], "0");
        assert_eq!(tick0[1], "fiat");
        assert!(tick0[14].parse::<u64>().unwrap() > 0);
        assert_eq!(tick0[15], "0");

        let money = run_to_temp(
            &["run", "emerged-gold-fiat-credit-expansion", "--money-tape"],
            "emerged-gold-fiat-credit-money",
        );
        assert_eq!(
            money.lines().next(),
            Some("tick,agent,public_specie,public_fiat,demand_claims,spendable_money")
        );

        let metrics = run_to_temp(
            &[
                "metrics",
                "emerged-gold-fiat-credit-expansion",
                "-f",
                "table",
            ],
            "emerged-gold-fiat-credit-metrics",
        );
        assert!(metrics
            .lines()
            .next()
            .is_some_and(|line| line.contains("regime") && line.contains("tms")));
        assert!(metrics.lines().skip(1).any(|line| line.contains("fiat")));
    }

    #[test]
    fn metrics_cli_outputs_csv_header() {
        let path = std::env::temp_dir().join(format!(
            "praxsim-cli-{}-metrics-cli-outputs-csv-header.csv",
            std::process::id()
        ));
        let path_string = path.to_string_lossy().into_owned();

        run_cli(args(&[
            "metrics",
            "fiat-credit-expansion",
            "-p",
            "1",
            "-f",
            "csv",
            "-o",
            &path_string,
        ]))
        .unwrap();

        let output = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_file(&path);
        let header = output.lines().next().unwrap_or_default();
        assert!(header.starts_with("tick,regime,tms,public_specie"));
        assert!(header.contains("real_wealth_gini_bps"));
        assert!(header.contains("idle_labor_bps"));
    }

    #[test]
    fn metrics_cli_rejects_non_m3_scenario() {
        assert_eq!(
            run_cli(args(&["metrics", "sound-money-100pct"])),
            Err("metrics is available for M3 scenarios in M4".to_string())
        );
    }

    #[test]
    fn run_money_tape_outputs_agent_money_rows() {
        let path = std::env::temp_dir().join(format!(
            "praxsim-cli-{}-run-money-tape.csv",
            std::process::id()
        ));
        let path_string = path.to_string_lossy().into_owned();

        run_cli(args(&[
            "run",
            "fiat-credit-expansion",
            "-p",
            "1",
            "--money-tape",
            "-o",
            &path_string,
        ]))
        .unwrap();

        let output = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_file(&path);
        let mut lines = output.lines();
        assert_eq!(
            lines.next(),
            Some("tick,agent,public_specie,public_fiat,demand_claims,spendable_money")
        );
        let row = lines.next().unwrap_or_default();
        assert!(row.starts_with("0,"));
        assert_eq!(row.split(',').count(), 6);
    }

    #[test]
    fn run_bank_tape_outputs_bank_rows() {
        let path = std::env::temp_dir().join(format!(
            "praxsim-cli-{}-run-bank-tape.csv",
            std::process::id()
        ));
        let path_string = path.to_string_lossy().into_owned();

        run_cli(args(&[
            "run",
            "fractional-reserve",
            "-p",
            "1",
            "--bank-tape",
            "-o",
            &path_string,
        ]))
        .unwrap();

        let output = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_file(&path);
        let mut lines = output.lines();
        assert_eq!(
            lines.next(),
            Some("tick,bank,reserves,demand_deposits,time_deposits,loans_outstanding,fiduciary_issued,reserve_ratio_bps,convertible,policy_enabled,policy_max_new_fiduciary_per_tick")
        );
        assert_eq!(lines.next(), Some("0,1,0,1,0,1,1,0,true,true,1"));
    }

    #[test]
    fn m3_tape_flags_are_mutually_exclusive_with_money_and_bank_tapes() {
        assert_eq!(
            run_cli(args(&[
                "run",
                "fiat-credit-expansion",
                "--money-tape",
                "--bank-tape",
            ])),
            Err("only one tape may be selected".to_string())
        );
        assert_eq!(
            run_cli(args(&[
                "run",
                "fiat-credit-expansion",
                "--money-tape",
                "--loan-tape",
            ])),
            Err("only one tape may be selected".to_string())
        );
        assert_eq!(
            run_cli(args(&[
                "run",
                "emerged-gold-redemption-run",
                "--redemption-tape",
                "--bank-tape",
            ])),
            Err("only one tape may be selected".to_string())
        );
        assert_eq!(
            run_cli(args(&[
                "run",
                "emerged-gold-redemption-run",
                "--redemption-tape",
                "--tape",
            ])),
            Err("only one tape may be selected".to_string())
        );
    }

    #[test]
    fn payment_tape_is_mutually_exclusive_with_every_other_tape() {
        for flag in [
            "--tape",
            "--loan-tape",
            "--labor-tape",
            "--spot-tape",
            "--money-tape",
            "--bank-tape",
            "--redemption-tape",
            "--wage-payment-tape",
            "--debt-payment-tape",
            "--bank-repayment-tape",
            "--issuer-repayment-tape",
            "--barter-tape",
            "--saleability-tape",
        ] {
            assert_eq!(
                run_cli(args(&[
                    "run",
                    "emerged-gold-fiat-legal-tender",
                    "--payment-tape",
                    flag,
                ])),
                Err("only one tape may be selected".to_string()),
                "{flag}"
            );
        }
    }

    #[test]
    fn debt_payment_tape_is_mutually_exclusive_with_every_other_tape() {
        for flag in [
            "--tape",
            "--loan-tape",
            "--labor-tape",
            "--spot-tape",
            "--money-tape",
            "--bank-tape",
            "--redemption-tape",
            "--payment-tape",
            "--wage-payment-tape",
            "--bank-repayment-tape",
            "--issuer-repayment-tape",
            "--barter-tape",
            "--saleability-tape",
        ] {
            assert_eq!(
                run_cli(args(&[
                    "run",
                    "emerged-gold-fiat-debt-legal-tender",
                    "--debt-payment-tape",
                    flag,
                ])),
                Err("only one tape may be selected".to_string()),
                "{flag}"
            );
        }
    }

    #[test]
    fn issuer_repayment_tape_is_mutually_exclusive_with_every_other_tape() {
        for flag in [
            "--tape",
            "--loan-tape",
            "--labor-tape",
            "--spot-tape",
            "--money-tape",
            "--bank-tape",
            "--redemption-tape",
            "--payment-tape",
            "--wage-payment-tape",
            "--debt-payment-tape",
            "--bank-repayment-tape",
            "--barter-tape",
            "--saleability-tape",
        ] {
            assert_eq!(
                run_cli(args(&[
                    "run",
                    "emerged-gold-issuer-repayment-fiat-tender",
                    "--issuer-repayment-tape",
                    flag,
                ])),
                Err("only one tape may be selected".to_string()),
                "{flag}"
            );
        }
    }

    #[test]
    fn wage_payment_tape_is_mutually_exclusive_with_every_other_tape() {
        for flag in [
            "--tape",
            "--loan-tape",
            "--labor-tape",
            "--spot-tape",
            "--money-tape",
            "--bank-tape",
            "--redemption-tape",
            "--payment-tape",
            "--debt-payment-tape",
            "--bank-repayment-tape",
            "--issuer-repayment-tape",
            "--barter-tape",
            "--saleability-tape",
        ] {
            assert_eq!(
                run_cli(args(&[
                    "run",
                    "emerged-gold-fiat-wage-legal-tender",
                    "--wage-payment-tape",
                    flag,
                ])),
                Err("only one tape may be selected".to_string()),
                "{flag}"
            );
        }
    }

    #[test]
    fn sweep_rejects_unknown_key() {
        assert_eq!(
            run_cli(args(&[
                "sweep",
                "fiat-credit-expansion",
                "--vary",
                "unknown=1",
            ])),
            Err("unknown sweep key 'unknown'".to_string())
        );
    }

    #[test]
    fn sweep_rejects_empty_values() {
        assert_eq!(
            run_cli(args(&[
                "sweep",
                "fiat-credit-expansion",
                "--vary",
                "issuer-credit-per-tick=",
            ])),
            Err("empty sweep value list".to_string())
        );
    }

    #[test]
    fn sweep_rejects_key_without_matching_event() {
        assert_eq!(
            run_cli(args(&[
                "sweep",
                "fiat-credit-expansion",
                "--vary",
                "bank-credit-per-tick=1",
            ])),
            Err(
                "sweep key 'bank-credit-per-tick' has no matching event in scenario 'fiat-credit-expansion'"
                    .to_string()
            )
        );
    }

    #[test]
    fn sweep_rejects_duplicate_key() {
        assert_eq!(
            run_cli(args(&[
                "sweep",
                "fiat-credit-expansion",
                "--vary",
                "issuer-credit-per-tick=1",
                "--vary",
                "issuer-credit-per-tick=2",
            ])),
            Err("duplicate sweep key 'issuer-credit-per-tick'".to_string())
        );
    }

    #[test]
    fn sweep_rejects_disabled_issuer_credit_policy() {
        assert_eq!(
            run_cli(args(&[
                "sweep",
                "fiat-fiscal-cantillon",
                "--vary",
                "issuer-credit-per-tick=0,3",
            ])),
            Err(
                "sweep key 'issuer-credit-per-tick' has no matching event in scenario 'fiat-fiscal-cantillon'"
                    .to_string()
            )
        );
    }

    #[test]
    fn sweep_is_deterministic() {
        let first = std::env::temp_dir().join(format!(
            "praxsim-cli-{}-sweep-deterministic-1.csv",
            std::process::id()
        ));
        let second = std::env::temp_dir().join(format!(
            "praxsim-cli-{}-sweep-deterministic-2.csv",
            std::process::id()
        ));
        let first_string = first.to_string_lossy().into_owned();
        let second_string = second.to_string_lossy().into_owned();
        let command = [
            "sweep",
            "fiat-credit-expansion",
            "--vary",
            "issuer-credit-per-tick=0,1,2,3",
            "-f",
            "csv",
            "-o",
        ];

        let mut first_args = args(&command);
        first_args.push(first_string);
        run_cli(first_args).unwrap();

        let mut second_args = args(&command);
        second_args.push(second_string);
        run_cli(second_args).unwrap();

        let first_output = fs::read_to_string(&first).unwrap();
        let second_output = fs::read_to_string(&second).unwrap();
        let _ = fs::remove_file(&first);
        let _ = fs::remove_file(&second);
        assert_eq!(first_output, second_output);
    }

    #[test]
    fn sweep_outputs_all_cartesian_rows() {
        let path = std::env::temp_dir().join(format!(
            "praxsim-cli-{}-sweep-cartesian.csv",
            std::process::id()
        ));
        let path_string = path.to_string_lossy().into_owned();

        run_cli(args(&[
            "sweep",
            "fractional-reserve",
            "--vary",
            "bank-credit-per-tick=0,1",
            "--vary",
            "reserve-ratio-bps=0,10000",
            "-f",
            "csv",
            "-o",
            &path_string,
        ]))
        .unwrap();

        let output = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_file(&path);
        let lines = output.lines().collect::<Vec<_>>();
        assert_eq!(lines.len(), 5);
        assert!(lines[1].contains("bank-credit-per-tick=0;reserve-ratio-bps=0"));
        assert!(lines[4].contains("bank-credit-per-tick=1;reserve-ratio-bps=10000"));
    }

    #[test]
    fn sweep_issuer_credit_capacity_changes_fiat_credit_issued() {
        let path = std::env::temp_dir().join(format!(
            "praxsim-cli-{}-sweep-issuer-credit.csv",
            std::process::id()
        ));
        let path_string = path.to_string_lossy().into_owned();

        run_cli(args(&[
            "sweep",
            "fiat-credit-expansion",
            "--vary",
            "issuer-credit-per-tick=0,3",
            "-f",
            "csv",
            "-o",
            &path_string,
        ]))
        .unwrap();

        let output = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_file(&path);
        let lines = output.lines().collect::<Vec<_>>();
        let headers = lines[0].split(',').collect::<Vec<_>>();
        let total_credit = headers
            .iter()
            .position(|header| *header == "total_fiat_credit_issued")
            .unwrap();
        let first = lines[1].split(',').collect::<Vec<_>>()[total_credit]
            .parse::<u64>()
            .unwrap();
        let second = lines[2].split(',').collect::<Vec<_>>()[total_credit]
            .parse::<u64>()
            .unwrap();

        assert_eq!(first, 0);
        assert!(second > first);
    }

    #[test]
    fn sweep_emerged_gold_issuer_credit_capacity_changes_fiat_credit_issued() {
        let path = std::env::temp_dir().join(format!(
            "praxsim-cli-{}-sweep-emerged-gold-issuer-credit.csv",
            std::process::id()
        ));
        let path_string = path.to_string_lossy().into_owned();

        run_cli(args(&[
            "sweep",
            "emerged-gold-fiat-credit-expansion",
            "--vary",
            "issuer-credit-per-tick=0,3",
            "-f",
            "csv",
            "-o",
            &path_string,
        ]))
        .unwrap();

        let output = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_file(&path);
        let lines = output.lines().collect::<Vec<_>>();
        let headers = lines[0].split(',').collect::<Vec<_>>();
        let total_credit = header_index(&headers, "total_fiat_credit_issued");
        let busts = header_index(&headers, "total_bust_abandoned_projects");
        let labor = header_index(&headers, "final_capital_labor_consumed");
        let goods = header_index(&headers, "final_capital_goods_consumed");
        let first = lines[1].split(',').collect::<Vec<_>>();
        let second = lines[2].split(',').collect::<Vec<_>>();

        assert_eq!(first[total_credit].parse::<u64>().unwrap(), 0);
        assert_eq!(first[busts].parse::<u64>().unwrap(), 0);
        assert_eq!(first[labor].parse::<u64>().unwrap(), 0);
        assert_eq!(first[goods].parse::<u64>().unwrap(), 0);
        assert!(second[total_credit].parse::<u64>().unwrap() > 0);
    }

    #[test]
    fn sweep_emerged_gold_bank_credit_capacity_changes_bank_credit_issued() {
        let path = std::env::temp_dir().join(format!(
            "praxsim-cli-{}-sweep-emerged-gold-bank-credit.csv",
            std::process::id()
        ));
        let path_string = path.to_string_lossy().into_owned();

        run_cli(args(&[
            "sweep",
            "emerged-gold-fractional-reserve",
            "--vary",
            "bank-credit-per-tick=0,1",
            "-f",
            "csv",
            "-o",
            &path_string,
        ]))
        .unwrap();

        let output = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_file(&path);
        let lines = output.lines().collect::<Vec<_>>();
        let headers = lines[0].split(',').collect::<Vec<_>>();
        let total_credit = header_index(&headers, "total_bank_credit_issued");
        let first = lines[1].split(',').collect::<Vec<_>>()[total_credit]
            .parse::<u64>()
            .unwrap();
        let second = lines[2].split(',').collect::<Vec<_>>()[total_credit]
            .parse::<u64>()
            .unwrap();

        assert_eq!(first, 0);
        assert!(second > first);
    }

    #[test]
    fn sweep_emerged_gold_suspension_bank_credit_capacity_changes_bank_credit_issued() {
        let output = run_to_temp(
            &[
                "sweep",
                "emerged-gold-suspension-of-convertibility",
                "--vary",
                "bank-credit-per-tick=0,1,3",
                "-f",
                "csv",
            ],
            "sweep-emerged-gold-suspension-bank-credit",
        );
        let lines = output.lines().collect::<Vec<_>>();
        let headers = lines[0].split(',').collect::<Vec<_>>();
        let total_credit = header_index(&headers, "total_bank_credit_issued");
        let final_fiduciary = header_index(&headers, "final_fiduciary");
        let first = lines[1].split(',').collect::<Vec<_>>();
        let second = lines[2].split(',').collect::<Vec<_>>();
        let third = lines[3].split(',').collect::<Vec<_>>();

        assert_eq!(first[total_credit].parse::<u64>().unwrap(), 0);
        assert_eq!(first[final_fiduciary].parse::<u64>().unwrap(), 0);
        assert!(second[total_credit].parse::<u64>().unwrap() > 0);
        assert!(
            third[total_credit].parse::<u64>().unwrap()
                > second[total_credit].parse::<u64>().unwrap()
        );
        assert!(
            third[final_fiduciary].parse::<u64>().unwrap()
                > second[final_fiduciary].parse::<u64>().unwrap()
        );
    }

    #[test]
    fn emergence_csv_has_stable_header_and_summary() {
        let output = run_to_temp(
            &["emergence", "--worlds", "12", "-s", "18", "-f", "csv"],
            "emergence-csv",
        );
        let mut lines = output.lines();
        assert_eq!(
            lines.next(),
            Some("world_index,world_seed,family,class,population,candidate_goods,surplus_goods,promoted,winner,promotion_tick,winner_share_bps,runner_up_share_bps,money_units,money_conserved,barter_trades,post_promotion_spot_trades")
        );
        assert!(output.contains(
            "\nworlds,in_envelope,out_of_envelope,degenerate,promoted_in_envelope,emergence_rate_bps,distinct_winners,promotion_tick_median,promotion_tick_p90,money_use_share_bps,winner_share_median_bps,degenerate_promotions,conservation_failures\n"
        ));
        assert!(output.contains("\nwinner,promotions\n"));
        // First data row carries the random family and the index 0.
        let first_data = output.lines().nth(1).expect("data row");
        assert!(first_data.starts_with("0,"));
        assert!(first_data.contains(",random,"));
    }

    #[test]
    fn emergence_defaults_to_random_table() {
        let output = run_to_temp(&["emergence", "--worlds", "8"], "emergence-table");
        let header = output.lines().next().expect("table header");
        assert!(header.contains("family"));
        assert!(!header.contains(','));
        assert!(output.contains("summary:"));
        assert!(output.contains("  emergence_rate_bps:"));
        assert!(output
            .lines()
            .any(|line| line.contains("random") && line.contains("in-envelope")));
    }

    #[test]
    fn emergence_degenerate_family_is_accepted() {
        let output = run_to_temp(
            &["emergence", "--worlds", "6", "--family", "degenerate"],
            "emergence-degenerate",
        );
        assert!(output.lines().any(|line| line.contains("degenerate")));
        assert!(output.contains("  degenerate_promotions: 0 (must be 0)"));
    }

    #[test]
    fn emergence_rejects_tape_flags() {
        for flag in [
            "--tape",
            "--barter-tape",
            "--saleability-tape",
            "--spot-tape",
            "--money-tape",
        ] {
            assert_eq!(
                run_cli(args(&["emergence", flag])),
                Err(format!("unknown flag '{flag}'"))
            );
        }
    }

    #[test]
    fn emergence_rejects_scenario_argument() {
        assert_eq!(
            run_cli(args(&["emergence", "menger-salt-money"])),
            Err("unknown flag 'menger-salt-money'".to_string())
        );
    }

    #[test]
    fn emergence_rejects_invalid_flag_values() {
        assert_eq!(
            run_cli(args(&["emergence", "--family", "tuned"])),
            Err("unknown family 'tuned'".to_string())
        );
        assert_eq!(
            run_cli(args(&["emergence", "-f", "json"])),
            Err("invalid format".to_string())
        );
        assert_eq!(
            run_cli(args(&["emergence", "--worlds", "0"])),
            Err("world count must be positive".to_string())
        );
        assert_eq!(
            run_cli(args(&["emergence", "--worlds", "-5"])),
            Err("missing value for --worlds".to_string())
        );
    }

    #[test]
    fn help_lists_emergence_command() {
        assert!(help_text().contains(
            "prax emergence [--worlds N] [-s SEED] [--family random|degenerate] [-f table|csv] [-o FILE]"
        ));
    }

    #[test]
    fn help_lists_emergence_vary_command() {
        assert!(help_text().contains(
            "prax emergence --vary KEY=VALUES [--vary KEY=VALUES ...] [--worlds N] [-s SEED] [-f table|csv] [-o FILE]"
        ));
        assert!(help_text().contains("demand-breadth-skew-bps"));
    }

    #[test]
    fn emergence_vary_csv_header_lists_axis_and_quality_columns() {
        let output = run_to_temp(
            &[
                "emergence",
                "--worlds",
                "20",
                "-s",
                "18",
                "--vary",
                "demand-breadth-skew-bps=0,5000",
                "-f",
                "csv",
            ],
            "emergence-vary-csv",
        );
        let mut lines = output.lines();
        assert_eq!(
            lines.next(),
            Some("demand-breadth-skew-bps,worlds,in_envelope,promoted,emergence_rate_bps,distinct_winners,promotion_tick_median,promotion_tick_p90,money_use_share_bps,winner_share_median_bps,degenerate_promotions,conservation_failures")
        );
        // One combo row per swept value; the first column carries the axis value.
        assert!(output
            .lines()
            .nth(1)
            .expect("first combo")
            .starts_with("0,"));
        assert!(output
            .lines()
            .nth(2)
            .expect("second combo")
            .starts_with("5000,"));
    }

    #[test]
    fn emergence_vary_is_deterministic() {
        let a = run_to_temp(
            &[
                "emergence",
                "--worlds",
                "24",
                "-s",
                "18",
                "--vary",
                "promotion-threshold-bps=2500,4500",
                "-f",
                "csv",
            ],
            "emergence-vary-det-1",
        );
        let b = run_to_temp(
            &[
                "emergence",
                "--worlds",
                "24",
                "-s",
                "18",
                "--vary",
                "promotion-threshold-bps=2500,4500",
                "-f",
                "csv",
            ],
            "emergence-vary-det-2",
        );
        assert_eq!(a, b);
    }

    #[test]
    fn emergence_vary_rejects_unknown_and_malformed_axes() {
        assert_eq!(
            run_cli(args(&["emergence", "--vary", "bogus-key=1,2"])),
            Err("unknown emergence sweep key 'bogus-key'".to_string())
        );
        assert_eq!(
            run_cli(args(&["emergence", "--vary", "periods="])),
            Err("empty emergence sweep value list".to_string())
        );
        assert_eq!(
            run_cli(args(&["emergence", "--vary", "periods=4,x"])),
            Err("invalid emergence sweep value".to_string())
        );
        assert_eq!(
            run_cli(args(&["emergence", "--vary", "periods=4,-1"])),
            Err("emergence sweep values must be unsigned integers".to_string())
        );
        assert_eq!(
            run_cli(args(&[
                "emergence",
                "--vary",
                "periods=40",
                "--vary",
                "periods=80",
            ])),
            Err("duplicate emergence sweep key 'periods'".to_string())
        );
    }

    #[test]
    fn emergence_vary_rejects_family_combination() {
        assert_eq!(
            run_cli(args(&[
                "emergence",
                "--vary",
                "periods=40",
                "--family",
                "degenerate",
            ])),
            Err("--family cannot be combined with --vary".to_string())
        );
    }
}
