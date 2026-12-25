//! Generates copy-paste-ready Rust `rsx!` snippets matching the active
//! Data Studio chart or WorldMap configuration and mapped data.

use std::fmt::Write as _;

use adoreka_charts::prelude::{
    CandleStyle, ChartKind, ChoroplethScale, CurveKind, MapProjection, MarkerStatus, RendererMode,
};

use super::infer::{BuiltChartData, StudioMapping, StudioVisualMode};

const MAX_SNIPPET_ROWS: usize = 8;

/// Display options passed from Data Studio into codegen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnippetOptions {
    pub renderer: RendererMode,
    pub curve: CurveKind,
    pub brush_enabled: bool,
    pub show_values: bool,
    pub map_projection: MapProjection,
    pub choropleth_scale: ChoroplethScale,
    pub show_country_labels: bool,
}

/// Formats a ready-to-compile Dioxus 0.8 component snippet for the current
/// chart or WorldMap visualization.
pub fn generate_rsx_snippet(
    title: &str,
    mapping: &StudioMapping,
    opts: SnippetOptions,
    built: &BuiltChartData,
) -> String {
    match mapping.mode {
        StudioVisualMode::WorldMapChoropleth => generate_choropleth_snippet(opts, built),
        StudioVisualMode::WorldMapMarkers => generate_markers_snippet(opts, built),
        StudioVisualMode::Chart => generate_chart_snippet(title, mapping, opts, built),
    }
}

fn generate_choropleth_snippet(opts: SnippetOptions, built: &BuiltChartData) -> String {
    let mut entries: Vec<(&String, &f64)> = built.country_values.iter().collect();
    entries.sort_by(|a, b| b.1.total_cmp(a.1));

    let mut out = String::with_capacity(1024);
    out.push_str(
        "use std::collections::HashMap;\nuse adoreka_charts::prelude::*;\nuse dioxus::prelude::*;\n\n",
    );
    out.push_str("#[component]\npub fn StudioWorldMap() -> Element {\n");
    out.push_str("    let country_values = HashMap::from([\n");
    for (country, val) in entries.iter().take(MAX_SNIPPET_ROWS) {
        let _ = writeln!(out, "        ({country:?}.to_string(), {:.2}),", *val);
    }
    if entries.len() > MAX_SNIPPET_ROWS {
        let _ = writeln!(
            out,
            "        // ... +{} more countries",
            entries.len() - MAX_SNIPPET_ROWS
        );
    }
    out.push_str("    ]);\n\n");
    out.push_str("    rsx! {\n        world_map::Root {\n");
    let _ = writeln!(
        out,
        "            initial_projection: MapProjection::{:?},",
        opts.map_projection
    );
    out.push_str("            country_values,\n");
    let _ = writeln!(
        out,
        "            choropleth_scale: ChoroplethScale::{:?},",
        opts.choropleth_scale
    );
    if opts.show_country_labels {
        out.push_str("            show_country_labels: true,\n");
    }
    out.push_str(
        "            world_map::Controls {}\n            world_map::Canvas {}\n            world_map::CountryCard { placement: InspectorPlacement::TopRight }\n            world_map::Legend {}\n            world_map::Tooltip { mode: TooltipMode::Cursor }\n        }\n    }\n}\n",
    );
    out
}

fn generate_markers_snippet(opts: SnippetOptions, built: &BuiltChartData) -> String {
    let mut out = String::with_capacity(1024);
    out.push_str("use adoreka_charts::prelude::*;\nuse dioxus::prelude::*;\n\n");
    out.push_str("#[component]\npub fn StudioWorldMapMarkers() -> Element {\n");
    out.push_str("    let markers = vec![\n");
    for m in built.markers.iter().take(MAX_SNIPPET_ROWS) {
        let _ = write!(
            out,
            "        MapMarker::new({:?}, {:?}, {:.2}, {:.2})",
            m.id, m.label, m.lon, m.lat
        );
        if let Some(val) = m.value {
            let _ = write!(out, ".with_value({val:.2})");
        }
        if let Some(status) = m.status {
            let st_name = match status {
                MarkerStatus::Healthy => "Healthy",
                MarkerStatus::Degraded => "Degraded",
                MarkerStatus::Outage => "Outage",
                _ => "Healthy",
            };
            let _ = write!(out, ".with_status(MarkerStatus::{st_name})");
            if matches!(status, MarkerStatus::Degraded | MarkerStatus::Outage) {
                out.push_str(".with_pulse(true)");
            }
        }
        out.push_str(",\n");
    }
    if built.markers.len() > MAX_SNIPPET_ROWS {
        let _ = writeln!(
            out,
            "        // ... +{} more markers",
            built.markers.len() - MAX_SNIPPET_ROWS
        );
    }
    out.push_str("    ];\n\n");
    out.push_str("    rsx! {\n        world_map::Root {\n");
    let _ = writeln!(
        out,
        "            initial_projection: MapProjection::{:?},",
        opts.map_projection
    );
    out.push_str("            markers,\n");
    if opts.show_country_labels {
        out.push_str("            show_country_labels: true,\n");
    }
    out.push_str(
        "            world_map::Controls {}\n            world_map::Canvas {}\n            world_map::Tooltip { mode: TooltipMode::Cursor }\n        }\n    }\n}\n",
    );
    out
}

fn generate_chart_snippet(
    title: &str,
    mapping: &StudioMapping,
    opts: SnippetOptions,
    built: &BuiltChartData,
) -> String {
    let mut out = String::with_capacity(1024);
    out.push_str("use adoreka_charts::prelude::*;\nuse dioxus::prelude::*;\n\n");
    out.push_str("#[component]\npub fn StudioChart() -> Element {\n");

    if mapping.kind == ChartKind::Candlestick {
        out.push_str("    let candles = vec![\n");
        for c in built.candles.iter().take(MAX_SNIPPET_ROWS) {
            let _ = writeln!(
                out,
                "        Candle::new({:?}, {}, {}, {}, {}),",
                c.label, c.open, c.high, c.low, c.close
            );
        }
        if built.candles.len() > MAX_SNIPPET_ROWS {
            let _ = writeln!(
                out,
                "        // ... +{} more candles",
                built.candles.len() - MAX_SNIPPET_ROWS
            );
        }
        out.push_str("    ];\n\n");
    } else {
        out.push_str("    let series = vec![\n");
        for s in &built.series {
            let _ = writeln!(out, "        ChartSeries::new({:?}, vec![", s.name);
            for pt in s.points.iter().take(MAX_SNIPPET_ROWS) {
                let val_lit = if pt.value.is_finite() {
                    format!("{:.2}", pt.value)
                } else {
                    "f64::NAN".to_string()
                };
                let _ = writeln!(
                    out,
                    "            DataPoint::new({:?}, {val_lit}),",
                    pt.label
                );
            }
            if s.points.len() > MAX_SNIPPET_ROWS {
                let _ = writeln!(
                    out,
                    "            // ... +{} more points",
                    s.points.len() - MAX_SNIPPET_ROWS
                );
            }
            if let Some(ref color) = s.color {
                let _ = writeln!(out, "        ]).with_color({color:?}),");
            } else {
                out.push_str("        ]),\n");
            }
        }
        out.push_str("    ];\n\n");
    }

    out.push_str("    rsx! {\n        chart::Root {\n");
    let _ = writeln!(out, "            kind: ChartKind::{:?},", mapping.kind);
    let _ = writeln!(
        out,
        "            renderer: RendererMode::{:?},",
        opts.renderer
    );
    if mapping.kind == ChartKind::Candlestick {
        out.push_str("            candles,\n");
        if mapping.candle_style == CandleStyle::OhlcBar {
            out.push_str("            candle_style: CandleStyle::OhlcBar,\n");
        }
    } else {
        out.push_str("            series,\n");
    }
    if mapping.kind == ChartKind::Waterfall && !built.waterfall_totals.is_empty() {
        let _ = writeln!(
            out,
            "            waterfall_totals: vec!{:?},",
            built.waterfall_totals
        );
    }
    if matches!(
        mapping.kind,
        ChartKind::Area | ChartKind::StackedArea | ChartKind::StackedAreaExpanded | ChartKind::Line
    ) && opts.curve != CurveKind::Monotone
    {
        let _ = writeln!(out, "            curve: CurveKind::{:?},", opts.curve);
    }
    if opts.brush_enabled {
        out.push_str("            brush_enabled: true,\n");
    }
    if opts.show_values {
        out.push_str("            show_values: true,\n");
    }
    out.push_str("            chart::Header {\n");
    let _ = writeln!(out, "                chart::Title {{ {title:?} }}");
    if mapping.kind != ChartKind::Candlestick {
        out.push_str("                chart::Legend {}\n");
    }
    out.push_str("            }\n            chart::Canvas {}\n            chart::Tooltip {}\n        }\n    }\n}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_studio::infer::{build_chart_data, profile_columns, suggest_mapping};
    use crate::data_studio::parser::parse_table;
    use crate::data_studio::samples::SAMPLES;

    fn default_opts() -> SnippetOptions {
        SnippetOptions {
            renderer: RendererMode::Auto,
            curve: CurveKind::Monotone,
            brush_enabled: false,
            show_values: false,
            map_projection: MapProjection::Flat,
            choropleth_scale: ChoroplethScale::Log,
            show_country_labels: true,
        }
    }

    #[test]
    fn generates_series_and_candlestick_snippets() {
        let saas = parse_table(SAMPLES[0].content).expect("saas");
        let prof = profile_columns(&saas);
        let map = suggest_mapping(&saas, &prof);
        let built = build_chart_data(&saas, &map);
        let mut opts = default_opts();
        opts.brush_enabled = true;
        let code = generate_rsx_snippet("SaaS Revenue", &map, opts, &built);
        assert!(code.contains("ChartSeries::new(\"MRR\""));
        assert!(code.contains("brush_enabled: true"));

        let ohlc = parse_table(SAMPLES[3].content).expect("ohlc");
        let prof2 = profile_columns(&ohlc);
        let map2 = suggest_mapping(&ohlc, &prof2);
        let built2 = build_chart_data(&ohlc, &map2);
        let code2 = generate_rsx_snippet("OHLC", &map2, default_opts(), &built2);
        assert!(code2.contains("Candle::new(\"2026-02-02\""));
        assert!(code2.contains("kind: ChartKind::Candlestick"));
    }

    #[test]
    fn generates_worldmap_choropleth_and_marker_snippets() {
        let arr = parse_table(SAMPLES[1].content).expect("world arr");
        let prof = profile_columns(&arr);
        let map = suggest_mapping(&arr, &prof);
        let built = build_chart_data(&arr, &map);
        let code = generate_rsx_snippet("World ARR", &map, default_opts(), &built);
        assert!(code.contains("world_map::Root"));
        assert!(code.contains("ChoroplethScale::Log"));
        assert!(code.contains("United States of America"));

        let nodes = parse_table(SAMPLES[2].content).expect("geo markers");
        let prof2 = profile_columns(&nodes);
        let map2 = suggest_mapping(&nodes, &prof2);
        let built2 = build_chart_data(&nodes, &map2);
        let code2 = generate_rsx_snippet("Edge Nodes", &map2, default_opts(), &built2);
        assert!(code2.contains("MapMarker::new("));
        assert!(code2.contains("MarkerStatus::Outage"));
    }
}
