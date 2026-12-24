//! `chart::Header`, `chart::Title`, and accessible palette-aware `chart::Legend` (`aria-pressed`).

use adoreka_charts_core::ChartKind;
use dioxus::prelude::*;

use crate::chart::context::{ChartContext, use_chart};

/// Flex header container pairing `chart::Title` and `chart::Legend`.
#[component]
pub fn Header(#[props(default)] class: String, children: Element) -> Element {
    rsx! {
        div { "data-chart-header": "", class: "{class}", {children} }
    }
}

/// Accessible chart heading (`<h3>`) with optional subtitle description.
/// Automatically assigns a deterministic ID linked by `chart::Canvas`'s `aria-labelledby`.
#[component]
pub fn Title(
    #[props(default)] class: String,
    #[props(default)] description: Option<String>,
    children: Element,
) -> Element {
    let ctx = use_chart();
    let title_id = ctx.title_element_id();
    let mut has_title = ctx.has_title;
    use_effect(move || {
        if !*has_title.peek() {
            has_title.set(true);
        }
    });
    use_drop(move || {
        let _ = has_title.try_write().map(|mut w| *w = false);
    });
    rsx! {
        div { "data-chart-title-wrap": "", class: "{class}",
            h3 { id: "{title_id}", "data-chart-title": "", {children} }
            if let Some(desc) = description {
                p { "data-chart-description": "", "{desc}" }
            }
        }
    }
}

/// Collects lightweight `(name, color)` metadata across whichever series input is active,
/// honoring the custom `palette` configured on `chart::Root`.
fn collect_series_meta(ctx: &ChartContext) -> Vec<(String, String)> {
    let num = ctx.numeric_series.read();
    if !num.is_empty() {
        return num
            .iter()
            .enumerate()
            .map(|(idx, s)| {
                let color = s
                    .color()
                    .map(str::to_string)
                    .unwrap_or_else(|| ctx.palette_color(idx));
                (s.name().to_string(), color)
            })
            .collect();
    }
    let cat = ctx.categorical_series.read();
    if !cat.is_empty() {
        return cat
            .iter()
            .enumerate()
            .map(|(idx, s)| {
                let color = s
                    .color()
                    .map(str::to_string)
                    .unwrap_or_else(|| ctx.palette_color(idx));
                (s.name().to_string(), color)
            })
            .collect();
    }
    ctx.series
        .read()
        .iter()
        .enumerate()
        .map(|(idx, s)| {
            let color = s.color.clone().unwrap_or_else(|| ctx.palette_color(idx));
            (s.name.clone(), color)
        })
        .collect()
}

/// Interactive series legend (`aria-pressed`) or point-level slice/ring legend for Pie, Donut,
/// and RadialBar. Honors custom `palette` on `chart::Root` and supports an optional custom
/// `children` render slot.
#[component]
pub fn Legend(
    #[props(default)] class: String,
    /// When `true`, displays the legend even for single-series Cartesian charts.
    #[props(default = false)]
    show_single_series: bool,
    /// Optional custom legend content overriding the default buttons/items.
    #[props(default)]
    children: Option<Element>,
) -> Element {
    let mut ctx = use_chart();
    if let Some(custom) = children {
        return rsx! {
            div {
                "data-chart-legend": "",
                role: "group",
                "aria-label": "Chart legend",
                class: "{class}",
                {custom}
            }
        };
    }

    let kind = *ctx.kind.read();
    let meta_memo = use_memo(move || collect_series_meta(&ctx));
    let meta = meta_memo.read();
    if kind == ChartKind::Candlestick && meta.is_empty() {
        return rsx! {};
    }

    // Point-level legend for single-series Pie, Donut, and RadialBar charts
    if matches!(
        kind,
        ChartKind::Pie | ChartKind::Donut | ChartKind::RadialBar
    ) && meta.len() == 1
    {
        let items: Vec<(String, String, String)> = {
            let scene = ctx.scene.read();
            let series = ctx.series.read();
            let cat = ctx.categorical_series.read();
            let num = ctx.numeric_series.read();
            if !num.is_empty() && !num[0].is_empty() {
                num[0]
                    .y()
                    .iter()
                    .enumerate()
                    .map(|(idx, &val)| {
                        let lbl = match num[0].x() {
                            Some(xs) => xs[idx].to_string(),
                            None => idx.to_string(),
                        };
                        let col = ctx.palette_color(idx);
                        let fv = scene.format_value(val);
                        let fmt = if kind == ChartKind::RadialBar && !fv.ends_with('%') {
                            format!("{fv}%")
                        } else {
                            fv
                        };
                        (lbl, col, fmt)
                    })
                    .collect()
            } else if !cat.is_empty() && !cat[0].is_empty() {
                cat[0]
                    .labels()
                    .iter()
                    .zip(cat[0].values().iter().copied())
                    .enumerate()
                    .map(|(idx, (lbl, val))| {
                        let col = ctx.palette_color(idx);
                        let fv = scene.format_value(val);
                        let fmt = if kind == ChartKind::RadialBar && !fv.ends_with('%') {
                            format!("{fv}%")
                        } else {
                            fv
                        };
                        (lbl.to_string(), col, fmt)
                    })
                    .collect()
            } else if let Some(s) = series.first()
                && !s.points.is_empty()
            {
                s.points
                    .iter()
                    .enumerate()
                    .map(|(idx, pt)| {
                        let col = pt.color.clone().unwrap_or_else(|| ctx.palette_color(idx));
                        let fv = scene.format_value(pt.value);
                        let fmt = if kind == ChartKind::RadialBar && !fv.ends_with('%') {
                            format!("{fv}%")
                        } else {
                            fv
                        };
                        (pt.label.clone(), col, fmt)
                    })
                    .collect()
            } else {
                Vec::new()
            }
        };
        if !items.is_empty() {
            return rsx! {
                div {
                    "data-chart-legend": "",
                    role: "group",
                    "aria-label": "Chart slices legend",
                    class: "{class}",
                    for (idx, (label, color, formatted)) in items.into_iter().enumerate() {
                        span {
                            key: "pt-{idx}-{label}",
                            "data-chart-legend-item": "{label}",
                            "data-legend-static": "true",
                            span {
                                "data-chart-legend-swatch": "",
                                "aria-hidden": "true",
                                style: "background:{color}"
                            }
                            "{label} · {formatted}"
                        }
                    }
                }
            };
        }
    }

    if meta.is_empty() || (!show_single_series && meta.len() < 2) {
        return rsx! {};
    }
    let hidden = ctx.hidden_series.read();

    rsx! {
        div {
            "data-chart-legend": "",
            role: "group",
            "aria-label": "Chart series legend",
            class: "{class}",
            for (idx, (name, color)) in meta.iter().enumerate() {
                {
                    let is_hidden = hidden.contains(name.as_str());
                    let click_name = name.clone();
                    rsx! {
                        button {
                            key: "{idx}-{name}",
                            r#type: "button",
                            "data-chart-legend-item": "{name}",
                            "data-hidden": if is_hidden { "true" } else { "false" },
                            "aria-pressed": if is_hidden { "false" } else { "true" },
                            onclick: move |_| ctx.toggle_series(&click_name),
                            span {
                                "data-chart-legend-swatch": "",
                                "aria-hidden": "true",
                                style: "background:{color}"
                            }
                            "{name}"
                        }
                    }
                }
            }
        }
    }
}
