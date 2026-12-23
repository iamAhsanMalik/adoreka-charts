//! `chart::Tooltip` — headless rich analytics tooltip (`Cursor | Pinned | Inline | Off`)
//! with lazy `SceneIr::format_row_value`, smart ARIA announcements (`role="tooltip"` on pointer
//! hover; `role="status"` + `aria-live="polite"` only on keyboard/selection/inline), optional
//! localization labels, and a custom `children` render slot.

use adoreka_charts_core::{HitMode, TooltipMode, compute_tooltip_analytics};
use dioxus::prelude::*;

use crate::chart::context::use_chart;

/// Headless rich analytics tooltip rendered inside `chart::Root`.
#[component]
pub fn Tooltip(
    #[props(default)] class: String,
    #[props(default = "Hover, tap, or use arrow keys to inspect".to_string())] empty_label: String,
    #[props(default = "Total".to_string())] total_label: String,
    #[props(default = "vs Avg".to_string())] vs_avg_label: String,
    /// Optional custom tooltip content overriding the default analytics card.
    #[props(default)]
    children: Option<Element>,
) -> Element {
    let ctx = use_chart();
    let mode = *ctx.tooltip_mode.read();
    if mode == TooltipMode::Off {
        return rsx! {};
    }

    if let Some(custom) = children {
        return rsx! {
            div {
                class: "{class}",
                "data-chart-tooltip": "",
                "data-mode": mode.as_str(),
                {custom}
            }
        };
    }

    let hover_bucket = ctx.effective_hover_bucket();
    let scene = ctx.scene.read();
    let is_sequential = scene.hit_mode == HitMode::CartesianX;
    let hide_label = *ctx.hide_tooltip_label.read();
    let show_total = *ctx.show_tooltip_total.read();
    let indicator = *ctx.tooltip_indicator.read();

    if mode == TooltipMode::Inline {
        let bucket = hover_bucket.and_then(|h| scene.hit_buckets.get(h.bucket_idx));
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
                            strong { "{scene.format_row_value(r)}" }
                        }
                    }
                } else {
                    span { "data-tooltip-empty": "", "{empty_label}" }
                }
            }
        };
    }

    let active_pair = match hover_bucket {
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
                "data-chart-sr-live": "",
                style: "position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;",
            }
            div {
                "aria-hidden": "true",
                "data-chart-tooltip": "",
                "data-mode": mode.as_str(),
                "data-active": "false",
                style: "position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;",
            }
        };
    };

    // Only update the pre-mounted live region on keyboard navigation or pinned selection so
    // mousemove never floods screen readers and NVDA/VoiceOver reliably announce changes.
    let announce_live = h.is_keyboard || h.is_selected;
    let sr_announcement = if announce_live {
        let mut s = bucket.label.clone();
        if !bucket.rows.is_empty() {
            s.push_str(": ");
            for (i, r) in bucket.rows.iter().enumerate() {
                if i > 0 {
                    s.push_str(", ");
                }
                s.push_str(&r.name);
                s.push(' ');
                s.push_str(&scene.format_row_value(r));
            }
        }
        s
    } else {
        String::new()
    };

    let style_pos = if mode == TooltipMode::Cursor && !h.is_selected && !h.is_keyboard {
        let (cx, cy) = (*ctx.hover_pointer.read()).unwrap_or_else(|| {
            (
                bucket.x.unwrap_or(scene.width * 0.5),
                bucket.y.unwrap_or(28.0),
            )
        });
        format!(
            "position:fixed;left:clamp(10px, {:.0}px, calc(100vw - 240px));top:clamp(12px, {:.0}px, calc(100vh - 160px));pointer-events:none;",
            cx + 14.0,
            cy - 36.0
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
            "data-chart-sr-live": "",
            style: "position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;",
            "{sr_announcement}"
        }
        div {
            role: "tooltip",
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
                        span { "data-tooltip-value": "", "{scene.format_row_value(r)}" }
                    }
                }
            }

            if show_total && bucket.rows.len() > 1 {
                div { "data-tooltip-footer": "",
                    span { "{total_label}" }
                    strong { "{total_formatted}" }
                }
            } else if let Some(vs_avg) = meta.vs_avg_pct {
                div { "data-tooltip-footer": "",
                    span { "{vs_avg_label}" }
                    strong {
                        if vs_avg >= 0.0 { "+{vs_avg:.1}%" } else { "{vs_avg:.1}%" }
                    }
                }
            }
        }
    }
}
