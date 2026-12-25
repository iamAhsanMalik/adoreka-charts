//! Automatic column type inference, smart chart & WorldMap suggestion, and
//! mapping from parsed [`DataTable`] into `adoreka-charts` data models.

use std::collections::{BTreeSet, HashMap};

use adoreka_charts::prelude::{
    Candle, CandleStyle, ChartKind, ChartSeries, DEFAULT_PALETTE, DataPoint, MapMarker,
    MarkerStatus, country_meta, country_names, parse_timestamp_ms,
};

use super::parser::DataTable;

/// Visualization family active in Data Studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioVisualMode {
    Chart,
    WorldMapChoropleth,
    WorldMapMarkers,
}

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

/// Active column-to-chart or column-to-WorldMap mapping inside Data Studio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioMapping {
    pub mode: StudioVisualMode,
    pub kind: ChartKind,
    pub candle_style: CandleStyle,
    pub x_col: usize,
    pub y_cols: Vec<usize>,
    pub open_col: usize,
    pub high_col: usize,
    pub low_col: usize,
    pub close_col: usize,
    pub total_col: Option<usize>,
    // WorldMap fields
    pub country_col: usize,
    pub value_col: usize,
    pub lat_col: usize,
    pub lon_col: usize,
    pub label_col: usize,
    pub status_col: Option<usize>,
}

/// Compiled chart & WorldMap inputs ready to pass into `chart::Root` or `world_map::Root`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BuiltChartData {
    pub series: Vec<ChartSeries>,
    pub candles: Vec<Candle>,
    pub waterfall_totals: Vec<usize>,
    pub country_values: HashMap<String, f64>,
    pub matched_countries: usize,
    pub unmatched_countries: usize,
    pub markers: Vec<MapMarker>,
}

/// Parses a human-formatted numeric cell (`"$1,250.50"`, `"€1.250,50"`, `"42,5%"`, `"-18.2"`).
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

    let normalized = match (cleaned.rfind('.'), cleaned.rfind(',')) {
        (Some(dot_pos), Some(comma_pos)) if comma_pos > dot_pos => {
            // European format: "1.250,50" -> "1250.50"
            cleaned.replace('.', "").replace(',', ".")
        }
        (Some(_), Some(_)) => {
            // US/UK format: "1,250.50" -> "1250.50"
            cleaned.replace(',', "")
        }
        (None, Some(comma_pos)) => {
            let comma_count = cleaned.bytes().filter(|&b| b == b',').count();
            let after_len = cleaned.len().saturating_sub(comma_pos + 1);
            if comma_count == 1 && (after_len == 1 || after_len == 2) {
                // European decimal comma: "12,5" or "42,50" -> "12.5" / "42.50"
                cleaned.replace(',', ".")
            } else {
                // Thousands separator: "1,250" or "1,250,000"
                cleaned.replace(',', "")
            }
        }
        _ => cleaned.to_string(),
    };

    normalized.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Resolves a country name, ISO-2 code (`"MY"`, `"US"`), ISO-3 code (`"MYS"`, `"USA"`),
/// or common shorthand alias (`"UK"`, `"UAE"`, `"United States"`) into a canonical
/// Natural Earth country name supported by `world_map::Root`.
pub fn resolve_canonical_country(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let names = country_names();

    // 1. Direct case-insensitive canonical name match.
    if let Some(&canonical) = names.iter().find(|n| n.eq_ignore_ascii_case(trimmed)) {
        return Some(canonical);
    }

    // 2. ISO-2 or ISO-3 code match via bundled country metadata.
    if trimmed.len() == 2 || trimmed.len() == 3 {
        for &name in &names {
            if let Some(meta) = country_meta(name)
                && (meta.iso2.eq_ignore_ascii_case(trimmed)
                    || meta.iso3.eq_ignore_ascii_case(trimmed))
            {
                return Some(name);
            }
        }
    }

    // 3. Common real-world aliases.
    let lower = trimmed.to_ascii_lowercase();
    let alias = match lower.as_str() {
        "us" | "usa" | "u.s." | "u.s.a." | "united states" => Some("United States of America"),
        "uk" | "u.k." | "great britain" | "britain" | "england" => Some("United Kingdom"),
        "uae" | "u.a.e." => Some("United Arab Emirates"),
        "czech republic" => Some("Czechia"),
        "korea" | "republic of korea" | "s. korea" => Some("South Korea"),
        "viet nam" => Some("Vietnam"),
        "russian federation" => Some("Russia"),
        "turkiye" | "türkiye" => Some("Turkey"),
        "iran, islamic republic of" => Some("Iran"),
        "holland" => Some("Netherlands"),
        _ => None,
    };

    alias.and_then(|target| {
        names
            .iter()
            .copied()
            .find(|n| n.eq_ignore_ascii_case(target))
    })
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

fn detect_country_column(table: &DataTable, profiles: &[ColumnProfile]) -> Option<usize> {
    // Check explicit country/ISO column names first.
    if let Some(idx) = find_col_by_alias(
        profiles,
        &[
            "country",
            "nation",
            "iso",
            "iso2",
            "iso3",
            "country_code",
            "country_name",
        ],
        false,
    ) {
        return Some(idx);
    }

    // Fallback: inspect category columns and check if >= 50% of sampled values resolve to countries.
    let sample_rows = table.rows.len().min(60);
    if sample_rows < 2 {
        return None;
    }

    for prof in profiles.iter().filter(|p| p.kind == ColumnKind::Category) {
        let mut checked = 0usize;
        let mut matched = 0usize;
        for row in table.rows.iter().take(sample_rows) {
            let cell = row.get(prof.index).map(String::as_str).unwrap_or("").trim();
            if cell.is_empty() {
                continue;
            }
            checked += 1;
            if resolve_canonical_country(cell).is_some() {
                matched += 1;
            }
        }
        if checked >= 2 && matched * 2 >= checked {
            return Some(prof.index);
        }
    }
    None
}

/// Suggests an optimal initial [`StudioMapping`] based on column names, types, and geo signals.
pub fn suggest_mapping(table: &DataTable, profiles: &[ColumnProfile]) -> StudioMapping {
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

    // Geo / WorldMap column detection
    let lat_opt = find_col_by_alias(profiles, &["lat", "latitude"], true).filter(|&idx| {
        profiles.get(idx).is_some_and(|p| {
            p.min.is_some_and(|m| (-90.0..=90.0).contains(&m))
                && p.max.is_some_and(|m| (-90.0..=90.0).contains(&m))
        })
    });
    let lon_opt =
        find_col_by_alias(profiles, &["lon", "lng", "long", "longitude"], true).filter(|&idx| {
            profiles.get(idx).is_some_and(|p| {
                p.min.is_some_and(|m| (-180.0..=180.0).contains(&m))
                    && p.max.is_some_and(|m| (-180.0..=180.0).contains(&m))
            })
        });
    let country_opt = detect_country_column(table, profiles);
    let status_col = find_col_by_alias(profiles, &["status", "health", "state"], false);

    let lat_col = lat_opt.unwrap_or(fallback_num);
    let lon_col = lon_opt.unwrap_or_else(|| numeric_cols.get(1).copied().unwrap_or(fallback_num));
    let country_col = country_opt.unwrap_or(x_col);
    let label_col = profiles
        .iter()
        .find(|p| p.kind == ColumnKind::Category && Some(p.index) != status_col)
        .map_or(x_col, |p| p.index);

    let value_col = profiles
        .iter()
        .find(|p| {
            p.kind == ColumnKind::Numeric
                && p.index != lat_col
                && p.index != lon_col
                && p.index != country_col
        })
        .map_or(fallback_num, |p| p.index);

    let is_geo_markers = lat_opt.is_some() && lon_opt.is_some();
    let is_geo_choropleth = !is_geo_markers && country_opt.is_some() && !numeric_cols.is_empty();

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

    let mode = if is_geo_markers {
        StudioVisualMode::WorldMapMarkers
    } else if is_geo_choropleth {
        StudioVisualMode::WorldMapChoropleth
    } else {
        StudioVisualMode::Chart
    };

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
        mode,
        kind,
        candle_style: CandleStyle::Candlestick,
        x_col,
        y_cols,
        open_col,
        high_col,
        low_col,
        close_col,
        total_col,
        country_col,
        value_col,
        lat_col,
        lon_col,
        label_col,
        status_col,
    }
}

fn is_total_marker(cell: &str) -> bool {
    let lower = cell.trim().to_ascii_lowercase();
    matches!(lower.as_str(), "total" | "subtotal" | "true" | "yes" | "1")
}

fn parse_marker_status(raw: &str) -> Option<MarkerStatus> {
    let lower = raw.trim().to_ascii_lowercase();
    match lower.as_str() {
        "healthy" | "ok" | "up" | "active" | "online" => Some(MarkerStatus::Healthy),
        "degraded" | "warn" | "warning" | "slow" => Some(MarkerStatus::Degraded),
        "outage" | "down" | "error" | "critical" | "offline" => Some(MarkerStatus::Outage),
        _ => None,
    }
}

/// Materializes `adoreka-charts` series, candles, waterfall totals, or WorldMap inputs
/// from `table` and `mapping`.
pub fn build_chart_data(table: &DataTable, mapping: &StudioMapping) -> BuiltChartData {
    if table.rows.is_empty() || table.headers.is_empty() {
        return BuiltChartData::default();
    }

    match mapping.mode {
        StudioVisualMode::WorldMapChoropleth => {
            let mut country_values: HashMap<String, f64> = HashMap::new();
            let mut matched = 0usize;
            let mut unmatched = 0usize;

            for row in &table.rows {
                let raw_country = row
                    .get(mapping.country_col)
                    .map(String::as_str)
                    .unwrap_or("");
                let Some(val) = row
                    .get(mapping.value_col)
                    .and_then(|s| parse_numeric_cell(s))
                else {
                    continue;
                };
                if let Some(canonical) = resolve_canonical_country(raw_country) {
                    *country_values.entry(canonical.to_string()).or_insert(0.0) += val;
                    matched += 1;
                } else if !raw_country.trim().is_empty() {
                    unmatched += 1;
                }
            }

            return BuiltChartData {
                country_values,
                matched_countries: matched,
                unmatched_countries: unmatched,
                ..BuiltChartData::default()
            };
        }
        StudioVisualMode::WorldMapMarkers => {
            let mut markers = Vec::with_capacity(table.rows.len().min(500));
            for (idx, row) in table.rows.iter().take(500).enumerate() {
                let Some(lat) = row
                    .get(mapping.lat_col)
                    .and_then(|s| parse_numeric_cell(s))
                    .filter(|v| (-90.0..=90.0).contains(v))
                else {
                    continue;
                };
                let Some(lon) = row
                    .get(mapping.lon_col)
                    .and_then(|s| parse_numeric_cell(s))
                    .filter(|v| (-180.0..=180.0).contains(v))
                else {
                    continue;
                };
                let label = row
                    .get(mapping.label_col)
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("Point #{}", idx + 1));
                let mut marker = MapMarker::new(format!("pt-{idx}"), label, lon, lat);
                if mapping.value_col != mapping.lat_col
                    && mapping.value_col != mapping.lon_col
                    && let Some(val) = row
                        .get(mapping.value_col)
                        .and_then(|s| parse_numeric_cell(s))
                {
                    marker = marker.with_value(val);
                }
                if let Some(status_idx) = mapping.status_col
                    && let Some(status) = row.get(status_idx).and_then(|s| parse_marker_status(s))
                {
                    let should_pulse =
                        matches!(status, MarkerStatus::Degraded | MarkerStatus::Outage);
                    marker = marker.with_status(status).with_pulse(should_pulse);
                }
                markers.push(marker);
            }

            return BuiltChartData {
                markers,
                ..BuiltChartData::default()
            };
        }
        StudioVisualMode::Chart => {}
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
            candles,
            ..BuiltChartData::default()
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
        waterfall_totals,
        ..BuiltChartData::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_studio::parser::parse_table;

    #[test]
    fn cleans_us_and_european_currency_commas_and_percents() {
        assert_eq!(parse_numeric_cell("$1,250.50"), Some(1250.5));
        assert_eq!(parse_numeric_cell("€1.250,50"), Some(1250.5));
        assert_eq!(parse_numeric_cell("42,5%"), Some(42.5));
        assert_eq!(parse_numeric_cell("42.5%"), Some(42.5));
        assert_eq!(parse_numeric_cell("1,250"), Some(1250.0));
        assert_eq!(parse_numeric_cell("-18"), Some(-18.0));
        assert_eq!(parse_numeric_cell("NaN"), None);
        assert_eq!(parse_numeric_cell("inf"), None);
        assert_eq!(parse_numeric_cell("not-a-number"), None);
    }

    #[test]
    fn resolves_iso_codes_and_common_country_aliases() {
        assert_eq!(
            resolve_canonical_country("US"),
            Some("United States of America")
        );
        assert_eq!(resolve_canonical_country("MY"), Some("Malaysia"));
        assert_eq!(resolve_canonical_country("PAK"), Some("Pakistan"));
        assert_eq!(resolve_canonical_country("UK"), Some("United Kingdom"));
        assert_eq!(
            resolve_canonical_country("UAE"),
            Some("United Arab Emirates")
        );
        assert_eq!(resolve_canonical_country("Atlantis"), None);
    }

    #[test]
    fn auto_detects_worldmap_choropleth() {
        let csv = "Country,ARR\nUS,52400\nMY,1450\nPK,420\nGermany,8400\n";
        let table = parse_table(csv).expect("parse geo csv");
        let profiles = profile_columns(&table);
        let mapping = suggest_mapping(&table, &profiles);
        assert_eq!(mapping.mode, StudioVisualMode::WorldMapChoropleth);
        assert_eq!(mapping.country_col, 0);
        assert_eq!(mapping.value_col, 1);

        let built = build_chart_data(&table, &mapping);
        assert_eq!(built.matched_countries, 4);
        assert_eq!(built.unmatched_countries, 0);
        assert_eq!(built.country_values.get("Malaysia"), Some(&1450.0));
        assert_eq!(
            built.country_values.get("United States of America"),
            Some(&52_400.0)
        );
    }

    #[test]
    fn auto_detects_worldmap_lat_lon_markers() {
        let csv = "Node,Lat,Lon,Requests,Status\nSingapore,1.35,103.82,14800,Healthy\nSao Paulo,-23.55,-46.63,4900,Outage\n";
        let table = parse_table(csv).expect("parse markers csv");
        let profiles = profile_columns(&table);
        let mapping = suggest_mapping(&table, &profiles);
        assert_eq!(mapping.mode, StudioVisualMode::WorldMapMarkers);
        assert_eq!(mapping.lat_col, 1);
        assert_eq!(mapping.lon_col, 2);
        assert_eq!(mapping.value_col, 3);
        assert_eq!(mapping.status_col, Some(4));

        let built = build_chart_data(&table, &mapping);
        assert_eq!(built.markers.len(), 2);
        assert_eq!(built.markers[0].label, "Singapore");
        assert_eq!(built.markers[0].status, Some(MarkerStatus::Healthy));
        assert_eq!(built.markers[1].status, Some(MarkerStatus::Outage));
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
        assert_eq!(mapping.mode, StudioVisualMode::Chart);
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
        assert_eq!(mapping.mode, StudioVisualMode::Chart);
        assert_eq!(mapping.kind, ChartKind::Waterfall);

        let built = build_chart_data(&table, &mapping);
        assert_eq!(built.series.len(), 1);
        assert_eq!(built.waterfall_totals, vec![2]);
    }
}
