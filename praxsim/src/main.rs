use std::env;
use std::fs;
use std::process;

use praxsim_core::metrics::build_m4_records;
use praxsim_core::report::{
    render, render_labor_tape, render_loan_tape, render_m2, render_m3, render_m4, render_market,
    render_tape, OutputFormat,
};
use praxsim_core::scenario::{
    builtin_market_scenario, builtin_scenario, scenario_infos, ScenarioKind, ScenarioName,
};
use praxsim_core::sim::World;
use praxsim_core::society::{run_m3_with_shadow, run_m3_with_shadow_without_metrics, Society};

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
            flag => return Err(format!("unknown flag '{flag}'")),
        }
    }
    let m2_tape_flags = [loan_tape, labor_tape, spot_tape]
        .into_iter()
        .filter(|enabled| *enabled)
        .count();
    if m2_tape_flags > 1 {
        return Err("M2 tape flags are mutually exclusive".to_string());
    }

    let rendered = match scenario_name.kind() {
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
            let mut society = Society::from_scenario(scenario);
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
            let mut society = Society::from_scenario(scenario);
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
            let society = run_m3_with_shadow_without_metrics(scenario);
            if loan_tape {
                render_loan_tape(&society.loan_trades)
            } else if labor_tape {
                render_labor_tape(&society.labor_trades)
            } else if spot_tape {
                render_tape(&society.trades)
            } else {
                render_m3(&society.m3_records, format)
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

fn help_text() -> String {
    [
        "prax commands:",
        "  prax help",
        "  prax scenarios",
        "  prax run <scenario> [-p PERIODS] [-s SEED] [-f table|csv] [--tape] [--loan-tape] [--labor-tape] [--spot-tape] [-o FILE]",
        "  prax metrics <scenario> [-p PERIODS] [-s SEED] [-f table|csv] [-o FILE]",
        "  note: built-ins do not draw random numbers; -s is accepted for seed plumbing.",
        "",
        "examples:",
        "  prax run crusoe-survival",
        "  prax run crusoe-capital -f table",
        "  prax run crusoe-abandon -f csv",
        "  prax run market-price-discovery --tape",
        "  prax run sound-money-100pct --loan-tape",
        "  prax metrics fiat-credit-expansion -f table",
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
    use super::{run_cli, take_value};
    use std::fs;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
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
            Err("M2 tape flags are mutually exclusive".to_string())
        );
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
}
