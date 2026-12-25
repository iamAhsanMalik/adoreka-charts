//! Complete, self-contained, copy-paste-ready Dioxus 0.8 code snippets for all 16
//! [`ChartKind`] flagship demos shown in `ChartCategoryView`'s `PreviewWindow`.
//!
//! Each snippet mirrors the live preview's actual configuration (series, colors,
//! formatters, reference overlays, brush zoom, waterfall totals, or OHLC overlays)
//! so users clicking the **Code** tab can copy and compile directly.

use adoreka_charts::prelude::ChartKind;

/// Returns a complete, self-contained Dioxus 0.8 component snippet matching the
/// flagship preview rendered for `kind`.
pub fn code_for_chart_kind(kind: ChartKind) -> &'static str {
    match kind {
        ChartKind::Area => CODE_AREA,
        ChartKind::StackedArea => CODE_STACKED_AREA,
        ChartKind::StackedAreaExpanded => CODE_STACKED_AREA_EXPANDED,
        ChartKind::Line => CODE_LINE,
        ChartKind::Bar => CODE_BAR_GROUPED,
        ChartKind::StackedBar => CODE_STACKED_BAR,
        ChartKind::HorizontalBar => CODE_HORIZONTAL_BAR,
        ChartKind::DivergingBar => CODE_DIVERGING_BAR,
        ChartKind::Waterfall => CODE_WATERFALL,
        ChartKind::Pie => CODE_PIE,
        ChartKind::Donut => CODE_DONUT,
        ChartKind::RadialBar => CODE_RADIAL_BAR,
        ChartKind::Scatter => CODE_SCATTER,
        ChartKind::Sparkline => CODE_SPARKLINE,
        ChartKind::Radar => CODE_RADAR,
        ChartKind::Candlestick | _ => CODE_CANDLESTICK,
    }
}

const CODE_AREA: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn CashFlowAreaChart() -> Element {
    let series = vec![
        ChartSeries::new(
            "Operating Inflow",
            vec![
                DataPoint::new("Jan", 142_000.0),
                DataPoint::new("Feb", 168_000.0),
                DataPoint::new("Mar", 195_000.0),
                DataPoint::new("Apr", 184_000.0),
                DataPoint::new("May", 226_000.0),
                DataPoint::new("Jun", 264_000.0),
            ],
        )
        .with_color("#6366f1"),
        ChartSeries::new(
            "Cloud & Ops Spend",
            vec![
                DataPoint::new("Jan", 88_000.0),
                DataPoint::new("Feb", 92_000.0),
                DataPoint::new("Mar", 99_000.0),
                DataPoint::new("Apr", 96_000.0),
                DataPoint::new("May", 108_000.0),
                DataPoint::new("Jun", 116_000.0),
            ],
        )
        .with_color("#10b981"),
    ];

    rsx! {
        chart::Root {
            kind: ChartKind::Area,
            series,
            curve: CurveKind::Monotone,
            brush_enabled: true,
            show_callouts: true,
            y_formatter: Some(ValueFormatter::new(|v| {
                format!("${:.0}k", v / 1_000.0)
            })),
            reference_lines: vec![
                ReferenceLine::new(200_000.0)
                    .with_label("Target $200k")
                    .with_color("#f59e0b"),
            ],
            chart::Header {
                chart::Title {
                    description: Some("Drag to brush-zoom · double-click to reset".into()),
                    "Operating Cash Flow"
                }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_STACKED_AREA: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn RevenueStackedAreaChart() -> Element {
    let series = vec![
        ChartSeries::new(
            "Enterprise SaaS",
            vec![
                DataPoint::new("Q1", 120.0),
                DataPoint::new("Q2", 148.0),
                DataPoint::new("Q3", 182.0),
                DataPoint::new("Q4", 224.0),
            ],
        )
        .with_color("#6366f1"),
        ChartSeries::new(
            "Self-Serve Pro",
            vec![
                DataPoint::new("Q1", 74.0),
                DataPoint::new("Q2", 92.0),
                DataPoint::new("Q3", 118.0),
                DataPoint::new("Q4", 146.0),
            ],
        )
        .with_color("#38bdf8"),
        ChartSeries::new(
            "Usage API",
            vec![
                DataPoint::new("Q1", 32.0),
                DataPoint::new("Q2", 46.0),
                DataPoint::new("Q3", 68.0),
                DataPoint::new("Q4", 94.0),
            ],
        )
        .with_color("#10b981"),
    ];

    rsx! {
        chart::Root {
            kind: ChartKind::StackedArea,
            series,
            curve: CurveKind::Monotone,
            show_callouts: true,
            y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}k"))),
            chart::Header {
                chart::Title { "Cumulative ARR by Segment" }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_STACKED_AREA_EXPANDED: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn MarketShareExpandedAreaChart() -> Element {
    let series = vec![
        ChartSeries::new(
            "Web",
            vec![
                DataPoint::new("Jan", 48.0),
                DataPoint::new("Feb", 45.0),
                DataPoint::new("Mar", 42.0),
                DataPoint::new("Apr", 39.0),
            ],
        )
        .with_color("#6366f1"),
        ChartSeries::new(
            "Mobile",
            vec![
                DataPoint::new("Jan", 34.0),
                DataPoint::new("Feb", 37.0),
                DataPoint::new("Mar", 40.0),
                DataPoint::new("Apr", 43.0),
            ],
        )
        .with_color("#38bdf8"),
        ChartSeries::new(
            "POS Terminal",
            vec![
                DataPoint::new("Jan", 18.0),
                DataPoint::new("Feb", 18.0),
                DataPoint::new("Mar", 18.0),
                DataPoint::new("Apr", 18.0),
            ],
        )
        .with_color("#10b981"),
    ];

    rsx! {
        chart::Root {
            kind: ChartKind::StackedAreaExpanded,
            series,
            y_formatter: Some(ValueFormatter::new(|v| format!("{v:.0}%"))),
            chart::Header {
                chart::Title { "100% Normalized Channel Mix" }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_LINE: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn TelemetryLineChart() -> Element {
    let series = vec![
        ChartSeries::new(
            "GMV ($k)",
            vec![
                DataPoint::new("Jan", 120.0),
                DataPoint::new("Feb", 165.0),
                DataPoint::new("Mar", 210.0),
                DataPoint::new("Apr", f64::NAN), // splits curve cleanly on missing telemetry
                DataPoint::new("May", 280.0),
                DataPoint::new("Jun", 345.0),
            ],
        )
        .with_color("#6366f1")
        .with_y_axis(YAxisSide::Left),
        ChartSeries::new(
            "Net Margin (%)",
            vec![
                DataPoint::new("Jan", 14.0),
                DataPoint::new("Feb", 16.5),
                DataPoint::new("Mar", 19.0),
                DataPoint::new("Apr", 17.5),
                DataPoint::new("May", 22.0),
                DataPoint::new("Jun", 24.5),
            ],
        )
        .with_color("#10b981")
        .with_y_axis(YAxisSide::Right),
    ];

    rsx! {
        chart::Root {
            kind: ChartKind::Line,
            series,
            curve: CurveKind::Monotone,
            show_dots: true,
            brush_enabled: true,
            tooltip_indicator: TooltipIndicator::Dot,
            y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}k"))),
            y2_formatter: Some(ValueFormatter::new(|v| format!("{v:.0}%"))),
            reference_lines: vec![
                ReferenceLine::new(250.0)
                    .with_label("SLA Target")
                    .with_color("#f59e0b"),
            ],
            chart::Header {
                chart::Title { "Dual-Axis Telemetry & Margin" }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_BAR_GROUPED: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn RegionalBarChart() -> Element {
    let series = vec![
        ChartSeries::new(
            "2025",
            vec![
                DataPoint::new("MY", 180.0),
                DataPoint::new("SG", 260.0),
                DataPoint::new("ID", 215.0),
                DataPoint::new("TH", 145.0),
            ],
        )
        .with_color("#6366f1"),
        ChartSeries::new(
            "2026",
            vec![
                DataPoint::new("MY", 245.0),
                DataPoint::new("SG", 320.0),
                DataPoint::new("ID", 290.0),
                DataPoint::new("TH", 198.0),
            ],
        )
        .with_color("#38bdf8"),
    ];

    rsx! {
        chart::Root {
            kind: ChartKind::Bar,
            series,
            show_values: true,
            y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}k"))),
            chart::Header {
                chart::Title { "Regional Revenue YoY" }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_STACKED_BAR: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn QuarterlyStackedBarChart() -> Element {
    let series = vec![
        ChartSeries::new(
            "Subscription",
            vec![
                DataPoint::new("Q1", 140.0),
                DataPoint::new("Q2", 180.0),
                DataPoint::new("Q3", 160.0),
                DataPoint::new("Q4", 220.0),
            ],
        )
        .with_color("#22c55e"),
        ChartSeries::new(
            "Expansion",
            vec![
                DataPoint::new("Q1", 45.0),
                DataPoint::new("Q2", 60.0),
                DataPoint::new("Q3", 55.0),
                DataPoint::new("Q4", 85.0),
            ],
        )
        .with_color("#38bdf8"),
        ChartSeries::new(
            "Refunds & Churn",
            vec![
                DataPoint::new("Q1", -35.0),
                DataPoint::new("Q2", -50.0),
                DataPoint::new("Q3", -28.0),
                DataPoint::new("Q4", -42.0),
            ],
        )
        .with_color("#f43f5e"),
    ];

    rsx! {
        chart::Root {
            kind: ChartKind::StackedBar,
            series,
            y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}k"))),
            chart::Header {
                chart::Title { "Net Revenue Composition (Positive + Negative Stack)" }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_HORIZONTAL_BAR: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn TopCategoriesHorizontalBar() -> Element {
    let series = vec![
        ChartSeries::new(
            "Revenue ($k)",
            vec![
                DataPoint::new("Cloud Hosting", 312.0),
                DataPoint::new("POS Hardware", 248.0),
                DataPoint::new("Analytics Add-on", 194.0),
                DataPoint::new("Enterprise SLA", 156.0),
                DataPoint::new("Onboarding", 92.0),
            ],
        )
        .with_color("#6366f1"),
    ];

    rsx! {
        chart::Root {
            kind: ChartKind::HorizontalBar,
            series,
            show_values: true,
            chart::Header {
                chart::Title { "Top Revenue Categories" }
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_DIVERGING_BAR: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn BudgetVarianceDivergingBar() -> Element {
    let series = vec![
        ChartSeries::new(
            "Variance (%)",
            vec![
                DataPoint::new("Enterprise", 18.4),
                DataPoint::new("Self-Serve", 11.2),
                DataPoint::new("Partner", -4.8),
                DataPoint::new("Services", -9.5),
                DataPoint::new("Marketplace", 6.7),
            ],
        )
        .with_color("#6366f1"),
    ];

    rsx! {
        chart::Root {
            kind: ChartKind::DivergingBar,
            series,
            show_values: true,
            y_formatter: Some(ValueFormatter::new(|v| format!("{v:+.1}%"))),
            chart::Header {
                chart::Title { "Quarterly Plan Variance" }
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_WATERFALL: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn QuarterlyPnlWaterfall() -> Element {
    let series = vec![ChartSeries::new(
        "P&L Delta",
        vec![
            DataPoint::new("Gross Rev", 100_000.0),
            DataPoint::new("Discounts", -5_000.0),
            DataPoint::new("Refunds", -2_000.0),
            DataPoint::new("Gross Profit", 0.0),
            DataPoint::new("OpEx", -20_000.0),
            DataPoint::new("Tax", -8_000.0),
            DataPoint::new("Net Result", 0.0),
        ],
    )];

    rsx! {
        chart::Root {
            kind: ChartKind::Waterfall,
            series,
            waterfall_totals: vec![3, 6],
            show_values: true,
            y_formatter: Some(ValueFormatter::new(|v| {
                if v.abs() >= 1_000.0 {
                    format!("${:.0}k", v / 1_000.0)
                } else {
                    format!("${v:.0}")
                }
            })),
            chart::Header {
                chart::Title {
                    description: Some("Cumulative P&L bridge with subtotal and net total anchors".into()),
                    "Quarterly P&L Waterfall"
                }
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_PIE: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn ChannelSharePie() -> Element {
    let series = vec![ChartSeries::new(
        "Revenue Share",
        vec![
            DataPoint::new("Direct Web", 420.0),
            DataPoint::new("Mobile App", 310.0),
            DataPoint::new("POS Retail", 245.0),
            DataPoint::new("Marketplace", 165.0),
        ],
    )];

    rsx! {
        chart::Root {
            kind: ChartKind::Pie,
            series,
            show_values: true,
            chart::Header {
                chart::Title { "Revenue Share by Channel" }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_DONUT: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn GmvDonutChart() -> Element {
    let series = vec![ChartSeries::new(
        "Region GMV",
        vec![
            DataPoint::new("Southeast Asia", 680.0),
            DataPoint::new("North America", 540.0),
            DataPoint::new("Europe", 390.0),
            DataPoint::new("Middle East", 250.0),
        ],
    )];

    rsx! {
        chart::Root {
            kind: ChartKind::Donut,
            series,
            inner_radius: 0.62,
            center_label: "$1.86M".to_string(),
            center_sublabel: "Total GMV".to_string(),
            chart::Header {
                chart::Title { "Regional GMV Breakdown" }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_RADIAL_BAR: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn GoalProgressRadialBar() -> Element {
    let series = vec![ChartSeries::new(
        "Target Completion (%)",
        vec![
            DataPoint::new("ARR", 92.0),
            DataPoint::new("NRR", 84.0),
            DataPoint::new("Activation", 76.0),
            DataPoint::new("NPS", 68.0),
        ],
    )];

    rsx! {
        chart::Root {
            kind: ChartKind::RadialBar,
            series,
            show_values: true,
            chart::Header {
                chart::Title { "Q4 OKR Completion" }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_SCATTER: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn LatencyThroughputScatter() -> Element {
    let series = vec![
        ChartSeries::new(
            "Edge EU",
            vec![
                DataPoint::new("100 rps", 18.0),
                DataPoint::new("250 rps", 24.0),
                DataPoint::new("500 rps", 38.0),
                DataPoint::new("1000 rps", 62.0),
            ],
        )
        .with_color("#6366f1"),
        ChartSeries::new(
            "Edge APAC",
            vec![
                DataPoint::new("100 rps", 14.0),
                DataPoint::new("250 rps", 21.0),
                DataPoint::new("500 rps", 33.0),
                DataPoint::new("1000 rps", 51.0),
            ],
        )
        .with_color("#10b981"),
    ];

    rsx! {
        chart::Root {
            kind: ChartKind::Scatter,
            series,
            y_formatter: Some(ValueFormatter::new(|v| format!("{v:.0}ms"))),
            chart::Header {
                chart::Title { "P95 Latency vs. Throughput" }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_SPARKLINE: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn KpiSparkline() -> Element {
    let series = vec![
        ChartSeries::new(
            "Active Users",
            vec![
                DataPoint::new("Mon", 112.0),
                DataPoint::new("Tue", 128.0),
                DataPoint::new("Wed", 121.0),
                DataPoint::new("Thu", 145.0),
                DataPoint::new("Fri", 162.0),
                DataPoint::new("Sat", 158.0),
                DataPoint::new("Sun", 184.0),
            ],
        )
        .with_color("#10b981"),
    ];

    rsx! {
        chart::Root {
            kind: ChartKind::Sparkline,
            series,
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_RADAR: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn CapabilityRadarChart() -> Element {
    let series = vec![
        ChartSeries::new(
            "Adoreka Charts",
            vec![
                DataPoint::new("Performance", 96.0),
                DataPoint::new("A11y", 95.0),
                DataPoint::new("Bundle Size", 92.0),
                DataPoint::new("Headless API", 98.0),
                DataPoint::new("WASM Native", 99.0),
            ],
        )
        .with_color("#6366f1"),
        ChartSeries::new(
            "Baseline",
            vec![
                DataPoint::new("Performance", 72.0),
                DataPoint::new("A11y", 64.0),
                DataPoint::new("Bundle Size", 68.0),
                DataPoint::new("Headless API", 70.0),
                DataPoint::new("WASM Native", 58.0),
            ],
        )
        .with_color("#38bdf8"),
    ];

    rsx! {
        chart::Root {
            kind: ChartKind::Radar,
            series,
            chart::Header {
                chart::Title { "Architecture Capability Profile" }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

const CODE_CANDLESTICK: &str = r##"use adoreka_charts::prelude::*;
use dioxus::prelude::*;

#[component]
pub fn FinancialCandlestickChart() -> Element {
    let raw_candles = vec![
        Candle::new("D01", 142.0, 148.5, 139.5, 146.8),
        Candle::new("D02", 146.8, 151.2, 144.0, 149.4),
        Candle::new("D03", 149.4, 152.0, 143.2, 145.1),
        Candle::new("D04", 145.1, 150.8, 144.5, 150.2),
        Candle::new("D05", 150.2, 157.6, 149.0, 156.3),
        Candle::new("D06", 156.3, 160.4, 152.1, 154.0),
        Candle::new("D07", 154.0, 162.5, 153.4, 161.8),
        Candle::new("D08", 161.8, 166.0, 158.9, 164.5),
    ];
    let volumes = vec![1200.0, 1450.0, 980.0, 1620.0, 2100.0, 1340.0, 2480.0, 1950.0];
    let overlays = vec![
        candle_sma(&raw_candles, 3).with_color("#f59e0b"),
        candle_ema(&raw_candles, 3).with_color("#38bdf8"),
    ];

    rsx! {
        chart::Root {
            kind: ChartKind::Candlestick,
            candle_style: CandleStyle::Candlestick, // or CandleStyle::OhlcBar
            candles: raw_candles,                   // or heikin_ashi(&raw_candles)
            candle_volumes: volumes,
            series: overlays,
            brush_enabled: true,
            y_formatter: Some(ValueFormatter::new(|v| format!("${v:.1}"))),
            chart::Header {
                chart::Title {
                    description: Some("OHLC candlesticks with volume pane, SMA/EMA overlays & brush zoom".into()),
                    "OHLC Financial Candles"
                }
                chart::Legend {}
            }
            chart::Canvas {}
            chart::Tooltip {}
        }
    }
}"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_chart_kind_has_self_contained_snippet() {
        let all_kinds = [
            ChartKind::Area,
            ChartKind::StackedArea,
            ChartKind::StackedAreaExpanded,
            ChartKind::Line,
            ChartKind::Bar,
            ChartKind::StackedBar,
            ChartKind::HorizontalBar,
            ChartKind::DivergingBar,
            ChartKind::Waterfall,
            ChartKind::Pie,
            ChartKind::Donut,
            ChartKind::RadialBar,
            ChartKind::Scatter,
            ChartKind::Sparkline,
            ChartKind::Radar,
            ChartKind::Candlestick,
        ];
        for kind in all_kinds {
            let code = code_for_chart_kind(kind);
            assert!(
                code.contains("use adoreka_charts::prelude::*;"),
                "missing prelude import for {kind:?}"
            );
            assert!(
                code.contains("chart::Root"),
                "missing chart::Root for {kind:?}"
            );
            let expected_variant = format!("ChartKind::{kind:?}");
            assert!(
                code.contains(&expected_variant),
                "snippet for {kind:?} does not reference {expected_variant}"
            );
        }
    }
}
