//! Generates copy-paste-ready Rust `rsx!` snippets matching the active
//! Data Studio chart configuration and mapped data.

use std::fmt::Write as _;

use adoreka_charts::prelude::{CandleStyle, ChartKind, CurveKind, RendererMode};

use super::infer::{BuiltChartData, StudioMapping};

const MAX_SNIPPET_ROWS: usize = 8;

/// Formats a ready-to-compile Dioxus 0.8 component snippet for the current chart.
pub fn generate_rsx_snippet(
    title: &str,
    mapping: &StudioMapping,
    renderer: RendererMode,
    curve: CurveKind,
    brush_enabled: bool,
    show_values: bool,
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
    let _ = writeln!(out, "            renderer: RendererMode::{renderer:?},");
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
    ) && curve != CurveKind::Monotone
    {
        let _ = writeln!(out, "            curve: CurveKind::{curve:?},");
    }
    if brush_enabled {
        out.push_str("            brush_enabled: true,\n");
    }
    if show_values {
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
    use crate::data_studio::infer::{profile_columns, suggest_mapping};
    use crate::data_studio::parser::parse_table;
    use crate::data_studio::samples::SAMPLES;

    #[test]
    fn generates_series_and_candlestick_snippets() {
        let saas = parse_table(SAMPLES[0].content).expect("saas");
        let prof = profile_columns(&saas);
        let map = suggest_mapping(&saas, &prof);
        let built = super::super::infer::build_chart_data(&saas, &map);
        let code = generate_rsx_snippet(
            "SaaS Revenue",
            &map,
            RendererMode::Auto,
            CurveKind::Monotone,
            true,
            false,
            &built,
        );
        assert!(code.contains("ChartSeries::new(\"MRR\""));
        assert!(code.contains("brush_enabled: true"));

        let ohlc = parse_table(SAMPLES[1].content).expect("ohlc");
        let prof2 = profile_columns(&ohlc);
        let map2 = suggest_mapping(&ohlc, &prof2);
        let built2 = super::super::infer::build_chart_data(&ohlc, &map2);
        let code2 = generate_rsx_snippet(
            "OHLC",
            &map2,
            RendererMode::Auto,
            CurveKind::Monotone,
            false,
            false,
            &built2,
        );
        assert!(code2.contains("Candle::new(\"2026-02-02\""));
        assert!(code2.contains("kind: ChartKind::Candlestick"));
    }
}
