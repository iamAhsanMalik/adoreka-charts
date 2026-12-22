//! `chart::Header`, `chart::Title`, and accessible `chart::Legend` (`aria-pressed`).

use adoreka_charts_core::{ChartKind, DEFAULT_PALETTE};
use dioxus::prelude::*;

use crate::chart::context::use_chart;

/// Flex header container pairing `chart::Title` and `chart::Legend`.
#[component]
pub fn Header(#[props(default)] class: String, children: Element) -> Element {
    rsx! {
        div { "data-chart-header": "", class: "{class}", {children} }
    }
}

/// Accessible chart heading (`<h3>`) with optional subtitle description.
#[component]
pub fn Title(
    #[props(default)] class: String,
    #[props(default)] description: Option<String>,
    children: Element,
) -> Element {
    rsx! {
        div { "data-chart-title-wrap": "", class: "{class}",
            h3 { "data-chart-title": "", {children} }
            if let Some(desc) = description {
                p { "data-chart-description": "", "{desc}" }
            }
        }
    }
}

/// Interactive series legend (`aria-pressed`) or point-level slice/ring legend for Pie, Donut, and RadialBar.
#[component]
pub fn Legend(#[props(default)] class: String) -> Element {
    let mut ctx = use_chart();
    let kind = *ctx.kind.read();
    let series = ctx.series.read().clone();

    // Point-level legend for single-series Pie, Donut, and RadialBar charts
    if matches!(
        kind,
        ChartKind::Pie | ChartKind::Donut | ChartKind::RadialBar
    ) && series.len() == 1
        && !series[0].points.is_empty()
    {
        let pts = series[0].points.clone();
        let scene = ctx.scene.read();
        return rsx! {
            div {
                "data-chart-legend": "",
                role: "group",
                "aria-label": "Chart slices legend",
                class: "{class}",
                for (idx, pt) in pts.iter().enumerate() {
                    {
                        let color = pt
                            .color
                            .clone()
                            .unwrap_or_else(|| DEFAULT_PALETTE[idx % DEFAULT_PALETTE.len()].to_string());
                        let formatted_val = scene.format_value(pt.value);
                        let formatted = if kind == ChartKind::RadialBar {
                            format!("{formatted_val}%")
                        } else {
                            formatted_val
                        };
                        rsx! {
                            span {
                                key: "pt-{idx}-{pt.label}",
                                "data-chart-legend-item": "{pt.label}",
                                "data-legend-static": "true",
                                span {
                                    "data-chart-legend-swatch": "",
                                    "aria-hidden": "true",
                                    style: "background:{color}"
                                }
                                "{pt.label} · {formatted}"
                            }
                        }
                    }
                }
            }
        };
    }

    if series.len() < 2 {
        return rsx! {};
    }
    let hidden = ctx.hidden_series.read().clone();

    rsx! {
        div {
            "data-chart-legend": "",
            role: "group",
            "aria-label": "Chart series legend",
            class: "{class}",
            for (idx, s) in series.iter().enumerate() {
                {
                    let is_hidden = hidden.contains(&s.name);
                    let color = s
                        .color
                        .clone()
                        .unwrap_or_else(|| DEFAULT_PALETTE[idx % DEFAULT_PALETTE.len()].to_string());
                    let name = s.name.clone();
                    rsx! {
                        button {
                            key: "{idx}-{name}",
                            r#type: "button",
                            "data-chart-legend-item": "{name}",
                            "data-hidden": if is_hidden { "true" } else { "false" },
                            "aria-pressed": if is_hidden { "false" } else { "true" },
                            onclick: move |_| ctx.toggle_series(&name),
                            span {
                                "data-chart-legend-swatch": "",
                                "aria-hidden": "true",
                                style: "background:{color}"
                            }
                            "{s.name}"
                        }
                    }
                }
            }
        }
    }
}
