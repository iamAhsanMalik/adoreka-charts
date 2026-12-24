//! Interactive Scales, Dual Axis, Brush/Zoom, Selection & Export Laboratory for `adoreka-charts`.
//! Live browser demos of `YScaleKind::log10`, `XScaleKind::Time` (with automatic sorting),
//! exact `ScaleDomain::fixed` plot-box clipping, dual Y-axes (`YAxisSide::Left/Right`),
//! interactive drag-to-zoom / brush range selection, `ReferenceLine`/`ReferenceBand`, custom
//! `ValueFormatter`, negative `StackedBar`, click-to-highlight selection, and pure-Rust
//! SVG / CSV / HiDPI Canvas2D PNG export.

use std::collections::BTreeSet;

use adoreka_charts::core::build_chart_scene;
use adoreka_charts::prelude::*;
use dioxus::prelude::*;
use dx_docs_kit::prelude::TocEntry;

pub const ENTERPRISE_LAB_TOC: &[TocEntry] = &[
    TocEntry {
        id: "ent-overview",
        label: "Scales & Export Lab",
    },
    TocEntry {
        id: "ent-log-overlays",
        label: "Log Scale & Overlays",
    },
    TocEntry {
        id: "ent-dual-brush",
        label: "Dual Y-Axis & Brush Zoom",
    },
    TocEntry {
        id: "ent-time-clip",
        label: "Time X-Axis & Clipping",
    },
    TocEntry {
        id: "ent-neg-stack",
        label: "Diverging StackedBar",
    },
    TocEntry {
        id: "ent-resilience",
        label: "Curves, NaN & OHLC Brush",
    },
    TocEntry {
        id: "ent-export",
        label: "SVG / CSV / PNG Export",
    },
];

fn log_latency_series() -> Vec<ChartSeries> {
    vec![
        ChartSeries::new(
            "Regional Revenue (MYR)",
            vec![
                DataPoint::new("Penang", 100.0),
                DataPoint::new("JB", 240.0),
                DataPoint::new("KL", 580.0),
                DataPoint::new("SG", 1_250.0),
            ],
        )
        .with_color("#818cf8"),
    ]
}

fn dual_axis_series() -> Vec<ChartSeries> {
    vec![
        ChartSeries::new(
            "GMV ($)",
            vec![
                DataPoint::new("Jan", 120_000.0),
                DataPoint::new("Feb", 165_000.0),
                DataPoint::new("Mar", 210_000.0),
                DataPoint::new("Apr", 195_000.0),
                DataPoint::new("May", 280_000.0),
                DataPoint::new("Jun", 345_000.0),
                DataPoint::new("Jul", 390_000.0),
                DataPoint::new("Aug", 440_000.0),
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
                DataPoint::new("Jul", 26.0),
                DataPoint::new("Aug", 28.5),
            ],
        )
        .with_color("#22c55e")
        .with_y_axis(YAxisSide::Right),
    ]
}

fn unsorted_time_series() -> Vec<ChartSeries> {
    vec![
        ChartSeries::new(
            "Active Sessions",
            vec![
                DataPoint::new("2026-01-20", 340.0),
                DataPoint::new("2026-01-01", 85.0),
                DataPoint::new("2026-01-12", 260.0),
                DataPoint::new("2026-01-05", 195.0),
            ],
        )
        .with_color("#38bdf8"),
    ]
}

fn diverging_stack_series() -> Vec<ChartSeries> {
    vec![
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
    ]
}

#[component]
fn BrushResetToolbar() -> Element {
    let mut chart = use_chart();
    let is_zoomed = chart.brush_range.read().is_some();
    rsx! {
        div { class: "toolbar",
            span { class: "doc-pill", "data-testid": "dual-brush-status",
                if is_zoomed {
                    "Zoomed (double-click or Reset)"
                } else {
                    "Drag horizontally to zoom"
                }
            }
            if is_zoomed {
                button {
                    r#type: "button",
                    class: "btn",
                    "data-testid": "dual-brush-reset",
                    onclick: move |_| chart.reset_zoom(),
                    "Reset Zoom"
                }
            }
        }
    }
}

#[component]
pub fn EnterpriseLabView() -> Element {
    let mut use_log = use_signal(|| true);
    let mut use_fixed_clip = use_signal(|| true);
    let mut selected_label = use_signal(|| None::<String>);
    let mut export_tab = use_signal(|| "svg");
    let mut png_data_url = use_signal(|| None::<String>);
    let mut curve_kind = use_signal(|| CurveKind::Step);
    let mut simulate_empty = use_signal(|| false);
    let mut indicator_mode = use_signal(|| TooltipIndicator::Dashed);

    let log_series = use_signal(log_latency_series);
    let dual_series = use_signal(dual_axis_series);
    let time_series = use_signal(unsorted_time_series);
    let stack_series = use_signal(diverging_stack_series);

    let is_log = *use_log.read();
    let is_clipped = *use_fixed_clip.read();
    let active_export = *export_tab.read();
    let cur_selected = selected_label.read().clone();
    let cur_png = png_data_url.read().clone();

    let y_scale = if is_log {
        YScaleKind::log10()
    } else {
        YScaleKind::Linear
    };
    let time_y_domain = if is_clipped {
        ScaleDomain::fixed(100.0, 280.0)
    } else {
        ScaleDomain::auto()
    };

    let rm_formatter = Some(ValueFormatter::new(|v| format!("RM{v:.0}")));
    let usd_formatter = Some(ValueFormatter::new(|v| {
        format!("${}", format_compact_number(v))
    }));
    let pct_formatter = Some(ValueFormatter::new(|v| format!("{v:.0}%")));

    let ref_lines = vec![
        ReferenceLine::new(500.0)
            .with_label("SLA 500")
            .with_color("#f59e0b"),
    ];
    let ref_bands = vec![
        ReferenceBand::new(200.0, 600.0)
            .with_label("Target Band")
            .with_color("#22c55e"),
    ];

    let export_scene = use_memo(move || {
        let cfg = SceneConfig::new(ChartKind::Bar)
            .with_y_scale(if *use_log.read() {
                YScaleKind::log10()
            } else {
                YScaleKind::Linear
            })
            .with_y_formatter(Some(ValueFormatter::new(|v| format!("RM{v:.0}"))))
            .with_reference_lines(vec![
                ReferenceLine::new(500.0)
                    .with_label("SLA 500")
                    .with_color("#f59e0b"),
            ]);
        build_chart_scene(&log_series.read(), &[], &BTreeSet::new(), &cfg)
    });

    let export_output = use_memo(move || {
        if *export_tab.read() == "svg" {
            export_scene.read().to_svg_string()
        } else {
            export_scene.read().to_csv_string()
        }
    });

    rsx! {
        article { class: "dx-doc-article",
            section { id: "ent-overview", class: "dx-component-header",
                span { class: "dx-kicker", "ENTERPRISE SCALES, DUAL AXIS, BRUSH & EXPORT" }
                h1 { class: "dx-h1", "Scales, Dual Y-Axis, Brush Zoom & Export Lab" }
                p { class: "dx-lead",
                    "Interactive browser showcase for logarithmic bars, dual Left/Right Y-axes, drag-to-zoom brush windows, monotonically sorted ISO-8601 Time X-axes, exact ScaleDomain::fixed clipping, diverging negative StackedBars, click-to-highlight, and pure-Rust SVG/CSV/PNG export."
                }
            }

            section { id: "ent-log-overlays", class: "dx-doc-section",
                h2 { class: "dx-h2", "Log Scale, Reference Overlays, Formatter & Click-to-Highlight" }
                div { class: "toolbar",
                    button {
                        r#type: "button",
                        class: "btn",
                        "data-testid": "enterprise-toggle-log",
                        "aria-pressed": if is_log { "true" } else { "false" },
                        onclick: move |_| {
                            let cur = *use_log.read();
                            use_log.set(!cur);
                        },
                        if is_log { "Y-Scale: Log10" } else { "Y-Scale: Linear" }
                    }
                    span {
                        class: "doc-pill",
                        "data-testid": "enterprise-selected-label",
                        if let Some(ref lbl) = cur_selected {
                            "Selected: {lbl}"
                        } else {
                            "Click any bar to highlight"
                        }
                    }
                }
                chart::Root {
                    kind: ChartKind::Bar,
                    series: log_series,
                    y_scale: y_scale,
                    y_formatter: rm_formatter,
                    reference_lines: ref_lines,
                    reference_bands: ref_bands,
                    on_select: Some(EventHandler::new(move |evt: ChartSelectEvent| {
                        selected_label.set(evt.label);
                    })),
                    tooltip_mode: TooltipMode::Pinned,
                    chart::Header {
                        chart::Title {
                            description: Some("One-decade log baseline floor keeps the smallest bar visible; click any bar to lock highlight".to_string()),
                            "MYR Revenue by Hub (Log10 + SLA Overlay)"
                        }
                        chart::Legend {}
                    }
                    chart::Canvas { aria_label: Some("Log scale revenue bar chart".to_string()) }
                    chart::Tooltip {}
                }
            }

            section { id: "ent-dual-brush", class: "dx-doc-section",
                h2 { class: "dx-h2", "Dual Y-Axis (Left $ / Right %) & Interactive Brush Zoom" }
                chart::Root {
                    kind: ChartKind::Line,
                    series: dual_series,
                    brush_enabled: true,
                    show_dots: true,
                    y_formatter: usd_formatter,
                    y2_formatter: pct_formatter,
                    tooltip_mode: TooltipMode::Pinned,
                    chart::Header {
                        chart::Title {
                            description: Some("GMV scales on the left ($) axis while Net Margin scales independently on the right (%) axis. Drag horizontally to zoom.".to_string()),
                            "GMV ($) vs Net Margin (%) — Dual Axis + Brush"
                        }
                        chart::Legend {}
                    }
                    BrushResetToolbar {}
                    chart::Canvas { aria_label: Some("Dual Y-axis line chart with interactive brush zoom".to_string()) }
                    chart::Tooltip {}
                }
            }

            section { id: "ent-time-clip", class: "dx-doc-section",
                h2 { class: "dx-h2", "Time X-Axis (Unsorted ISO-8601) & Fixed-Domain Clipping" }
                div { class: "toolbar",
                    button {
                        r#type: "button",
                        class: "btn",
                        "data-testid": "enterprise-toggle-clip",
                        "aria-pressed": if is_clipped { "true" } else { "false" },
                        onclick: move |_| {
                            let cur = *use_fixed_clip.read();
                            use_fixed_clip.set(!cur);
                        },
                        if is_clipped {
                            "Y-Domain: Fixed [100..280] (Clipped)"
                        } else {
                            "Y-Domain: Auto"
                        }
                    }
                }
                chart::Root {
                    kind: ChartKind::Area,
                    x_scale: XScaleKind::Time,
                    y_domain: time_y_domain,
                    series: time_series,
                    show_dots: true,
                    tooltip_mode: TooltipMode::Pinned,
                    chart::Header {
                        chart::Title {
                            description: Some("Input points are intentionally unsorted; cartesian.rs sorts monotonically and clips marks to plot_box".to_string()),
                            "Daily Active Sessions (Time Scale)"
                        }
                    }
                    chart::Canvas { aria_label: Some("Time series area chart with fixed domain clipping".to_string()) }
                    chart::Tooltip {}
                }
            }

            section { id: "ent-neg-stack", class: "dx-doc-section",
                h2 { class: "dx-h2", "Diverging Negative StackedBar" }
                chart::Root {
                    kind: ChartKind::StackedBar,
                    series: stack_series,
                    tooltip_mode: TooltipMode::Pinned,
                    chart::Header {
                        chart::Title {
                            description: Some("Positive series stack upward from 0 while Refunds & Churn stack downward below 0".to_string()),
                            "Quarterly Net Revenue vs Churn Stack"
                        }
                        chart::Legend {}
                    }
                    chart::Canvas { aria_label: Some("Diverging negative stacked bar chart".to_string()) }
                    chart::Tooltip {}
                }
            }

            section { id: "ent-resilience", class: "dx-doc-section",
                h2 { class: "dx-h2", "Curves (Step / Linear / Monotone), NaN Gaps & Candlestick Brush" }
                p { class: "dx-p", "Verify CurveKind::Step, f64::NAN outage gap preservation, graceful empty-data handling, TooltipIndicator styles, and drag-to-zoom brushing on OHLC candlesticks." }
                div { class: "wm-demo-toolbar",
                    for (ck, lbl) in [
                        (CurveKind::Step, "Curve: Step"),
                        (CurveKind::Linear, "Curve: Linear"),
                        (CurveKind::Monotone, "Curve: Monotone"),
                    ] {
                        button {
                            key: "ck-{lbl}",
                            r#type: "button",
                            class: "btn",
                            "aria-pressed": if *curve_kind.read() == ck { "true" } else { "false" },
                            onclick: move |_| curve_kind.set(ck),
                            "{lbl}"
                        }
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if *simulate_empty.read() { "true" } else { "false" },
                        onclick: move |_| {
                            let cur = *simulate_empty.read();
                            simulate_empty.set(!cur);
                        },
                        if *simulate_empty.read() { "Data: Empty State" } else { "Data: With NaN Gap" }
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        onclick: move |_| {
                            let next = match *indicator_mode.read() {
                                TooltipIndicator::Dot => TooltipIndicator::Line,
                                TooltipIndicator::Line => TooltipIndicator::Dashed,
                                _ => TooltipIndicator::Dot,
                            };
                            indicator_mode.set(next);
                        },
                        "Indicator: {indicator_mode.read():?}"
                    }
                }
                {
                    let outage_series = if *simulate_empty.read() {
                        Vec::new()
                    } else {
                        vec![
                            ChartSeries::new(
                                "API Availability (%)",
                                vec![
                                    DataPoint::new("00:00", 99.9),
                                    DataPoint::new("04:00", 99.8),
                                    DataPoint::new("08:00", f64::NAN),
                                    DataPoint::new("12:00", 99.4),
                                    DataPoint::new("16:00", 99.7),
                                    DataPoint::new("20:00", 99.95),
                                ],
                            )
                            .with_color("#22c55e"),
                        ]
                    };
                    let ohlc_brush_candles: Vec<Candle> = (1..=14)
                        .map(|d| {
                            let base = 140.0 + (d as f64) * 3.2;
                            let delta = if d % 3 == 0 { -6.0 } else { 5.5 };
                            Candle::new(
                                format!("D{d:02}"),
                                base,
                                base + 9.0,
                                base - 8.0,
                                base + delta,
                            )
                        })
                        .collect();
                    rsx! {
                        div { class: "grid-2",
                            chart::Root {
                                kind: ChartKind::Line,
                                series: outage_series,
                                curve: *curve_kind.read(),
                                tooltip_indicator: *indicator_mode.read(),
                                show_dots: true,
                                chart::Header {
                                    chart::Title {
                                        description: Some("08:00 contains f64::NAN — curve splits cleanly without connecting across missing telemetry".to_string()),
                                        "Telemetry Step/NaN Resilience"
                                    }
                                }
                                chart::Canvas {}
                                chart::Tooltip {}
                            }
                            chart::Root {
                                kind: ChartKind::Candlestick,
                                candles: ohlc_brush_candles,
                                brush_enabled: true,
                                chart::Header {
                                    chart::Title {
                                        description: Some("Drag across candles to brush-zoom; double-click to reset".to_string()),
                                        "OHLC Candlestick with Brush Zoom"
                                    }
                                }
                                chart::Canvas {}
                                chart::Tooltip {}
                            }
                        }
                    }
                }
            }

            section { id: "ent-export", class: "dx-doc-section",
                h2 { class: "dx-h2", "Standalone Pure-Rust SVG, CSV & HiDPI PNG Export" }
                div { class: "toolbar",
                    button {
                        r#type: "button",
                        class: "btn",
                        "data-testid": "enterprise-export-svg",
                        "aria-pressed": if active_export == "svg" { "true" } else { "false" },
                        onclick: move |_| export_tab.set("svg"),
                        "SVG Output"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "data-testid": "enterprise-export-csv",
                        "aria-pressed": if active_export == "csv" { "true" } else { "false" },
                        onclick: move |_| export_tab.set("csv"),
                        "CSV Output"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "data-testid": "enterprise-export-png",
                        onclick: move |_| {
                            let sc = export_scene.read();
                            png_data_url.set(export_scene_to_png_data_url(&sc, 2.0));
                        },
                        "Generate 2x PNG"
                    }
                    if let Some(ref url) = cur_png {
                        a {
                            class: "btn btn--primary",
                            href: "{url}",
                            download: "dioxus-chart.png",
                            "data-testid": "enterprise-download-png",
                            "Download PNG"
                        }
                    }
                }
                if let Some(ref url) = cur_png {
                    img {
                        src: "{url}",
                        alt: "Exported HiDPI PNG chart preview",
                        "data-testid": "enterprise-png-preview",
                        style: "max-width:100%;border:1px solid var(--dx-border);border-radius:10px;",
                    }
                }
                pre { class: "code-block", "data-testid": "enterprise-export-output",
                    code { "{export_output}" }
                }
            }
        }
    }
}
