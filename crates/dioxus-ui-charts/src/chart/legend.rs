//! `chart::Header`, `chart::Title`, and accessible `chart::Legend` (`aria-pressed`).

use adoreka_charts::{ChartKind, DEFAULT_PALETTE};
use dioxus::prelude::*;

use crate::chart::context::use_chart;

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

/// Top header container for a chart's title and legend.
#[component]
pub fn Header(#[props(default)] class: String, children: Element) -> Element {
    rsx! {
        header { "data-chart-header": "", class: "{class}", {children} }
    }
}

/// Interactive series legend (`aria-pressed`) or point-level slice/ring legend for Pie, Donut, and RadialBar.
#[component]
pub fn Legend(#[props(default)] class: String) -> Element {
    let mut ctx = use_chart();
    let kind = *ctx.kind.read();
    let series = ctx.series.read().clone();
    let hidden = ctx.hidden_series.read().clone();
    let scene = ctx.scene.read();
    let is_point_legend = matches!(
        kind,
        ChartKind::Pie | ChartKind::Donut | ChartKind::RadialBar
    );

    rsx! {
        div {
            "data-chart-legend": "",
            role: "group",
            "aria-label": "Chart legend",
            class: "{class}",
            if is_point_legend {
                if let Some(first) = series.first() {
                    for (idx, pt) in first.points.iter().enumerate() {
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
                                        "data-legend-swatch": "",
                                        "aria-hidden": "true",
                                        style: "background:{color};"
                                    }
                                    "{pt.label} · {formatted}"
                                }
                            }
                        }
                    }
                }
            } else {
                for (idx, s) in series.iter().enumerate() {
                    {
                        let s_name = s.name.clone();
                        let is_hidden = hidden.contains(&s_name);
                        let color = s
                            .color
                            .clone()
                            .unwrap_or_else(|| DEFAULT_PALETTE[idx % DEFAULT_PALETTE.len()].to_string());
                        rsx! {
                            button {
                                key: "lg-{s_name}",
                                r#type: "button",
                                "data-chart-legend-item": "{s_name}",
                                "aria-pressed": if !is_hidden { "true" } else { "false" },
                                onclick: move |_| ctx.toggle_series(&s_name),
                                span {
                                    "data-legend-swatch": "",
                                    "aria-hidden": "true",
                                    style: "background:{color};"
                                }
                                "{s_name}"
                            }
                        }
                    }
                }
            }
        }
    }
}
