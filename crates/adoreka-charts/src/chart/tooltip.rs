//! `chart::Tooltip` — headless rich analytics tooltip (`Cursor | Pinned | Inline | Off`)
//! with automatic Rank/Peak badge, % vs previous, % share, persistent ARIA live region,
//! zero-clone bucket lookup, sticky selection fallback, custom `ValueFormatter` parity, and
//! SyncGroup support.

use adoreka_charts_core::{HitMode, TooltipMode, compute_tooltip_analytics};
use dioxus::prelude::*;

use crate::chart::context::use_chart;

/// Headless rich analytics tooltip rendered inside `chart::Root`.
#[component]
pub fn Tooltip(#[props(default)] class: String) -> Element {
    let ctx = use_chart();
    let mode = *ctx.tooltip_mode.read();
    if mode == TooltipMode::Off {
        return rsx! {};
    }

    let hover = ctx.effective_hover();
    let scene = ctx.scene.read();
    let is_sequential = scene.hit_mode == HitMode::CartesianX;
    let hide_label = *ctx.hide_tooltip_label.read();
    let show_total = *ctx.show_tooltip_total.read();
    let indicator = *ctx.tooltip_indicator.read();

    if mode == TooltipMode::Inline {
        let bucket = hover.and_then(|h| scene.hit_buckets.get(h.bucket_idx));
        let is_active = bucket.is_some();
        return rsx! {
            div {
                role: "status",
                "aria-live": "polite",
                "aria-atomic": "true",
                class: "{class}",
                "data-chart-tooltip": "",
                "data-mode": "inline",
                "data-active": if is_active { "true" } else { "false" },
                if let Some(b) = bucket {
                    if !hide_label {
                        span { "data-tooltip-label": "", "{b.label}" }
                    }
                    for (i, r) in b.rows.iter().enumerate() {
                        span { key: "ir-{i}", "data-tooltip-row": "",
                            span { "data-tooltip-swatch": "", "aria-hidden": "true", style: "background:{r.color}" }
                            span { "{r.name}: " }
                            strong { "{r.display_value()}" }
                        }
                    }
                } else {
                    span { "data-tooltip-empty": "", "Hover, tap, or use arrow keys to inspect" }
                }
            }
        };
    }

    let active_pair = match hover {
        Some(h) if !(mode == TooltipMode::Cursor && h.is_synced) => {
            scene.hit_buckets.get(h.bucket_idx).map(|bucket| {
                let meta = compute_tooltip_analytics(scene.as_ref(), bucket);
                (h, bucket, meta)
            })
        }
        _ => None,
    };

    let Some((h, bucket, meta)) = active_pair else {
        return rsx! {
            div {
                role: "status",
                "aria-live": "polite",
                "aria-atomic": "true",
                "data-chart-tooltip": "",
                "data-mode": mode.as_str(),
                "data-active": "false",
                style: "position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;",
            }
        };
    };

    let style_pos = if mode == TooltipMode::Cursor && !h.is_selected {
        format!(
            "position:fixed;left:clamp(10px, {:.0}px, calc(100vw - 240px));top:clamp(12px, {:.0}px, calc(100vh - 160px));pointer-events:none;",
            h.client_x + 14.0,
            h.client_y - 36.0
        )
    } else {
        "position:absolute;right:12px;top:48px;pointer-events:none;".to_string()
    };

    let total_formatted = scene.format_value(meta.cur_total);

    rsx! {
        div {
            role: "status",
            "aria-live": "polite",
            "aria-atomic": "true",
            class: "{class}",
            style: "{style_pos}",
            "data-chart-tooltip": "",
            "data-mode": mode.as_str(),
            "data-indicator": indicator.as_str(),
            "data-selected": if h.is_selected { "true" } else { "false" },
            "data-active": "true",

            if !hide_label {
                div { "data-tooltip-header": "",
                    span { "data-tooltip-label": "", "{bucket.label}" }
                    if meta.count > 2 {
                        span {
                            "data-tooltip-rank": if meta.rank == 1 { "peak" } else { "normal" },
                            if meta.rank == 1 { "Peak #1" } else { "#{meta.rank}/{meta.count}" }
                        }
                    }
                    if is_sequential {
                        if let Some(pct) = meta.prev_pct {
                            span {
                                "data-tooltip-delta": if pct >= 0.0 { "up" } else { "down" },
                                if pct >= 0.0 { "↑{pct:.1}%" } else { "↓{pct.abs():.1}%" }
                            }
                        }
                    } else if let Some(share) = meta.share_of_all {
                        if share > 0.0 && share < 99.9 {
                            span { "data-tooltip-share": "", "{share:.1}%" }
                        }
                    }
                }
            }

            div { "data-tooltip-rows": "",
                for (i, r) in bucket.rows.iter().enumerate() {
                    div { key: "tr-{i}", "data-tooltip-row": "",
                        span { "data-tooltip-name": "",
                            span { "data-tooltip-swatch": "", "aria-hidden": "true", style: "background:{r.color}" }
                            "{r.name}"
                        }
                        span { "data-tooltip-value": "", "{r.display_value()}" }
                    }
                }
            }

            if show_total && bucket.rows.len() > 1 {
                div { "data-tooltip-footer": "",
                    span { "Total" }
                    strong { "{total_formatted}" }
                }
            } else if let Some(vs_avg) = meta.vs_avg_pct {
                div { "data-tooltip-footer": "",
                    span { "vs Avg" }
                    strong {
                        if vs_avg >= 0.0 { "+{vs_avg:.1}%" } else { "{vs_avg:.1}%" }
                    }
                }
            }
        }
    }
}
