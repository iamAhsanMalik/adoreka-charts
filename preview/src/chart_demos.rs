//! Flagship, use-case-driven interactive demos for all 16 `ChartKind` variants.
//! Used inside `ChartCategoryView` (`preview/src/docs_views.rs`) so every chart category
//! showcases real-world dashboard workflows, domain-appropriate datasets, and interactive controls.

use adoreka_charts::prelude::*;
use dioxus::prelude::*;

/// Helper button inside `chart::Root` to reset active brush zoom via `use_chart().reset_zoom()`.
#[component]
fn BrushResetButton(mut range_label: Signal<Option<String>>) -> Element {
    let mut ctx = use_chart();
    let is_zoomed = ctx.brush_range.read().is_some();
    rsx! {
        if is_zoomed {
            button {
                r#type: "button",
                class: "btn",
                onclick: move |_| {
                    ctx.reset_zoom();
                    range_label.set(None);
                },
                "Reset Zoom"
            }
        }
    }
}

/// Dispatcher rendering the flagship interactive demo for any of the 16 `ChartKind`s.
#[component]
pub fn FlagshipChartDemo(kind: ChartKind, show_values: bool, show_callouts: bool) -> Element {
    match kind {
        ChartKind::Line => rsx! { LineFlagshipDemo { show_values, show_callouts } },
        ChartKind::Area => rsx! { AreaFlagshipDemo { show_values, show_callouts } },
        ChartKind::StackedArea => rsx! { StackedAreaFlagshipDemo { show_values, show_callouts } },
        ChartKind::StackedAreaExpanded => {
            rsx! { StackedAreaExpandedFlagshipDemo { show_values, show_callouts } }
        }
        ChartKind::Bar => rsx! { BarFlagshipDemo { show_values, show_callouts } },
        ChartKind::HorizontalBar => rsx! { HorizontalBarFlagshipDemo { show_values } },
        ChartKind::StackedBar => rsx! { StackedBarFlagshipDemo { show_values, show_callouts } },
        ChartKind::DivergingBar => rsx! { DivergingBarFlagshipDemo { show_values, show_callouts } },
        ChartKind::Scatter => rsx! { ScatterFlagshipDemo { show_values } },
        ChartKind::Radar => rsx! { RadarFlagshipDemo { show_values } },
        ChartKind::Pie => rsx! { PieFlagshipDemo { show_values } },
        ChartKind::Donut => rsx! { DonutFlagshipDemo { show_values } },
        ChartKind::RadialBar => rsx! { RadialBarFlagshipDemo { show_values } },
        ChartKind::Sparkline => rsx! { SparklineFlagshipDemo {} },
        ChartKind::Waterfall => rsx! { WaterfallFlagshipDemo { show_values } },
        ChartKind::Candlestick | _ => rsx! { CandlestickFlagshipDemo { show_values } },
    }
}

/// 1. `Line` — API SLA & Revenue Telemetry Monitor (Dual Y-Axis, Brush Zoom, Curve, NaN Gap, SLA Line).
#[component]
fn LineFlagshipDemo(show_values: bool, show_callouts: bool) -> Element {
    let mut curve = use_signal(|| CurveKind::Monotone);
    let mut show_dots = use_signal(|| true);
    let mut inject_gap = use_signal(|| false);
    let mut show_sla = use_signal(|| true);
    let mut indicator = use_signal(|| TooltipIndicator::Dot);
    let mut brush_readout = use_signal(|| None::<String>);
    let mut selected_kpi = use_signal(|| None::<String>);

    let active_curve = *curve.read();
    let dots_on = *show_dots.read();
    let gap_on = *inject_gap.read();
    let sla_on = *show_sla.read();
    let ind = *indicator.read();

    let series = vec![
        ChartSeries::new(
            "GMV ($k)",
            vec![
                DataPoint::new("Jan", 118.0),
                DataPoint::new("Feb", 132.0),
                DataPoint::new("Mar", 149.0),
                DataPoint::new("Apr", if gap_on { f64::NAN } else { 144.0 }),
                DataPoint::new("May", 168.0),
                DataPoint::new("Jun", 192.0),
                DataPoint::new("Jul", 214.0),
                DataPoint::new("Aug", 205.0),
                DataPoint::new("Sep", 236.0),
                DataPoint::new("Oct", 258.0),
            ],
        )
        .with_color("#6366f1")
        .with_y_axis(YAxisSide::Left),
        ChartSeries::new(
            "Net Margin (%)",
            vec![
                DataPoint::new("Jan", 24.2),
                DataPoint::new("Feb", 25.8),
                DataPoint::new("Mar", 27.1),
                DataPoint::new("Apr", 26.4),
                DataPoint::new("May", 28.9),
                DataPoint::new("Jun", 30.2),
                DataPoint::new("Jul", 31.4),
                DataPoint::new("Aug", 29.8),
                DataPoint::new("Sep", 32.5),
                DataPoint::new("Oct", 33.8),
            ],
        )
        .with_color("#22c55e")
        .with_y_axis(YAxisSide::Right),
    ];

    let ref_lines = if sla_on {
        vec![
            ReferenceLine::new(200.0)
                .with_label("GMV Target $200k")
                .with_color("#f59e0b"),
        ]
    } else {
        Vec::new()
    };

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills", role: "group", "aria-label": "Line curve and telemetry options",
                    for (c, lbl) in [
                        (CurveKind::Monotone, "Monotone"),
                        (CurveKind::Linear, "Linear"),
                        (CurveKind::Step, "Step"),
                    ] {
                        button {
                            key: "ln-c-{lbl}",
                            r#type: "button",
                            class: "btn",
                            "aria-pressed": if active_curve == c { "true" } else { "false" },
                            onclick: move |_| curve.set(c),
                            "{lbl}"
                        }
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if dots_on { "true" } else { "false" },
                        onclick: move |_| show_dots.set(!dots_on),
                        "Dots"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if gap_on { "true" } else { "false" },
                        onclick: move |_| inject_gap.set(!gap_on),
                        "NaN Outage Gap"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if sla_on { "true" } else { "false" },
                        onclick: move |_| show_sla.set(!sla_on),
                        "Target Line"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        onclick: move |_| {
                            indicator.set(match ind {
                                TooltipIndicator::Dot => TooltipIndicator::Line,
                                TooltipIndicator::Line => TooltipIndicator::Dashed,
                                TooltipIndicator::Dashed => TooltipIndicator::Dot,
                                _ => TooltipIndicator::Dot,
                            });
                        },
                        "Indicator: {ind.as_str()}"
                    }
                }
                if let Some(kpi) = selected_kpi.read().clone() {
                    span { class: "chart-demo-kpi", "{kpi}" }
                } else if let Some(br) = brush_readout.read().clone() {
                    span { class: "chart-demo-kpi", "{br}" }
                } else {
                    span { class: "wm-demo-hint", "Drag across canvas to brush-zoom · Click a point to pin" }
                }
            }
            chart::Root {
                kind: ChartKind::Line,
                series,
                curve: active_curve,
                show_dots: dots_on,
                show_values,
                show_callouts,
                brush_enabled: true,
                tooltip_indicator: ind,
                tooltip_mode: TooltipMode::Pinned,
                reference_lines: ref_lines,
                y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}k"))),
                y2_formatter: Some(ValueFormatter::new(|v| format!("{v:.1}%"))),
                on_brush: move |evt: ChartBrushEvent| {
                    if let Some((lo, hi)) = evt.range {
                        let lo_lbl = evt.start_label.as_deref().unwrap_or("Start");
                        let hi_lbl = evt.end_label.as_deref().unwrap_or("End");
                        brush_readout.set(Some(format!(
                            "Zoomed: {lo_lbl} → {hi_lbl} ({} pts)",
                            hi.saturating_sub(lo) + 1
                        )));
                    } else {
                        brush_readout.set(None);
                    }
                },
                on_select: move |evt: ChartSelectEvent| {
                    selected_kpi.set(evt.label.map(|lbl| format!("Selected bucket: {lbl}")));
                },
                chart::Header {
                    chart::Title {
                        description: Some("Dual Y-axis GMV vs Net Margin with brush zoom & NaN gap splitting".to_string()),
                        "Revenue & Margin Telemetry"
                    }
                    BrushResetButton { range_label: brush_readout }
                }
                chart::Legend {}
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

/// 2. `Area` — Live Traffic & Demand Forecast (`XScaleKind::Time`, Target Band, Domain Clip, Brush).
#[component]
fn AreaFlagshipDemo(show_values: bool, show_callouts: bool) -> Element {
    let mut use_time = use_signal(|| true);
    let mut clip_domain = use_signal(|| false);
    let mut show_band = use_signal(|| true);
    let mut curve = use_signal(|| CurveKind::Monotone);
    let mut brush_readout = use_signal(|| None::<String>);

    let time_on = *use_time.read();
    let clip_on = *clip_domain.read();
    let band_on = *show_band.read();
    let active_curve = *curve.read();

    let series = vec![
        ChartSeries::new(
            "In-Store Orders / Hr",
            vec![
                DataPoint::new("2026-10-01", 84.0),
                DataPoint::new("2026-10-04", 126.0),
                DataPoint::new("2026-10-02", 96.0),
                DataPoint::new("2026-10-06", 174.0),
                DataPoint::new("2026-10-03", 112.0),
                DataPoint::new("2026-10-08", 218.0),
                DataPoint::new("2026-10-05", 158.0),
                DataPoint::new("2026-10-10", 196.0),
            ],
        )
        .with_color("#38bdf8"),
        ChartSeries::new(
            "Pickup & Delivery / Hr",
            vec![
                DataPoint::new("2026-10-01", 42.0),
                DataPoint::new("2026-10-04", 68.0),
                DataPoint::new("2026-10-02", 54.0),
                DataPoint::new("2026-10-06", 94.0),
                DataPoint::new("2026-10-03", 61.0),
                DataPoint::new("2026-10-08", 122.0),
                DataPoint::new("2026-10-05", 82.0),
                DataPoint::new("2026-10-10", 109.0),
            ],
        )
        .with_color("#818cf8"),
    ];

    let bands = if band_on {
        vec![
            ReferenceBand::new(120.0, 180.0)
                .with_label("Optimal Load Corridor")
                .with_color("#22c55e"),
        ]
    } else {
        Vec::new()
    };

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills", role: "group", "aria-label": "Area chart options",
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if time_on { "true" } else { "false" },
                        onclick: move |_| use_time.set(!time_on),
                        if time_on { "X Scale: Time (ISO)" } else { "X Scale: Category" }
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if band_on { "true" } else { "false" },
                        onclick: move |_| show_band.set(!band_on),
                        "Target Band"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if clip_on { "true" } else { "false" },
                        onclick: move |_| clip_domain.set(!clip_on),
                        if clip_on { "Domain: Fixed [0, 160]" } else { "Domain: Auto" }
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        onclick: move |_| {
                            curve.set(match active_curve {
                                CurveKind::Monotone => CurveKind::Step,
                                CurveKind::Step => CurveKind::Linear,
                                _ => CurveKind::Monotone,
                            });
                        },
                        "Curve: {active_curve:?}"
                    }
                }
                if let Some(br) = brush_readout.read().clone() {
                    span { class: "chart-demo-kpi", "{br}" }
                } else {
                    span { class: "wm-demo-hint", "Unsorted ISO dates auto-sort in Time mode · Drag to zoom" }
                }
            }
            chart::Root {
                kind: ChartKind::Area,
                series,
                x_scale: if time_on { XScaleKind::Time } else { XScaleKind::Category },
                y_domain: if clip_on { ScaleDomain::fixed(0.0, 160.0) } else { ScaleDomain::auto() },
                curve: active_curve,
                show_values,
                show_callouts,
                brush_enabled: true,
                reference_bands: bands,
                on_brush: move |evt: ChartBrushEvent| {
                    if let (Some(lo), Some(hi)) = (evt.start_label, evt.end_label) {
                        brush_readout.set(Some(format!("Window: {lo} → {hi}")));
                    } else {
                        brush_readout.set(None);
                    }
                },
                chart::Header {
                    chart::Title {
                        description: Some("Checkout demand throughput with time-scale sorting & operating corridor".to_string()),
                        "Live Checkout Throughput"
                    }
                    BrushResetButton { range_label: brush_readout }
                }
                chart::Legend {}
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

/// 3. `StackedArea` — Multi-Tenant SaaS MRR Composition (6M / 12M switcher, Brush, Tooltip Total).
#[component]
fn StackedAreaFlagshipDemo(show_values: bool, show_callouts: bool) -> Element {
    let mut full_year = use_signal(|| true);
    let mut show_total = use_signal(|| true);
    let mut brush_readout = use_signal(|| None::<String>);

    let is_12m = *full_year.read();
    let tot_on = *show_total.read();

    let months = if is_12m {
        vec![
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ]
    } else {
        vec!["Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
    };
    let ent_vals = [
        42.0, 48.0, 55.0, 62.0, 71.0, 82.0, 91.0, 102.0, 114.0, 128.0, 141.0, 158.0,
    ];
    let grw_vals = [
        28.0, 31.0, 34.0, 39.0, 44.0, 49.0, 54.0, 58.0, 64.0, 71.0, 76.0, 84.0,
    ];
    let str_vals = [
        14.0, 15.0, 16.0, 18.0, 19.0, 21.0, 22.0, 24.0, 25.0, 27.0, 29.0, 31.0,
    ];
    let offset = if is_12m { 0 } else { 6 };

    let series = vec![
        ChartSeries::new(
            "Enterprise",
            months
                .iter()
                .enumerate()
                .map(|(i, m)| DataPoint::new(*m, ent_vals[i + offset]))
                .collect(),
        )
        .with_color("#6366f1"),
        ChartSeries::new(
            "Growth",
            months
                .iter()
                .enumerate()
                .map(|(i, m)| DataPoint::new(*m, grw_vals[i + offset]))
                .collect(),
        )
        .with_color("#38bdf8"),
        ChartSeries::new(
            "Starter",
            months
                .iter()
                .enumerate()
                .map(|(i, m)| DataPoint::new(*m, str_vals[i + offset]))
                .collect(),
        )
        .with_color("#22c55e"),
    ];

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills",
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if !is_12m { "true" } else { "false" },
                        onclick: move |_| full_year.set(false),
                        "6M"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if is_12m { "true" } else { "false" },
                        onclick: move |_| full_year.set(true),
                        "12M"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if tot_on { "true" } else { "false" },
                        onclick: move |_| show_total.set(!tot_on),
                        if tot_on { "Tooltip Total: On" } else { "Tooltip Total: Off" }
                    }
                }
                if let Some(br) = brush_readout.read().clone() {
                    span { class: "chart-demo-kpi", "{br}" }
                } else {
                    span { class: "wm-demo-hint", "Click legend pills to isolate tiers · Drag to brush-zoom" }
                }
            }
            chart::Root {
                kind: ChartKind::StackedArea,
                series,
                show_values,
                show_callouts,
                show_tooltip_total: tot_on,
                brush_enabled: true,
                y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}k"))),
                on_brush: move |evt: ChartBrushEvent| {
                    if let (Some(lo), Some(hi)) = (evt.start_label, evt.end_label) {
                        brush_readout.set(Some(format!("Zoomed: {lo} → {hi}")));
                    } else {
                        brush_readout.set(None);
                    }
                },
                chart::Header {
                    chart::Title {
                        description: Some("Stacked MRR contribution across Enterprise, Growth, and Starter tiers".to_string()),
                        "Multi-Tenant MRR Composition"
                    }
                    BrushResetButton { range_label: brush_readout }
                }
                chart::Legend {}
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

/// 4. `StackedAreaExpanded` — 100% Channel Mix & Share Shift (Region switcher + click breakdown).
#[component]
fn StackedAreaExpandedFlagshipDemo(show_values: bool, show_callouts: bool) -> Element {
    let mut region = use_signal(|| "Global");
    let mut curve = use_signal(|| CurveKind::Monotone);
    let mut selected = use_signal(|| None::<String>);

    let active_reg = *region.read();
    let active_curve = *curve.read();

    let (web, mob, pos) = match active_reg {
        "APAC" => (
            [32.0, 30.0, 29.0, 27.0, 26.0, 24.0],
            [42.0, 45.0, 48.0, 51.0, 54.0, 57.0],
            [26.0, 25.0, 23.0, 22.0, 20.0, 19.0],
        ),
        "EMEA" => (
            [48.0, 47.0, 46.0, 45.0, 44.0, 43.0],
            [28.0, 30.0, 31.0, 33.0, 35.0, 37.0],
            [24.0, 23.0, 23.0, 22.0, 21.0, 20.0],
        ),
        _ => (
            [44.0, 41.0, 39.0, 36.0, 34.0, 32.0],
            [31.0, 35.0, 38.0, 42.0, 45.0, 48.0],
            [25.0, 24.0, 23.0, 22.0, 21.0, 20.0],
        ),
    };
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun"];
    let series = vec![
        ChartSeries::new(
            "Web Storefront",
            months
                .iter()
                .enumerate()
                .map(|(i, m)| DataPoint::new(*m, web[i]))
                .collect(),
        )
        .with_color("#6366f1"),
        ChartSeries::new(
            "Mobile App",
            months
                .iter()
                .enumerate()
                .map(|(i, m)| DataPoint::new(*m, mob[i]))
                .collect(),
        )
        .with_color("#22c55e"),
        ChartSeries::new(
            "In-Store POS",
            months
                .iter()
                .enumerate()
                .map(|(i, m)| DataPoint::new(*m, pos[i]))
                .collect(),
        )
        .with_color("#f59e0b"),
    ];

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills",
                    for reg in ["Global", "APAC", "EMEA"] {
                        button {
                            key: "sae-{reg}",
                            r#type: "button",
                            class: "btn",
                            "aria-pressed": if active_reg == reg { "true" } else { "false" },
                            onclick: move |_| region.set(reg),
                            "{reg}"
                        }
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        onclick: move |_| {
                            curve.set(if active_curve == CurveKind::Monotone {
                                CurveKind::Step
                            } else {
                                CurveKind::Monotone
                            });
                        },
                        if active_curve == CurveKind::Monotone { "Curve: Monotone" } else { "Curve: Step" }
                    }
                }
                if let Some(sel) = selected.read().clone() {
                    span { class: "chart-demo-kpi", "{sel}" }
                } else {
                    span { class: "wm-demo-hint", "Normalized to 100% — click any month to inspect mix" }
                }
            }
            chart::Root {
                kind: ChartKind::StackedAreaExpanded,
                series,
                curve: active_curve,
                show_values,
                show_callouts,
                show_tooltip_total: false,
                y_formatter: Some(ValueFormatter::new(|v| format!("{v:.0}%"))),
                on_select: move |evt: ChartSelectEvent| {
                    if let (Some(idx), Some(lbl)) = (evt.bucket_idx, evt.label)
                        && idx < 6
                    {
                        selected.set(Some(format!(
                            "{lbl} ({active_reg}): Web {:.0}% · Mobile {:.0}% · POS {:.0}%",
                            web[idx], mob[idx], pos[idx]
                        )));
                    } else {
                        selected.set(None);
                    }
                },
                chart::Header {
                    chart::Title {
                        description: Some("100% normalized omnichannel order share shift".to_string()),
                        "Channel Share Mix — {active_reg}"
                    }
                }
                chart::Legend {}
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

/// 5. `Bar` — Regional Hub Revenue vs SLA Target (`Linear` / `Log10`, `ReferenceLine`, `ReferenceBand`, `on_select`).
#[component]
fn BarFlagshipDemo(show_values: bool, show_callouts: bool) -> Element {
    let mut log_scale = use_signal(|| false);
    let mut show_sla = use_signal(|| true);
    let mut selected = use_signal(|| None::<String>);

    let is_log = *log_scale.read();
    let sla_on = *show_sla.read();

    let series = vec![
        ChartSeries::new(
            "Regional Revenue (MYR)",
            vec![
                DataPoint::new("Kuala Lumpur", 4_850.0),
                DataPoint::new("Penang", 1_420.0),
                DataPoint::new("Johor Bahru", 980.0),
                DataPoint::new("Kuching", 260.0),
                DataPoint::new("Kota Kinabalu", 140.0),
            ],
        )
        .with_color("#6366f1"),
    ];

    let ref_lines = if sla_on {
        vec![
            ReferenceLine::new(500.0)
                .with_label("SLA 500")
                .with_color("#ef4444"),
        ]
    } else {
        Vec::new()
    };
    let ref_bands = if sla_on {
        vec![
            ReferenceBand::new(800.0, 1_600.0)
                .with_label("Target Band")
                .with_color("#22c55e"),
        ]
    } else {
        Vec::new()
    };

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills",
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if is_log { "true" } else { "false" },
                        onclick: move |_| log_scale.set(!is_log),
                        if is_log { "Y Scale: Log10" } else { "Y Scale: Linear" }
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if sla_on { "true" } else { "false" },
                        onclick: move |_| show_sla.set(!sla_on),
                        "SLA & Target Band"
                    }
                }
                if let Some(sel) = selected.read().clone() {
                    span { class: "chart-demo-kpi", "{sel}" }
                } else {
                    span { class: "wm-demo-hint", "Toggle Log10 to inspect smaller hubs · Click any bar" }
                }
            }
            chart::Root {
                kind: ChartKind::Bar,
                series,
                y_scale: if is_log { YScaleKind::log10() } else { YScaleKind::Linear },
                y_formatter: Some(ValueFormatter::new(|v| format!("RM{}", format_compact_number(v)))),
                reference_lines: ref_lines,
                reference_bands: ref_bands,
                show_values,
                show_callouts,
                tooltip_mode: TooltipMode::Pinned,
                on_select: move |evt: ChartSelectEvent| {
                    let hub_vals = [4_850.0, 1_420.0, 980.0, 260.0, 140.0];
                    if let (Some(idx), Some(lbl)) = (evt.bucket_idx, evt.label)
                        && let Some(&v) = hub_vals.get(idx)
                    {
                        selected.set(Some(format!("{lbl}: RM{} (vs SLA RM500)", format_number(v))));
                    } else {
                        selected.set(None);
                    }
                },
                chart::Header {
                    chart::Title {
                        description: Some("Skewed regional hub revenue with Log10 toggle & SLA reference overlays".to_string()),
                        "Regional Hub Revenue (MYR)"
                    }
                }
                chart::Legend { show_single_series: true }
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

/// 6. `HorizontalBar` — Enterprise Tenant Leaderboard (Metric switcher + Desc/Asc sort + click readout).
#[component]
fn HorizontalBarFlagshipDemo(show_values: bool) -> Element {
    let mut metric = use_signal(|| "ARR ($k)");
    let mut descending = use_signal(|| true);
    let mut selected = use_signal(|| None::<String>);

    let active_metric = *metric.read();
    let is_desc = *descending.read();

    let mut rows: Vec<(&'static str, f64)> = match active_metric {
        "Customers" => vec![
            ("Adoreka Mart KL", 18_420.0),
            ("Selfima Creators", 14_150.0),
            ("Nusantara Retail", 9_840.0),
            ("Penang Grocer Co", 6_320.0),
            ("Borneo Express", 4_190.0),
        ],
        "Orders / Mo" => vec![
            ("Adoreka Mart KL", 92_400.0),
            ("Nusantara Retail", 64_100.0),
            ("Selfima Creators", 41_800.0),
            ("Penang Grocer Co", 33_500.0),
            ("Borneo Express", 22_900.0),
        ],
        _ => vec![
            ("Adoreka Mart KL", 640.0),
            ("Selfima Creators", 510.0),
            ("Nusantara Retail", 385.0),
            ("Penang Grocer Co", 245.0),
            ("Borneo Express", 168.0),
        ],
    };
    rows.sort_by(|a, b| {
        if is_desc {
            b.1.total_cmp(&a.1)
        } else {
            a.1.total_cmp(&b.1)
        }
    });

    let row_vals: Vec<f64> = rows.iter().map(|(_, v)| *v).collect();
    let series = vec![
        ChartSeries::new(
            active_metric,
            rows.into_iter()
                .map(|(k, v)| DataPoint::new(k, v))
                .collect(),
        )
        .with_color("#38bdf8"),
    ];

    let fmt = if active_metric == "ARR ($k)" {
        Some(ValueFormatter::new(|v| format!("${v:.0}k")))
    } else {
        Some(ValueFormatter::new(format_compact_number))
    };

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills",
                    for m in ["ARR ($k)", "Customers", "Orders / Mo"] {
                        button {
                            key: "hbar-{m}",
                            r#type: "button",
                            class: "btn",
                            "aria-pressed": if active_metric == m { "true" } else { "false" },
                            onclick: move |_| metric.set(m),
                            "{m}"
                        }
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        onclick: move |_| descending.set(!is_desc),
                        if is_desc { "Sort: High → Low" } else { "Sort: Low → High" }
                    }
                }
                if let Some(sel) = selected.read().clone() {
                    span { class: "chart-demo-kpi", "{sel}" }
                }
            }
            chart::Root {
                kind: ChartKind::HorizontalBar,
                series,
                show_values,
                y_formatter: fmt,
                on_select: move |evt: ChartSelectEvent| {
                    if let (Some(idx), Some(lbl)) = (evt.bucket_idx, evt.label)
                        && let Some(&v) = row_vals.get(idx)
                    {
                        selected.set(Some(format!("{lbl} · {active_metric}: {}", format_number(v))));
                    } else {
                        selected.set(None);
                    }
                },
                chart::Header {
                    chart::Title {
                        description: Some("Long-label tenant ranking with live metric switching and sorting".to_string()),
                        "Enterprise Tenant Leaderboard"
                    }
                }
                chart::Legend { show_single_series: true }
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

/// 7. `StackedBar` — Quarterly Revenue vs Refunds & Churn (Diverging negative stack toggle + net readout).
#[component]
fn StackedBarFlagshipDemo(show_values: bool, show_callouts: bool) -> Element {
    let mut include_churn = use_signal(|| true);
    let mut selected = use_signal(|| None::<String>);

    let churn_on = *include_churn.read();
    let mut series = vec![
        ChartSeries::new(
            "Subscriptions",
            vec![
                DataPoint::new("Q1", 420.0),
                DataPoint::new("Q2", 485.0),
                DataPoint::new("Q3", 530.0),
                DataPoint::new("Q4", 615.0),
            ],
        )
        .with_color("#6366f1"),
        ChartSeries::new(
            "Expansion",
            vec![
                DataPoint::new("Q1", 110.0),
                DataPoint::new("Q2", 140.0),
                DataPoint::new("Q3", 165.0),
                DataPoint::new("Q4", 210.0),
            ],
        )
        .with_color("#22c55e"),
    ];
    if churn_on {
        series.push(
            ChartSeries::new(
                "Refunds & Churn",
                vec![
                    DataPoint::new("Q1", -68.0),
                    DataPoint::new("Q2", -94.0),
                    DataPoint::new("Q3", -72.0),
                    DataPoint::new("Q4", -85.0),
                ],
            )
            .with_color("#ef4444"),
        );
    }

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills",
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if churn_on { "true" } else { "false" },
                        onclick: move |_| include_churn.set(!churn_on),
                        if churn_on { "Refunds & Churn: Shown" } else { "Refunds & Churn: Hidden" }
                    }
                }
                if let Some(sel) = selected.read().clone() {
                    span { class: "chart-demo-kpi", "{sel}" }
                } else {
                    span { class: "wm-demo-hint", "Positive revenue stacks up, negative churn stacks down · Click a quarter" }
                }
            }
            chart::Root {
                kind: ChartKind::StackedBar,
                series,
                show_values,
                show_callouts,
                y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}k"))),
                on_select: move |evt: ChartSelectEvent| {
                    let subs = [420.0, 485.0, 530.0, 615.0];
                    let exp = [110.0, 140.0, 165.0, 210.0];
                    let churn = [-68.0, -94.0, -72.0, -85.0];
                    if let (Some(idx), Some(lbl)) = (evt.bucket_idx, evt.label)
                        && idx < 4
                    {
                        let net = subs[idx] + exp[idx] + if churn_on { churn[idx] } else { 0.0 };
                        selected.set(Some(format!("{lbl} Net Revenue: ${net:.0}k")));
                    } else {
                        selected.set(None);
                    }
                },
                chart::Header {
                    chart::Title {
                        description: Some("Diverging positive/negative stacked bars for net quarterly revenue".to_string()),
                        "Quarterly Revenue vs Churn"
                    }
                }
                chart::Legend {}
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

/// 8. `DivergingBar` — Monthly Budget / Cashflow Variance (Actual / Forecast / Stress Test).
#[component]
fn DivergingBarFlagshipDemo(show_values: bool, show_callouts: bool) -> Element {
    let mut scenario = use_signal(|| "Actual");
    let mut selected = use_signal(|| None::<String>);
    let active = *scenario.read();

    let vals = match active {
        "Forecast" => [48.0, 22.0, -14.0, 64.0, 38.0, -18.0, 72.0, 88.0],
        "Stress Test" => [18.0, -42.0, -68.0, -12.0, 24.0, -36.0, 15.0, 42.0],
        _ => [54.0, -28.0, 36.0, 74.0, -19.0, 44.0, 62.0, 84.0],
    };
    let periods = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug"];
    let series = vec![
        ChartSeries::new(
            format!("Net Variance ({active})"),
            periods
                .iter()
                .enumerate()
                .map(|(i, p)| DataPoint::new(*p, vals[i]))
                .collect(),
        )
        .with_color("#22c55e"),
    ];

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills",
                    for sc in ["Actual", "Forecast", "Stress Test"] {
                        button {
                            key: "div-{sc}",
                            r#type: "button",
                            class: "btn",
                            "aria-pressed": if active == sc { "true" } else { "false" },
                            onclick: move |_| scenario.set(sc),
                            "{sc}"
                        }
                    }
                }
                if let Some(sel) = selected.read().clone() {
                    span { class: "chart-demo-kpi", "{sel}" }
                }
            }
            chart::Root {
                kind: ChartKind::DivergingBar,
                series,
                show_values,
                show_callouts,
                y_formatter: Some(ValueFormatter::new(|v| {
                    if v > 0.0 { format!("+${v:.0}k") } else if v < 0.0 { format!("-${:.0}k", v.abs()) } else { "$0".to_string() }
                })),
                on_select: move |evt: ChartSelectEvent| {
                    if let (Some(idx), Some(lbl)) = (evt.bucket_idx, evt.label)
                        && let Some(&v) = vals.get(idx)
                    {
                        selected.set(Some(format!("{lbl} ({active}): {v:+.0}k")));
                    } else {
                        selected.set(None);
                    }
                },
                chart::Header {
                    chart::Title {
                        description: Some("Positive vs negative monthly cashflow variance around break-even".to_string()),
                        "Cashflow Variance — {active}"
                    }
                }
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

/// 9. `Scatter` — Pricing Elasticity & Campaign Cohort Analysis (`Category` / `Linear` X, Target Lift).
#[component]
fn ScatterFlagshipDemo(show_values: bool) -> Element {
    let mut linear_x = use_signal(|| true);
    let mut show_overlays = use_signal(|| true);
    let mut selected = use_signal(|| None::<String>);

    let is_lin = *linear_x.read();
    let ov_on = *show_overlays.read();

    let series = vec![
        ChartSeries::new(
            "Promo Cohorts",
            vec![
                DataPoint::new("5", 3.2),
                DataPoint::new("10", 6.8),
                DataPoint::new("15", 11.4),
                DataPoint::new("20", 15.2),
                DataPoint::new("25", 17.6),
                DataPoint::new("30", 18.1),
            ],
        )
        .with_color("#6366f1"),
        ChartSeries::new(
            "Baseline Organic",
            vec![
                DataPoint::new("5", 2.1),
                DataPoint::new("10", 2.4),
                DataPoint::new("15", 2.9),
                DataPoint::new("20", 3.3),
                DataPoint::new("25", 3.6),
                DataPoint::new("30", 3.8),
            ],
        )
        .with_color("#38bdf8"),
    ];

    let ref_lines = if ov_on {
        vec![
            ReferenceLine::new(10.0)
                .with_label("Target Lift 10%")
                .with_color("#f59e0b"),
        ]
    } else {
        Vec::new()
    };
    let ref_bands = if ov_on {
        vec![
            ReferenceBand::new(12.0, 17.0)
                .with_label("Optimal ROI Zone")
                .with_color("#22c55e"),
        ]
    } else {
        Vec::new()
    };

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills",
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if is_lin { "true" } else { "false" },
                        onclick: move |_| linear_x.set(!is_lin),
                        if is_lin { "X Scale: Linear" } else { "X Scale: Category" }
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if ov_on { "true" } else { "false" },
                        onclick: move |_| show_overlays.set(!ov_on),
                        "ROI Zone & Target"
                    }
                }
                if let Some(sel) = selected.read().clone() {
                    span { class: "chart-demo-kpi", "{sel}" }
                }
            }
            chart::Root {
                kind: ChartKind::Scatter,
                series,
                x_scale: if is_lin { XScaleKind::Linear } else { XScaleKind::Category },
                show_values,
                reference_lines: ref_lines,
                reference_bands: ref_bands,
                y_formatter: Some(ValueFormatter::new(|v| format!("{v:.1}%"))),
                on_select: move |evt: ChartSelectEvent| {
                    let promo = [3.2, 6.8, 11.4, 15.2, 17.6, 18.1];
                    let base = [2.1, 2.4, 2.9, 3.3, 3.6, 3.8];
                    if let (Some(idx), Some(lbl)) = (evt.bucket_idx, evt.label)
                        && idx < 6
                    {
                        selected.set(Some(format!(
                            "{lbl}% discount → Promo {:.1}% vs Baseline {:.1}%",
                            promo[idx], base[idx]
                        )));
                    } else {
                        selected.set(None);
                    }
                },
                chart::Header {
                    chart::Title {
                        description: Some("Discount depth (%) vs conversion lift (%) across promo and baseline cohorts".to_string()),
                        "Pricing Elasticity & Conversion Lift"
                    }
                }
                chart::Legend {}
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

/// 10. `Radar` — 6-Axis Product Capability Scorecard (Profile preset toggle + axis inspector).
#[component]
fn RadarFlagshipDemo(show_values: bool) -> Element {
    let mut show_industry = use_signal(|| true);
    let mut selected = use_signal(|| None::<String>);

    let ind_on = *show_industry.read();
    let mut series = vec![
        ChartSeries::new(
            "Adoreka v2",
            vec![
                DataPoint::new("Latency", 96.0),
                DataPoint::new("Security", 94.0),
                DataPoint::new("Uptime", 99.0),
                DataPoint::new("DX", 92.0),
                DataPoint::new("Cost", 88.0),
                DataPoint::new("Scale", 95.0),
            ],
        )
        .with_color("#6366f1"),
        ChartSeries::new(
            "Legacy Stack",
            vec![
                DataPoint::new("Latency", 62.0),
                DataPoint::new("Security", 78.0),
                DataPoint::new("Uptime", 84.0),
                DataPoint::new("DX", 58.0),
                DataPoint::new("Cost", 64.0),
                DataPoint::new("Scale", 71.0),
            ],
        )
        .with_color("#f59e0b"),
    ];
    if ind_on {
        series.push(
            ChartSeries::new(
                "Industry Avg",
                vec![
                    DataPoint::new("Latency", 76.0),
                    DataPoint::new("Security", 82.0),
                    DataPoint::new("Uptime", 91.0),
                    DataPoint::new("DX", 74.0),
                    DataPoint::new("Cost", 72.0),
                    DataPoint::new("Scale", 80.0),
                ],
            )
            .with_color("#22c55e"),
        );
    }

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills",
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if ind_on { "true" } else { "false" },
                        onclick: move |_| show_industry.set(!ind_on),
                        if ind_on { "Benchmark: + Industry Avg" } else { "Benchmark: 2-Way Only" }
                    }
                }
                if let Some(sel) = selected.read().clone() {
                    span { class: "chart-demo-kpi", "{sel}" }
                } else {
                    span { class: "wm-demo-hint", "Click legend pills to toggle profiles · Click any axis" }
                }
            }
            chart::Root {
                kind: ChartKind::Radar,
                series,
                show_values,
                on_select: move |evt: ChartSelectEvent| {
                    let v2 = [96.0, 94.0, 99.0, 92.0, 88.0, 95.0];
                    let leg = [62.0, 78.0, 84.0, 58.0, 64.0, 71.0];
                    if let (Some(idx), Some(lbl)) = (evt.bucket_idx, evt.label)
                        && idx < 6
                    {
                        selected.set(Some(format!(
                            "{lbl} — Adoreka v2: {:.0} vs Legacy: {:.0}",
                            v2[idx], leg[idx]
                        )));
                    } else {
                        selected.set(None);
                    }
                },
                chart::Header {
                    chart::Title {
                        description: Some("6-axis platform scorecard comparing Adoreka v2, Legacy, and Industry Avg".to_string()),
                        "Platform Capability Scorecard"
                    }
                }
                chart::Legend {}
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

/// 11. `Pie` — POS Payment Tender Breakdown (Market switcher + slice share inspector).
#[component]
fn PieFlagshipDemo(show_values: bool) -> Element {
    let mut market = use_signal(|| "Malaysia");
    let mut selected = use_signal(|| None::<String>);

    let active_mkt = *market.read();
    let pts = match active_mkt {
        "Singapore" => vec![
            DataPoint::new("Card / Tap", 56.0),
            DataPoint::new("PayNow QR", 28.0),
            DataPoint::new("E-Wallet", 11.0),
            DataPoint::new("Cash", 5.0),
        ],
        "Regional" => vec![
            DataPoint::new("Card / Tap", 42.0),
            DataPoint::new("QR Pay", 31.0),
            DataPoint::new("E-Wallet", 16.0),
            DataPoint::new("Cash", 11.0),
        ],
        _ => vec![
            DataPoint::new("Card / Tap", 38.0),
            DataPoint::new("DuitNow QR", 34.0),
            DataPoint::new("E-Wallet", 19.0),
            DataPoint::new("Cash", 9.0),
        ],
    };

    let slice_vals: Vec<f64> = pts.iter().map(|p| p.value).collect();
    let series = vec![ChartSeries::new("Tender Share (%)", pts)];

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills",
                    for m in ["Malaysia", "Singapore", "Regional"] {
                        button {
                            key: "pie-{m}",
                            r#type: "button",
                            class: "btn",
                            "aria-pressed": if active_mkt == m { "true" } else { "false" },
                            onclick: move |_| {
                                market.set(m);
                                selected.set(None);
                            },
                            "{m}"
                        }
                    }
                }
                if let Some(sel) = selected.read().clone() {
                    span { class: "chart-demo-kpi", "{sel}" }
                }
            }
            chart::Root {
                kind: ChartKind::Pie,
                series,
                inner_radius: 0.0,
                show_values,
                y_formatter: Some(ValueFormatter::new(|v| format!("{v:.0}%"))),
                on_select: move |evt: ChartSelectEvent| {
                    if let (Some(idx), Some(lbl)) = (evt.bucket_idx, evt.label)
                        && let Some(&v) = slice_vals.get(idx)
                    {
                        selected.set(Some(format!("{active_mkt} · {lbl}: {v:.0}% of POS volume")));
                    } else {
                        selected.set(None);
                    }
                },
                chart::Header {
                    chart::Title {
                        description: Some("POS payment tender mix by market — click any slice to inspect".to_string()),
                        "Payment Tender Mix — {active_mkt}"
                    }
                }
                chart::Legend {}
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

/// 12. `Donut` — Dynamic Center-KPI Regional Revenue Mix (reactive `center_label` + `inner_radius` presets).
#[component]
fn DonutFlagshipDemo(show_values: bool) -> Element {
    let mut inner_r = use_signal(|| 0.62_f64);
    let mut focused = use_signal(|| None::<(String, f64)>);

    let r_val = *inner_r.read();
    let series = vec![ChartSeries::new(
        "Regional GMV ($k)",
        vec![
            DataPoint::new("Malaysia", 640.0),
            DataPoint::new("Singapore", 480.0),
            DataPoint::new("Indonesia", 360.0),
            DataPoint::new("United Arab Emirates", 242.0),
            DataPoint::new("Pakistan", 140.0),
        ],
    )];

    let (center_lbl, center_sub) = match focused.read().clone() {
        Some((name, val)) => (
            format!("${val:.0}k"),
            format!("{name} ({:.1}%)", val / 1862.0 * 100.0),
        ),
        None => ("$1.86M".to_string(), "Total GMV".to_string()),
    };

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills",
                    for (lbl, r) in [("Bold (0.48)", 0.48_f64), ("Standard (0.62)", 0.62_f64), ("Thin (0.76)", 0.76_f64)] {
                        button {
                            key: "dn-{lbl}",
                            r#type: "button",
                            class: "btn",
                            "aria-pressed": if (r_val - r).abs() < 0.01 { "true" } else { "false" },
                            onclick: move |_| inner_r.set(r),
                            "{lbl}"
                        }
                    }
                    if focused.read().is_some() {
                        button {
                            r#type: "button",
                            class: "btn",
                            onclick: move |_| focused.set(None),
                            "Reset Center KPI"
                        }
                    }
                }
                span { class: "wm-demo-hint", "Click any slice to update the center KPI readout reactively" }
            }
            chart::Root {
                kind: ChartKind::Donut,
                series,
                inner_radius: r_val,
                center_label: center_lbl,
                center_sublabel: center_sub,
                show_values,
                y_formatter: Some(ValueFormatter::new(|v| format!("${v:.0}k"))),
                on_select: move |evt: ChartSelectEvent| {
                    let vals_dn = [640.0, 480.0, 360.0, 242.0, 140.0];
                    if let (Some(idx), Some(lbl)) = (evt.bucket_idx, evt.label)
                        && let Some(&v) = vals_dn.get(idx)
                    {
                        focused.set(Some((lbl, v)));
                    } else {
                        focused.set(None);
                    }
                },
                chart::Header {
                    chart::Title {
                        description: Some("Interactive Donut with reactive center KPI and ring-thickness presets".to_string()),
                        "Regional GMV Share"
                    }
                }
                chart::Legend {}
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

/// 13. `RadialBar` — Production SLO / Uptime Concentric Gauges (True % data, Semi/Full arc, Env switcher).
#[component]
fn RadialBarFlagshipDemo(show_values: bool) -> Element {
    let mut radial_semi = use_signal(|| true);
    let mut env_mode = use_signal(|| "Production");
    let mut focused = use_signal(|| None::<(String, f64)>);

    let is_semi = *radial_semi.read();
    let env_name = *env_mode.read();

    let (api, sync, tax) = match env_name {
        "Staging" => (98.4, 91.8, 86.2),
        "Incident Sim" => (92.1, 74.5, 61.0),
        _ => (99.9, 94.2, 88.5),
    };

    let series = vec![ChartSeries::new(
        "Service SLO (%)",
        vec![
            DataPoint::new("Checkout API", api),
            DataPoint::new("Inventory Sync", sync),
            DataPoint::new("Tax Engine", tax),
        ],
    )];

    let (center_lbl, center_sub) = match focused.read().clone() {
        Some((name, v)) => (format!("{v:.1}%"), name),
        None => (format!("{api:.1}%"), format!("{env_name} SLO")),
    };

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills",
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if is_semi { "true" } else { "false" },
                        onclick: move |_| radial_semi.set(!is_semi),
                        if is_semi { "Arc: Semi (180°)" } else { "Arc: Full (360°)" }
                    }
                    for env in ["Production", "Staging", "Incident Sim"] {
                        button {
                            key: "rad-{env}",
                            r#type: "button",
                            class: "btn",
                            "aria-pressed": if env_name == env { "true" } else { "false" },
                            onclick: move |_| {
                                env_mode.set(env);
                                focused.set(None);
                            },
                            "{env}"
                        }
                    }
                }
                span { class: "wm-demo-hint", "Click any ring to focus its SLO in the center gauge" }
            }
            chart::Root {
                kind: ChartKind::RadialBar,
                series,
                radial_semi: is_semi,
                center_label: center_lbl,
                center_sublabel: center_sub,
                show_values,
                y_formatter: Some(ValueFormatter::new(|v| format!("{v:.1}%"))),
                on_select: move |evt: ChartSelectEvent| {
                    let slo_vals = [api, sync, tax];
                    if let (Some(idx), Some(lbl)) = (evt.bucket_idx, evt.label)
                        && let Some(&v) = slo_vals.get(idx)
                    {
                        focused.set(Some((lbl, v)));
                    } else {
                        focused.set(None);
                    }
                },
                chart::Header {
                    chart::Title {
                        description: Some("Concentric percentage SLO gauges across core microservices".to_string()),
                        "Service SLA Rings — {env_name}"
                    }
                }
                chart::Legend {}
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

/// 14. `Sparkline` — Compact Inline KPI Metric Card Strip (3 live KPI cards at height 76px).
#[component]
fn SparklineFlagshipDemo() -> Element {
    let mut timeframe = use_signal(|| "24H");
    let mut curve = use_signal(|| CurveKind::Monotone);
    let mut show_dots = use_signal(|| false);

    let tf = *timeframe.read();
    let active_curve = *curve.read();
    let dots_on = *show_dots.read();

    let (lat_pts, err_pts, rps_pts, lat_now, err_now, rps_now) = match tf {
        "1H" => (
            [24.0, 22.0, 26.0, 21.0, 19.0, 20.0, 18.0, 17.0],
            [0.14, 0.12, 0.18, 0.11, 0.09, 0.08, 0.07, 0.06],
            [11.2, 11.8, 12.4, 12.1, 13.0, 13.6, 14.2, 14.8],
            "17 ms",
            "0.06%",
            "14.8k/s",
        ),
        "7D" => (
            [34.0, 31.0, 28.0, 32.0, 27.0, 24.0, 22.0, 21.0],
            [0.24, 0.21, 0.19, 0.25, 0.16, 0.13, 0.11, 0.09],
            [8.4, 9.2, 10.1, 9.8, 11.4, 12.6, 13.2, 13.9],
            "21 ms",
            "0.09%",
            "13.9k/s",
        ),
        _ => (
            [29.0, 26.0, 24.0, 31.0, 23.0, 20.0, 19.0, 18.0],
            [0.19, 0.16, 0.15, 0.22, 0.14, 0.11, 0.09, 0.08],
            [9.8, 10.6, 11.2, 10.9, 12.3, 13.1, 13.8, 14.4],
            "18 ms",
            "0.08%",
            "14.4k/s",
        ),
    };
    let labels = ["T1", "T2", "T3", "T4", "T5", "T6", "T7", "Now"];

    let mk = |name: &str, vals: [f64; 8], color: &str| {
        vec![
            ChartSeries::new(
                name,
                labels
                    .iter()
                    .enumerate()
                    .map(|(i, l)| DataPoint::new(*l, vals[i]))
                    .collect(),
            )
            .with_color(color),
        ]
    };

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills",
                    for t in ["1H", "24H", "7D"] {
                        button {
                            key: "spk-{t}",
                            r#type: "button",
                            class: "btn",
                            "aria-pressed": if tf == t { "true" } else { "false" },
                            onclick: move |_| timeframe.set(t),
                            "{t}"
                        }
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        onclick: move |_| {
                            curve.set(match active_curve {
                                CurveKind::Monotone => CurveKind::Linear,
                                CurveKind::Linear => CurveKind::Step,
                                _ => CurveKind::Monotone,
                            });
                        },
                        "Curve: {active_curve:?}"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if dots_on { "true" } else { "false" },
                        onclick: move |_| show_dots.set(!dots_on),
                        "Dots"
                    }
                }
                span { class: "wm-demo-hint", "Zero-chrome inline KPI sparklines (height: 76px)" }
            }
            div { class: "sparkline-kpi-grid",
                div { class: "sparkline-kpi-card",
                    div { class: "sparkline-kpi-head",
                        span { class: "wm-demo-hint", "P95 Latency ({tf})" }
                        span { class: "sparkline-kpi-val", "{lat_now}" }
                    }
                    chart::Root {
                        kind: ChartKind::Sparkline,
                        series: mk("Latency (ms)", lat_pts, "#38bdf8"),
                        height: 76.0,
                        curve: active_curve,
                        show_grid: false,
                        show_axes: false,
                        show_values: false,
                        show_dots: dots_on,
                        tooltip_mode: TooltipMode::Inline,
                        chart::Canvas {}
                        chart::Tooltip {}
                    }
                }
                div { class: "sparkline-kpi-card",
                    div { class: "sparkline-kpi-head",
                        span { class: "wm-demo-hint", "Error Rate ({tf})" }
                        span { class: "sparkline-kpi-val", "{err_now}" }
                    }
                    chart::Root {
                        kind: ChartKind::Sparkline,
                        series: mk("Errors (%)", err_pts, "#f59e0b"),
                        height: 76.0,
                        curve: active_curve,
                        show_grid: false,
                        show_axes: false,
                        show_values: false,
                        show_dots: dots_on,
                        tooltip_mode: TooltipMode::Inline,
                        chart::Canvas {}
                        chart::Tooltip {}
                    }
                }
                div { class: "sparkline-kpi-card",
                    div { class: "sparkline-kpi-head",
                        span { class: "wm-demo-hint", "Throughput ({tf})" }
                        span { class: "sparkline-kpi-val", "{rps_now}" }
                    }
                    chart::Root {
                        kind: ChartKind::Sparkline,
                        series: mk("Req / s (k)", rps_pts, "#22c55e"),
                        height: 76.0,
                        curve: active_curve,
                        show_grid: false,
                        show_axes: false,
                        show_values: false,
                        show_dots: dots_on,
                        tooltip_mode: TooltipMode::Inline,
                        chart::Canvas {}
                        chart::Tooltip {}
                    }
                }
            }
        }
    }
}

/// 15. `Candlestick` — Financial OHLC / Candlestick Explorer (OHLC Bar, Volume pane, Heikin-Ashi, SMA/EMA/Bollinger, Brush, S/R lines).
#[component]
fn CandlestickFlagshipDemo(show_values: bool) -> Element {
    let mut preset = use_signal(|| "1M (20d)");
    let mut style = use_signal(|| CandleStyle::Candlestick);
    let mut use_ha = use_signal(|| false);
    let mut show_volume = use_signal(|| true);
    let mut show_sma = use_signal(|| true);
    let mut show_ema = use_signal(|| false);
    let mut show_bb = use_signal(|| false);
    let mut show_sr = use_signal(|| true);
    let mut brush_readout = use_signal(|| None::<String>);
    let mut selected = use_signal(|| None::<String>);

    let active = *preset.read();
    let cur_style = *style.read();
    let ha_on = *use_ha.read();
    let vol_on = *show_volume.read();
    let sma_on = *show_sma.read();
    let ema_on = *show_ema.read();
    let bb_on = *show_bb.read();
    let sr_on = *show_sr.read();

    let all_20 = vec![
        Candle::new("D01", 102.0, 108.5, 100.5, 106.8),
        Candle::new("D02", 106.8, 111.2, 104.9, 109.4),
        Candle::new("D03", 109.4, 112.0, 105.2, 106.1),
        Candle::new("D04", 106.1, 109.0, 102.4, 104.2),
        Candle::new("D05", 104.2, 110.8, 103.5, 109.9),
        Candle::new("D06", 109.9, 115.6, 108.8, 114.2),
        Candle::new("D07", 114.2, 118.4, 112.6, 116.8),
        Candle::new("D08", 116.8, 119.5, 113.0, 114.1),
        Candle::new("D09", 114.1, 116.2, 109.8, 111.5),
        Candle::new("D10", 111.5, 115.9, 110.2, 114.8),
        Candle::new("D11", 114.8, 121.0, 114.0, 119.6),
        Candle::new("D12", 119.6, 124.2, 118.1, 122.4),
        Candle::new("D13", 122.4, 125.0, 117.5, 118.9),
        Candle::new("D14", 118.9, 122.6, 116.8, 121.3),
        Candle::new("D15", 121.3, 126.8, 120.2, 125.4),
        Candle::new("D16", 125.4, 129.2, 123.0, 127.6),
        Candle::new("D17", 127.6, 128.9, 121.4, 122.8),
        Candle::new("D18", 122.8, 126.5, 121.0, 125.9),
        Candle::new("D19", 125.9, 131.4, 124.8, 129.8),
        Candle::new("D20", 129.8, 134.0, 127.5, 132.4),
    ];
    let all_20_vols = vec![
        14_200.0, 18_500.0, 16_100.0, 12_800.0, 21_400.0, 24_900.0, 19_300.0, 15_600.0, 17_200.0,
        20_800.0, 27_400.0, 23_100.0, 18_900.0, 16_400.0, 25_600.0, 29_200.0, 22_700.0, 19_800.0,
        28_100.0, 31_500.0,
    ];

    let (raw_candles, raw_vols) = match active {
        "1W" => (all_20[13..].to_vec(), all_20_vols[13..].to_vec()),
        "Volatile" => (
            vec![
                Candle::new("V01", 112.0, 122.0, 106.0, 118.5),
                Candle::new("V02", 118.5, 124.0, 104.5, 107.2),
                Candle::new("V03", 107.2, 119.0, 102.0, 116.8),
                Candle::new("V04", 116.8, 128.5, 114.0, 125.2),
                Candle::new("V05", 125.2, 129.0, 110.5, 112.4),
                Candle::new("V06", 112.4, 123.5, 109.0, 121.9),
                Candle::new("V07", 121.9, 133.0, 118.5, 130.6),
                Candle::new("V08", 130.6, 135.0, 116.0, 119.2),
                Candle::new("V09", 119.2, 127.8, 115.4, 126.4),
                Candle::new("V10", 126.4, 136.2, 122.0, 133.8),
            ],
            vec![
                22_000.0, 34_500.0, 28_900.0, 31_200.0, 39_400.0, 25_800.0, 36_100.0, 41_200.0,
                29_600.0, 38_700.0,
            ],
        ),
        _ => (all_20, all_20_vols),
    };

    let candles = if ha_on {
        heikin_ashi(&raw_candles)
    } else {
        raw_candles
    };

    let mut overlays = Vec::new();
    if sma_on {
        overlays.push(candle_sma(&candles, 5).with_color("#f59e0b"));
    }
    if ema_on {
        overlays.push(candle_ema(&candles, 5).with_color("#38bdf8"));
    }
    if bb_on {
        let period = if candles.len() >= 10 { 10 } else { 4 };
        let [bb_up, bb_mid, bb_lo] = candle_bollinger_bands(&candles, period, 2.0);
        overlays.push(bb_up.with_color("#a855f7"));
        overlays.push(bb_mid.with_color("#c084fc"));
        overlays.push(bb_lo.with_color("#a855f7"));
    }

    let volumes = if vol_on { raw_vols } else { Vec::new() };

    let ref_lines = if sr_on {
        vec![
            ReferenceLine::new(110.0)
                .with_label("Support $110")
                .with_color("#22c55e"),
            ReferenceLine::new(128.0)
                .with_label("Resistance $128")
                .with_color("#ef4444"),
        ]
    } else {
        Vec::new()
    };

    rsx! {
        div { class: "wm-demo-stack",
            div { class: "chart-demo-bar",
                div { class: "wm-demo-pills",
                    for p in ["1W", "1M (20d)", "Volatile"] {
                        button {
                            key: "cnd-{p}",
                            r#type: "button",
                            class: "btn",
                            "aria-pressed": if active == p { "true" } else { "false" },
                            onclick: move |_| {
                                preset.set(p);
                                brush_readout.set(None);
                                selected.set(None);
                            },
                            "{p}"
                        }
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if cur_style == CandleStyle::OhlcBar { "true" } else { "false" },
                        onclick: move |_| {
                            style.set(if cur_style == CandleStyle::Candlestick {
                                CandleStyle::OhlcBar
                            } else {
                                CandleStyle::Candlestick
                            });
                        },
                        "OHLC Bar"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if ha_on { "true" } else { "false" },
                        onclick: move |_| use_ha.set(!ha_on),
                        "Heikin-Ashi"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if vol_on { "true" } else { "false" },
                        onclick: move |_| show_volume.set(!vol_on),
                        "Volume Pane"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if sma_on { "true" } else { "false" },
                        onclick: move |_| show_sma.set(!sma_on),
                        "SMA(5)"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if ema_on { "true" } else { "false" },
                        onclick: move |_| show_ema.set(!ema_on),
                        "EMA(5)"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if bb_on { "true" } else { "false" },
                        onclick: move |_| show_bb.set(!bb_on),
                        "Bollinger Bands"
                    }
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if sr_on { "true" } else { "false" },
                        onclick: move |_| show_sr.set(!sr_on),
                        "Support / Resistance"
                    }
                }
                if let Some(sel) = selected.read().clone() {
                    span { class: "chart-demo-kpi", "{sel}" }
                } else if let Some(br) = brush_readout.read().clone() {
                    span { class: "chart-demo-kpi", "{br}" }
                } else {
                    span { class: "wm-demo-hint", "Toggle OHLC Bar, Heikin-Ashi, Volume pane & SMA/EMA/Bollinger overlays · Drag to brush-zoom" }
                }
            }
            chart::Root {
                kind: ChartKind::Candlestick,
                candle_style: cur_style,
                candles,
                candle_volumes: volumes,
                series: overlays,
                height: 290.0,
                brush_enabled: true,
                show_values,
                reference_lines: ref_lines,
                y_formatter: Some(ValueFormatter::new(|v| format!("${v:.2}"))),
                on_brush: move |evt: ChartBrushEvent| {
                    if let Some((lo, hi)) = evt.range {
                        let lo_lbl = evt.start_label.as_deref().unwrap_or("Start");
                        let hi_lbl = evt.end_label.as_deref().unwrap_or("End");
                        brush_readout.set(Some(format!(
                            "Zoomed: {lo_lbl} → {hi_lbl} ({} sessions)",
                            hi.saturating_sub(lo) + 1
                        )));
                    } else {
                        brush_readout.set(None);
                    }
                },
                on_select: move |evt: ChartSelectEvent| {
                    selected.set(evt.label.map(|lbl| format!("Selected session: {lbl}")));
                },
                chart::Header {
                    chart::Title {
                        description: Some("Daily OHLC / Heikin-Ashi candles with synchronized lower volume pane, technical indicators & brush zoom".to_string()),
                        "Settlement OHLC — {active}"
                    }
                    chart::Legend {}
                    BrushResetButton { range_label: brush_readout }
                }
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}

/// 16. `Waterfall` — P&L Revenue Bridge with Subtotal & Net Total anchors.
#[component]
fn WaterfallFlagshipDemo(show_values: bool) -> Element {
    let mut show_subtotal = use_signal(|| true);
    let sub_on = *show_subtotal.read();
    let (points, totals) = if sub_on {
        (
            vec![
                DataPoint::new("Gross Rev", 100_000.0),
                DataPoint::new("Discounts", -5_000.0),
                DataPoint::new("Refunds", -2_000.0),
                DataPoint::new("Gross Profit", 0.0),
                DataPoint::new("OpEx", -20_000.0),
                DataPoint::new("Tax", -8_000.0),
                DataPoint::new("Net Result", 0.0),
            ],
            vec![3usize, 6usize],
        )
    } else {
        (
            vec![
                DataPoint::new("Gross Rev", 100_000.0),
                DataPoint::new("Discounts", -5_000.0),
                DataPoint::new("Refunds", -2_000.0),
                DataPoint::new("OpEx", -20_000.0),
                DataPoint::new("Tax", -8_000.0),
                DataPoint::new("Net Result", 0.0),
            ],
            vec![5usize],
        )
    };
    let series = vec![ChartSeries::new("P&L Delta", points)];
    rsx! {
        div { class: "chart-demo-shell",
            div { class: "chart-demo-toolbar",
                div { class: "wm-demo-controls",
                    button {
                        r#type: "button",
                        class: "btn",
                        "aria-pressed": if sub_on { "true" } else { "false" },
                        onclick: move |_| show_subtotal.set(!sub_on),
                        "Gross Profit Subtotal"
                    }
                }
                span { class: "wm-demo-hint", "Cumulative P&L bridge · Dashed step connectors · Total anchors" }
            }
            chart::Root {
                kind: ChartKind::Waterfall,
                series,
                waterfall_totals: totals,
                show_values,
                y_formatter: Some(ValueFormatter::new(|v| {
                    if v.abs() >= 1_000.0 {
                        format!("${:.0}k", v / 1_000.0)
                    } else {
                        format!("${v:.0}")
                    }
                })),
                chart::Header {
                    chart::Title {
                        description: Some("Accounting & POS revenue-to-net-profit waterfall bridge".to_string()),
                        "Quarterly P&L Waterfall"
                    }
                }
                chart::Canvas {}
                chart::Tooltip {}
            }
        }
    }
}
