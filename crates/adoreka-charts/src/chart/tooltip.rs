//! `chart::Tooltip` — headless rich analytics tooltip (`Cursor | Pinned | Inline | Off`)
//! with lazy `SceneIr::format_row_value`, smart ARIA announcements (`role="tooltip"` on pointer
//! hover; `role="status"` + `aria-live="polite"` only on keyboard/selection/inline), optional
//! localization labels, GPU-composited `translate3d` cursor positioning with flip hysteresis,
//! and a custom `children` render slot.

use std::cell::Cell;
use std::rc::Rc;

use adoreka_charts_core::{HitMode, TooltipMode, compute_tooltip_analytics};
use dioxus::prelude::*;

use crate::chart::context::use_chart;
use crate::chart::svg_layer::SceneProp;

/// Isolated tooltip body subscribed only to `(scene, bucket_idx)` so cursor pixel movement
/// inside the same bucket never re-runs `compute_tooltip_analytics` or row formatting.
#[component]
fn TooltipAnalyticsBody(
    scene: SceneProp,
    bucket_idx: usize,
    hide_label: bool,
    show_total: bool,
    total_label: String,
    vs_avg_label: String,
) -> Element {
    let Some(bucket) = scene.hit_buckets.get(bucket_idx) else {
        return rsx! {};
    };
    let is_sequential = scene.hit_mode == HitMode::CartesianX;
    let meta = compute_tooltip_analytics(&scene, bucket);

    rsx! {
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
                strong { "{scene.format_value(meta.cur_total)}" }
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
    // Hysteresis state prevents 238px flip-flopping right at the chart midpoint.
    let flipped_left = use_hook(|| Cell::new(false));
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
    let scene_rc = Rc::clone(&ctx.scene.read());
    let hide_label = *ctx.hide_tooltip_label.read();
    let show_total = *ctx.show_tooltip_total.read();
    let indicator = *ctx.tooltip_indicator.read();

    if mode == TooltipMode::Inline {
        let bucket = hover_bucket.and_then(|h| scene_rc.hit_buckets.get(h.bucket_idx));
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
                            strong { "{scene_rc.format_row_value(r)}" }
                        }
                    }
                } else {
                    span { "data-tooltip-empty": "", "{empty_label}" }
                }
            }
        };
    }

    let active_bucket = match hover_bucket {
        Some(h) if !(mode == TooltipMode::Cursor && h.is_synced) => {
            scene_rc.hit_buckets.get(h.bucket_idx).map(|b| (h, b))
        }
        _ => None,
    };

    let sr_announcement = active_bucket
        .filter(|(h, _)| h.is_keyboard || h.is_selected)
        .map(|(_, bucket)| {
            let mut s = bucket.label.clone();
            if !bucket.rows.is_empty() {
                s.push_str(": ");
                for (i, r) in bucket.rows.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(&r.name);
                    s.push(' ');
                    s.push_str(&scene_rc.format_row_value(r));
                }
            }
            s
        })
        .unwrap_or_default();

    let is_active = active_bucket.is_some();
    let style_pos = match active_bucket {
        Some((h, bucket)) if mode == TooltipMode::Cursor && !h.is_selected && !h.is_keyboard => {
            let (cx, cy) = (*ctx.hover_pointer.read()).unwrap_or_else(|| {
                (
                    bucket.x.unwrap_or(scene_rc.width * 0.5),
                    bucket.y.unwrap_or(28.0),
                )
            });
            let flip = if let Some(bx) = bucket.x {
                let prev = flipped_left.get();
                let next = if prev {
                    bx >= scene_rc.width * 0.48
                } else {
                    bx > scene_rc.width * 0.60
                };
                flipped_left.set(next);
                next
            } else {
                false
            };
            let left_px = if flip { cx - 224.0 } else { cx + 14.0 };
            format!(
                "display:block;position:fixed;left:0;top:0;right:auto;bottom:auto;transform:translate3d(clamp(10px, {:.1}px, calc(100vw - 240px)), clamp(12px, {:.1}px, calc(100vh - 160px)), 0);will-change:transform;pointer-events:none;",
                left_px,
                cy - 28.0
            )
        }
        Some(_) => {
            "display:block;position:absolute;left:auto;top:auto;right:14px;bottom:14px;transform:none;pointer-events:none;"
                .to_string()
        }
        None => "display:none;pointer-events:none;".to_string(),
    };
    let is_selected = active_bucket.is_some_and(|(h, _)| h.is_selected);

    // Single `rsx!` block keeps `data-chart-sr-live` mounted continuously across idle <-> active
    // transitions so NVDA/VoiceOver reliably announce the very first keyboard/selection event.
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
            role: if is_active { Some("tooltip") } else { None },
            "aria-hidden": if !is_active { Some("true") } else { None },
            class: "{class}",
            style: "{style_pos}",
            "data-chart-tooltip": "",
            "data-mode": mode.as_str(),
            "data-indicator": if is_active { Some(indicator.as_str()) } else { None },
            "data-selected": if is_active {
                Some(if is_selected { "true" } else { "false" })
            } else {
                None
            },
            "data-active": if is_active { "true" } else { "false" },

            if let Some((h, _)) = active_bucket {
                TooltipAnalyticsBody {
                    scene: SceneProp(scene_rc),
                    bucket_idx: h.bucket_idx,
                    hide_label,
                    show_total,
                    total_label,
                    vs_avg_label,
                }
            }
        }
    }
}
