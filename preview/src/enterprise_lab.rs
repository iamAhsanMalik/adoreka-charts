//! Interactive Scales, Selection & Export Laboratory for `dioxus-ui-charts`.
//! Live browser demos of `YScaleKind::log10`, `XScaleKind::Time` (with automatic sorting),
//! exact `ScaleDomain::fixed` plot-box clipping, `ReferenceLine`/`ReferenceBand`, custom
//! `ValueFormatter`, negative `StackedBar`, click-to-highlight selection, and pure-Rust
//! `SceneIr::to_svg_string()` / `to_csv_string()` export.

use std::collections::BTreeSet;

use dioxus::prelude::*;
use dioxus_ui_charts::core::build_chart_scene;
use dioxus_ui_charts::prelude::*;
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
        id: "ent-time-clip",
        label: "Time X-Axis & Clipping",
    },
    TocEntry {
        id: "ent-neg-stack",
        label: "Diverging StackedBar",
    },
    TocEntry {
        id: "ent-export",
        label: "Pure-Rust SVG / CSV",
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
pub fn EnterpriseLabView() -> Element {
    let mut use_log = use_signal(|| true);
    let mut use_fixed_clip = use_signal(|| true);
    let mut selected_label = use_signal(|| None::<String>);
    let mut export_tab = use_signal(|| "svg");

    let log_series = use_signal(log_latency_series);
    let time_series = use_signal(unsorted_time_series);
    let stack_series = use_signal(diverging_stack_series);

    let is_log = *use_log.read();
    let is_clipped = *use_fixed_clip.read();
    let active_export = *export_tab.read();
    let cur_selected = selected_label.read().clone();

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
        let cfg = SceneConfig {
            kind: ChartKind::Bar,
            y_scale: if *use_log.read() {
                YScaleKind::log10()
            } else {
                YScaleKind::Linear
            },
            y_formatter: Some(ValueFormatter::new(|v| format!("RM{v:.0}"))),
            reference_lines: vec![
                ReferenceLine::new(500.0)
                    .with_label("SLA 500")
                    .with_color("#f59e0b"),
            ],
            ..SceneConfig::default()
        };
        build_chart_scene(&log_series.read(), &[], &BTreeSet::new(), &cfg)
    });

    let export_output = if active_export == "svg" {
        export_scene.read().to_svg_string()
    } else {
        export_scene.read().to_csv_string()
    };

    rsx! {
        article { class: "dx-doc-article",
            section { id: "ent-overview", class: "dx-component-header",
                span { class: "dx-kicker", "ENTERPRISE SCALES, SELECTION & EXPORT" }
                h1 { class: "dx-h1", "Scales, Overlays & Pure-Rust Export Lab" }
                p { class: "dx-lead",
                    "Interactive browser showcase for logarithmic bars, monotonically sorted ISO-8601 Time X-axes, exact ScaleDomain::fixed clipping, diverging negative StackedBars, click-to-highlight selection, and standalone SVG/CSV export."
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

            section { id: "ent-export", class: "dx-doc-section",
                h2 { class: "dx-h2", "Standalone Pure-Rust SVG & CSV Export" }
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
                }
                pre { class: "code-block", "data-testid": "enterprise-export-output",
                    code { "{export_output}" }
                }
            }
        }
    }
}
