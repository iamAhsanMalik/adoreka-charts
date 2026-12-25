//! Automatic column type inference, smart chart-type suggestion, and
//! mapping from parsed [`DataTable`] into `adoreka-charts` data models.

use std::collections::BTreeSet;

use adoreka_charts::prelude::{
    Candle, CandleStyle, ChartKind, ChartSeries, DEFAULT_PALETTE, DataPoint, parse_timestamp_ms,
};

use super::parser::DataTable;

/// Semantic type inferred for a table column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnKind {
    Numeric,
    DateTime,
    Category,
}

impl ColumnKind {
    pub const fn badge(self) -> &'static str {
        match self {
            Self::Numeric => "Number",
            Self::DateTime => "Date",
            Self::Category => "Category",
        }
    }
}

/// Per-column metadata inferred from a [`DataTable`].
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnProfile {
    pub index: usize,
    pub name: String,
    pub kind: ColumnKind,
    pub non_empty: usize,
    pub distinct_count: usize,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// Active column-to-chart mapping inside Data Studio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioMapping {
    pub kind: ChartKind,
    pub candle_style: CandleStyle,
    pub x_col: usize,
    pub y_cols: Vec<usize>,
    pub open_col: usize,
    pub high_col: usize,
    pub low_col: usize,
    pub close_col: usize,
    pub total_col: Option<usize>,
}

/// Compiled chart inputs ready to pass into `chart::Root`.
#[derive(Debug, Clone, PartialEq)]
pub struct BuiltChartData {
    pub series: Vec<ChartSeries>,
    pub candles: Vec<Candle>,
    pub waterfall_totals: Vec<usize>,
}

/// Parses a human-formatted numeric cell (`"$1,250.50"`, `"42%"`, `"-18.2"`).
/// Returns `None` for empty, non-numeric, or non-finite values.
pub fn parse_numeric_cell(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let cleaned = trimmed
        .trim_start_matches(['$', '€', '£', '¥'])
        .trim_end_matches('%')
        .trim();

    if cleaned.is_empty() {
        return None;
    }

    let no_commas = if cleaned.contains(',') {
        cleaned.replace(',', "")
    } else {
        cleaned.to_string()
    };

    no_commas.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Infers semantic types and summary statistics for every column in `table`.
pub fn profile_columns(table: &DataTable) -> Vec<ColumnProfile> {
    let sample_limit = table.rows.len().min(500);
    let mut profiles = Vec::with_capacity(table.headers.len());

    for (col_idx, name) in table.headers.iter().enumerate() {
        let mut non_empty = 0usize;
        let mut numeric_hits = 0usize;
        let mut date_hits = 0usize;
        let mut min_val: Option<f64> = None;
        let mut max_val: Option<f64> = None;
        let mut distinct: BTreeSet<&str> = BTreeSet::new();

        for row in table.rows.iter().take(sample_limit) {
            let cell = row.get(col_idx).map(String::as_str).unwrap_or("").trim();
            if cell.is_empty() {
                continue;
            }
            non_empty += 1;
            if distinct.len() <= 256 {
                distinct.insert(cell);
            }
            if let Some(v) = parse_numeric_cell(cell) {
                numeric_hits += 1;
                min_val = Some(min_val.map_or(v, |m| m.min(v)));
                max_val = Some(max_val.map_or(v, |m| m.max(v)));
            } else if parse_timestamp_ms(cell).is_some() {
                date_hits += 1;
            }
        }

        let kind = if non_empty > 0 && numeric_hits * 10 >= non_empty * 8 {
            ColumnKind::Numeric
        } else if non_empty > 0 && date_hits * 10 >= non_empty * 8 {
            ColumnKind::DateTime
        } else {
            ColumnKind::Category
        };

        profiles.push(ColumnProfile {
            index: col_idx,
            name: name.clone(),
            kind,
            non_empty,
            distinct_count: distinct.len(),
            min: if kind == ColumnKind::Numeric {
                min_val
            } else {
                None
            },
            max: if kind == ColumnKind::Numeric {
                max_val
            } else {
                None
            },
        });
    }

    profiles
}

fn find_col_by_alias(
    profiles: &[ColumnProfile],
    aliases: &[&str],
    numeric_only: bool,
) -> Option<usize> {
    profiles
        .iter()
        .find(|p| {
            (!numeric_only || p.kind == ColumnKind::Numeric)
                && aliases
                    .iter()
                    .any(|a| p.name.trim().eq_ignore_ascii_case(a))
        })
        .map(|p| p.index)
}

/// Suggests an optimal initial [`StudioMapping`] based on column names and types.
pub fn suggest_mapping(_table: &DataTable, profiles: &[ColumnProfile]) -> StudioMapping {
    let x_col = profiles
        .iter()
        .find(|p| p.kind == ColumnKind::DateTime)
        .or_else(|| profiles.iter().find(|p| p.kind == ColumnKind::Category))
        .map_or(0, |p| p.index);

    let numeric_cols: Vec<usize> = profiles
        .iter()
        .filter(|p| p.kind == ColumnKind::Numeric && p.index != x_col)
        .map(|p| p.index)
        .collect();

    let open_opt = find_col_by_alias(profiles, &["open", "o"], true);
    let high_opt = find_col_by_alias(profiles, &["high", "h"], true);
    let low_opt = find_col_by_alias(profiles, &["low", "l"], true);
    let close_opt = find_col_by_alias(profiles, &["close", "c"], true);

    let fallback_num = numeric_cols.first().copied().unwrap_or(0);
    let open_col = open_opt.unwrap_or(fallback_num);
    let high_col = high_opt.unwrap_or_else(|| numeric_cols.get(1).copied().unwrap_or(fallback_num));
    let low_col = low_opt.unwrap_or_else(|| numeric_cols.get(2).copied().unwrap_or(fallback_num));
    let close_col =
        close_opt.unwrap_or_else(|| numeric_cols.get(3).copied().unwrap_or(fallback_num));

    let total_col = find_col_by_alias(
        profiles,
        &["kind", "type", "step", "is_total", "total"],
        false,
    );

    let is_ohlc =
        open_opt.is_some() && high_opt.is_some() && low_opt.is_some() && close_opt.is_some();

    let has_mixed_sign_single = numeric_cols.len() == 1
        && profiles
            .get(numeric_cols[0])
            .is_some_and(|p| p.min.is_some_and(|m| m < 0.0) && p.max.is_some_and(|m| m > 0.0));

    let is_waterfall = !is_ohlc
        && (total_col.is_some()
            || (has_mixed_sign_single
                && profiles.get(numeric_cols[0]).is_some_and(|p| {
                    let lower = p.name.to_ascii_lowercase();
                    lower.contains("delta")
                        || lower.contains("change")
                        || lower.contains("bridge")
                        || lower.contains("waterfall")
                })));

    let kind = if is_ohlc {
        ChartKind::Candlestick
    } else if is_waterfall {
        ChartKind::Waterfall
    } else if profiles
        .get(x_col)
        .is_some_and(|p| p.kind == ColumnKind::DateTime)
    {
        ChartKind::Area
    } else {
        ChartKind::Bar
    };

    let y_cols = if numeric_cols.is_empty() {
        vec![0]
    } else {
        numeric_cols.into_iter().take(4).collect()
    };

    StudioMapping {
        kind,
        candle_style: CandleStyle::Candlestick,
        x_col,
        y_cols,
        open_col,
        high_col,
        low_col,
        close_col,
        total_col,
    }
}

fn is_total_marker(cell: &str) -> bool {
    let lower = cell.trim().to_ascii_lowercase();
    matches!(lower.as_str(), "total" | "subtotal" | "true" | "yes" | "1")
}

/// Materializes `adoreka-charts` series/candles/waterfall-totals from `table` and `mapping`.
pub fn build_chart_data(table: &DataTable, mapping: &StudioMapping) -> BuiltChartData {
    if table.rows.is_empty() || table.headers.is_empty() {
        return BuiltChartData {
            series: Vec::new(),
            candles: Vec::new(),
            waterfall_totals: Vec::new(),
        };
    }

    if mapping.kind == ChartKind::Candlestick {
        let mut candles = Vec::with_capacity(table.rows.len());
        for (idx, row) in table.rows.iter().enumerate() {
            let label = row
                .get(mapping.x_col)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("#{}", idx + 1));
            let Some(open) = row
                .get(mapping.open_col)
                .and_then(|s| parse_numeric_cell(s))
            else {
                continue;
            };
            let Some(high) = row
                .get(mapping.high_col)
                .and_then(|s| parse_numeric_cell(s))
            else {
                continue;
            };
            let Some(low) = row.get(mapping.low_col).and_then(|s| parse_numeric_cell(s)) else {
                continue;
            };
            let Some(close) = row
                .get(mapping.close_col)
                .and_then(|s| parse_numeric_cell(s))
            else {
                continue;
            };
            candles.push(Candle::new(label, open, high, low, close));
        }
        return BuiltChartData {
            series: Vec::new(),
            candles,
            waterfall_totals: Vec::new(),
        };
    }

    let active_y: Vec<usize> = if mapping.kind == ChartKind::Waterfall {
        mapping.y_cols.first().copied().into_iter().collect()
    } else {
        mapping.y_cols.clone()
    };

    let mut waterfall_totals = Vec::new();
    if mapping.kind == ChartKind::Waterfall {
        for (row_idx, row) in table.rows.iter().enumerate() {
            let marked_by_col = mapping
                .total_col
                .and_then(|c| row.get(c))
                .is_some_and(|v| is_total_marker(v));
            let marked_by_label = row.get(mapping.x_col).is_some_and(|lbl| {
                let l = lbl.trim().to_ascii_lowercase();
                l.contains("total") || l.starts_with("net ")
            });
            if marked_by_col || marked_by_label {
                waterfall_totals.push(row_idx);
            }
        }
    }

    let mut series = Vec::with_capacity(active_y.len());
    for (s_idx, &y_col) in active_y.iter().enumerate() {
        let name = table
            .headers
            .get(y_col)
            .cloned()
            .unwrap_or_else(|| format!("Series {}", s_idx + 1));
        let mut points = Vec::with_capacity(table.rows.len());
        for (r_idx, row) in table.rows.iter().enumerate() {
            let label = row
                .get(mapping.x_col)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("#{}", r_idx + 1));
            let value = row
                .get(y_col)
                .and_then(|s| parse_numeric_cell(s))
                .unwrap_or(f64::NAN);
            points.push(DataPoint::new(label, value));
        }
        let color = DEFAULT_PALETTE[s_idx % DEFAULT_PALETTE.len()];
        series.push(ChartSeries::new(name, points).with_color(color));
    }

    BuiltChartData {
        series,
        candles: Vec::new(),
        waterfall_totals,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_studio::parser::parse_table;

    #[test]
    fn cleans_currency_commas_and_percents() {
        assert_eq!(parse_numeric_cell("$1,250.50"), Some(1250.5));
        assert_eq!(parse_numeric_cell("42.5%"), Some(42.5));
        assert_eq!(parse_numeric_cell("-18"), Some(-18.0));
        assert_eq!(parse_numeric_cell("NaN"), None);
        assert_eq!(parse_numeric_cell("inf"), None);
        assert_eq!(parse_numeric_cell("not-a-number"), None);
    }

    #[test]
    fn auto_detects_ohlc_candlestick() {
        let csv =
            "Date,Open,High,Low,Close\n2026-01-01,100,112,96,108\n2026-01-02,108,118,104,115\n";
        let table = parse_table(csv).expect("parse ohlc");
        let profiles = profile_columns(&table);
        assert_eq!(profiles[0].kind, ColumnKind::DateTime);
        assert_eq!(profiles[1].kind, ColumnKind::Numeric);

        let mapping = suggest_mapping(&table, &profiles);
        assert_eq!(mapping.kind, ChartKind::Candlestick);
        assert_eq!(mapping.x_col, 0);
        assert_eq!(
            (
                mapping.open_col,
                mapping.high_col,
                mapping.low_col,
                mapping.close_col
            ),
            (1, 2, 3, 4)
        );

        let built = build_chart_data(&table, &mapping);
        assert_eq!(built.candles.len(), 2);
        assert_eq!(built.candles[0].close, 108.0);
    }

    #[test]
    fn auto_detects_waterfall_and_totals() {
        let csv = "Step,Delta,Type\nRevenue,100,delta\nCost,-40,delta\nNet Profit,0,total\n";
        let table = parse_table(csv).expect("parse waterfall");
        let profiles = profile_columns(&table);
        let mapping = suggest_mapping(&table, &profiles);
        assert_eq!(mapping.kind, ChartKind::Waterfall);

        let built = build_chart_data(&table, &mapping);
        assert_eq!(built.series.len(), 1);
        assert_eq!(built.waterfall_totals, vec![2]);
    }
}
