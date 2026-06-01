//! Output rendering for records.

use crate::good::{good_name, Gold};
use crate::market::Trade;
use crate::record::{MarketRecord, Record};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    Table,
    Csv,
}

const TABLE_COLUMNS: [(&str, usize); 17] = [
    ("tick", 4),
    ("food", 4),
    ("wood", 4),
    ("nets", 4),
    ("labor", 5),
    ("leisure", 7),
    ("ate", 3),
    ("hungry", 6),
    ("active", 6),
    ("done", 4),
    ("drop", 4),
    ("lost_labor", 10),
    ("lost_goods", 10),
    ("gather", 6),
    ("cut", 3),
    ("fish", 4),
    ("project", 7),
];

pub fn render(records: &[Record], format: OutputFormat) -> String {
    match format {
        OutputFormat::Table => render_table(records),
        OutputFormat::Csv => render_csv(records),
    }
}

pub fn render_market(records: &[MarketRecord], format: OutputFormat) -> String {
    match format {
        OutputFormat::Table => render_market_table(records),
        OutputFormat::Csv => render_market_csv(records),
    }
}

pub fn render_tape(trades: &[Trade]) -> String {
    let mut out = String::new();
    out.push_str("tick,good,buyer,seller,price,qty\n");
    for trade in trades {
        out.push_str(&format!(
            "{},{},{},{},{},{}\n",
            trade.tick,
            good_name(trade.good),
            trade.buyer.0,
            trade.seller.0,
            trade.price.0,
            trade.qty
        ));
    }
    out
}

fn render_table(records: &[Record]) -> String {
    let mut out = String::new();
    push_table_row(
        &mut out,
        &TABLE_COLUMNS
            .iter()
            .map(|(label, _)| (*label).to_string())
            .collect::<Vec<_>>(),
    );
    for r in records {
        push_table_row(&mut out, &table_record_values(r));
    }
    out
}

fn push_table_row(out: &mut String, values: &[String]) {
    for (index, ((label, min_width), value)) in TABLE_COLUMNS.iter().zip(values).enumerate() {
        if index > 0 {
            out.push(' ');
        }
        let width = (*min_width).max(label.len());
        out.push_str(&format!("{value:>width$}"));
    }
    out.push('\n');
}

fn table_record_values(record: &Record) -> Vec<String> {
    vec![
        record.tick.to_string(),
        record.food.to_string(),
        record.wood.to_string(),
        record.nets.to_string(),
        record.labor_used.to_string(),
        record.leisure_taken.to_string(),
        record.food_consumed.to_string(),
        record.hunger_deficit.to_string(),
        record.active_projects.to_string(),
        record.completed_projects.to_string(),
        record.abandoned_projects.to_string(),
        record.capital_labor_consumed.to_string(),
        record.capital_goods_consumed.to_string(),
        record.gather_actions.to_string(),
        record.cut_wood_actions.to_string(),
        record.fish_actions.to_string(),
        record.project_actions.to_string(),
    ]
}

fn render_csv(records: &[Record]) -> String {
    let mut out = String::new();
    out.push_str("tick,food,wood,nets,labor_used,leisure_taken,food_consumed,hunger_deficit,active_projects,completed_projects,abandoned_projects,capital_labor_consumed,capital_goods_consumed,gather_actions,cut_wood_actions,fish_actions,project_actions\n");
    for r in records {
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            r.tick,
            r.food,
            r.wood,
            r.nets,
            r.labor_used,
            r.leisure_taken,
            r.food_consumed,
            r.hunger_deficit,
            r.active_projects,
            r.completed_projects,
            r.abandoned_projects,
            r.capital_labor_consumed,
            r.capital_goods_consumed,
            r.gather_actions,
            r.cut_wood_actions,
            r.fish_actions,
            r.project_actions,
        ));
    }
    out
}

const MARKET_TABLE_COLUMNS: [(&str, usize); 12] = [
    ("tick", 4),
    ("gold", 4),
    ("trades", 6),
    ("food_vol", 8),
    ("wood_vol", 8),
    ("net_vol", 7),
    ("food_px", 7),
    ("wood_px", 7),
    ("net_px", 6),
    ("bids", 4),
    ("asks", 4),
    ("expired", 7),
];

fn render_market_table(records: &[MarketRecord]) -> String {
    let mut out = String::new();
    push_market_table_row(
        &mut out,
        &MARKET_TABLE_COLUMNS
            .iter()
            .map(|(label, _)| (*label).to_string())
            .collect::<Vec<_>>(),
    );
    for record in records {
        push_market_table_row(&mut out, &market_table_record_values(record));
    }
    out
}

fn push_market_table_row(out: &mut String, values: &[String]) {
    for (index, ((label, min_width), value)) in MARKET_TABLE_COLUMNS.iter().zip(values).enumerate()
    {
        if index > 0 {
            out.push(' ');
        }
        let width = (*min_width).max(label.len());
        out.push_str(&format!("{value:>width$}"));
    }
    out.push('\n');
}

fn market_table_record_values(record: &MarketRecord) -> Vec<String> {
    vec![
        record.tick.to_string(),
        record.total_gold.0.to_string(),
        record.trades.to_string(),
        record.food_volume.to_string(),
        record.wood_volume.to_string(),
        record.net_volume.to_string(),
        gold_or_dash(record.last_food_price),
        gold_or_dash(record.last_wood_price),
        gold_or_dash(record.last_net_price),
        record.bid_count.to_string(),
        record.ask_count.to_string(),
        record.expired_orders.to_string(),
    ]
}

fn render_market_csv(records: &[MarketRecord]) -> String {
    let mut out = String::new();
    out.push_str("tick,total_gold,trades,food_volume,wood_volume,net_volume,last_food_price,last_wood_price,last_net_price,bid_count,ask_count,expired_orders\n");
    for record in records {
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{}\n",
            record.tick,
            record.total_gold.0,
            record.trades,
            record.food_volume,
            record.wood_volume,
            record.net_volume,
            csv_gold(record.last_food_price),
            csv_gold(record.last_wood_price),
            csv_gold(record.last_net_price),
            record.bid_count,
            record.ask_count,
            record.expired_orders,
        ));
    }
    out
}

fn gold_or_dash(gold: Option<Gold>) -> String {
    gold.map(|gold| gold.0.to_string())
        .unwrap_or_else(|| "-".to_string())
}

fn csv_gold(gold: Option<Gold>) -> String {
    gold.map(|gold| gold.0.to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{render, OutputFormat};
    use crate::record::Record;

    #[test]
    fn csv_render_includes_header_and_record() {
        let output = render(
            &[Record {
                tick: 7,
                food: 2,
                wood: 1,
                nets: 0,
                labor_used: 1,
                leisure_taken: 2,
                food_consumed: 1,
                hunger_deficit: 0,
                active_projects: 1,
                completed_projects: 0,
                abandoned_projects: 0,
                capital_labor_consumed: 0,
                capital_goods_consumed: 0,
                gather_actions: 1,
                cut_wood_actions: 0,
                fish_actions: 0,
                project_actions: 0,
            }],
            OutputFormat::Csv,
        );

        let mut lines = output.lines();
        assert_eq!(
            lines.next(),
            Some("tick,food,wood,nets,labor_used,leisure_taken,food_consumed,hunger_deficit,active_projects,completed_projects,abandoned_projects,capital_labor_consumed,capital_goods_consumed,gather_actions,cut_wood_actions,fish_actions,project_actions")
        );
        assert_eq!(lines.next(), Some("7,2,1,0,1,2,1,0,1,0,0,0,0,1,0,0,0"));
        assert_eq!(lines.next(), None);
    }

    #[test]
    fn table_render_includes_header_and_record() {
        let output = render(
            &[Record {
                tick: 1,
                food: 2,
                ..Record::default()
            }],
            OutputFormat::Table,
        );

        assert!(output.starts_with("tick food wood nets labor leisure"));
        assert!(output.contains("   1    2"));
    }
}
