//! Isolated reactive overlay component for hover crosshairs, pinned click-to-highlight
//! selection bands/arcs/halos, drag-brush preview windows, and idle peak callouts.

use std::rc::Rc;

use adoreka_charts_core::{HitMode, compute_peak_callout, donut_arc_path};
use dioxus::prelude::*;

use crate::chart::context::use_chart;

#[component]
pub(crate) fn ChartHoverOverlay() -> Element {
    let ctx = use_chart();
    let scene = Rc::clone(&ctx.scene.read());
    let hover = ctx.effective_hover_bucket();
    let selected_idx = *ctx.selected_bucket.read();
    let brush_preview = *ctx.brush_preview.read();
    let show_callouts = *ctx.show_callouts.read();

    let selected_bucket = selected_idx.and_then(|idx| scene.hit_buckets.get(idx));
    let active_bucket = hover.and_then(|h| scene.hit_buckets.get(h.bucket_idx));
    let peak_callout = if show_callouts
        && active_bucket.is_none()
        && selected_bucket.is_none()
        && brush_preview.is_none()
    {
        compute_peak_callout(&scene)
    } else {
        None
    };

    let n_buckets = scene.hit_buckets.len().max(1);
    let band_w = (scene.plot_box.w / (n_buckets as f64)).clamp(14.0, 52.0);
    let band_h = (scene.plot_box.h / (n_buckets as f64)).clamp(14.0, 34.0);

    rsx! {
        // Active drag-to-zoom brush selection window
        if let Some((bx0, bx1)) = brush_preview {
            {
                let left = bx0.min(bx1);
                let width = (bx1 - bx0).abs().max(2.0);
                rsx! {
                    g { "data-chart-brush": "",
                        rect {
                            x: "{left}",
                            y: "{scene.plot_box.y}",
                            width: "{width}",
                            height: "{scene.plot_box.h}",
                            fill: "var(--dx-accent, #6366f1)",
                            fill_opacity: "0.2",
                            stroke: "var(--dx-accent, #6366f1)",
                            stroke_width: "1.4",
                            stroke_dasharray: "4 2",
                        }
                    }
                }
            }
        }

        // Pinned click-to-highlight selection layer
        if let Some(sel) = selected_bucket {
            g {
                "data-chart-selection": "",
                "data-selected-index": "{sel.index}",
                "data-selected-label": "{sel.label}",
                match scene.hit_mode {
                    HitMode::CartesianX => rsx! {
                        if let Some(bx) = sel.x {
                            rect {
                                "data-part": "selection-band",
                                x: "{(bx - band_w * 0.5).max(scene.plot_box.x)}",
                                y: "{scene.plot_box.y}",
                                width: "{band_w.min(scene.plot_box.w)}",
                                height: "{scene.plot_box.h}",
                                rx: "4",
                                fill: "var(--dx-accent, #6366f1)",
                                fill_opacity: "0.14",
                            }
                            line {
                                "data-part": "selection-line",
                                x1: "{bx}",
                                y1: "{scene.plot_box.y}",
                                x2: "{bx}",
                                y2: "{scene.plot_box.y + scene.plot_box.h}",
                                stroke: "var(--dx-accent, #6366f1)",
                                stroke_opacity: "0.75",
                                stroke_width: "1.6",
                            }
                        }
                        for (ri, row) in sel.rows.iter().enumerate() {
                            if let (Some(px), Some(py)) = (row.px, row.py) {
                                g { key: "sel-{ri}",
                                    circle {
                                        cx: "{px}",
                                        cy: "{py}",
                                        r: "9.0",
                                        fill: "{row.color}",
                                        fill_opacity: "0.24",
                                    }
                                    circle {
                                        "data-part": "selection-dot",
                                        cx: "{px}",
                                        cy: "{py}",
                                        r: "5.6",
                                        fill: "{row.color}",
                                        stroke: "#ffffff",
                                        stroke_width: "2.2",
                                    }
                                }
                            }
                        }
                    },
                    HitMode::CartesianY => rsx! {
                        if let Some(by) = sel.y {
                            rect {
                                "data-part": "selection-band",
                                x: "{scene.plot_box.x}",
                                y: "{(by - band_h * 0.5).max(scene.plot_box.y)}",
                                width: "{scene.plot_box.w}",
                                height: "{band_h.min(scene.plot_box.h)}",
                                rx: "4",
                                fill: "var(--dx-accent, #6366f1)",
                                fill_opacity: "0.14",
                            }
                        }
                        for (ri, row) in sel.rows.iter().enumerate() {
                            if let (Some(px), Some(py)) = (row.px, row.py) {
                                circle {
                                    key: "sy-{ri}",
                                    "data-part": "selection-dot",
                                    cx: "{px}",
                                    cy: "{py}",
                                    r: "5.8",
                                    fill: "{row.color}",
                                    stroke: "#ffffff",
                                    stroke_width: "2.2",
                                }
                            }
                        }
                    },
                    HitMode::PolarSlice => {
                        let col = sel
                            .rows
                            .first()
                            .map(|r| r.color.as_ref())
                            .unwrap_or("#6366f1");
                        let arc_d = if let (Some(in_r), Some(out_r), Some(s), Some(e)) =
                            (sel.in_r, sel.out_r, sel.start_deg, sel.end_deg)
                        {
                            Some(donut_arc_path(
                                scene.width * 0.5,
                                scene.height * 0.5,
                                in_r,
                                out_r + 3.0,
                                s + 90.0,
                                e + 90.0,
                            ))
                        } else {
                            None
                        };
                        rsx! {
                            if let Some(d) = arc_d {
                                path {
                                    "data-part": "selection-slice",
                                    d: "{d}",
                                    fill: "{col}",
                                    fill_opacity: "1.0",
                                    stroke: "#ffffff",
                                    stroke_width: "2.4",
                                }
                            }
                        }
                    }
                    HitMode::PolarRing => {
                        let col = sel
                            .rows
                            .first()
                            .map(|r| r.color.as_ref())
                            .unwrap_or("#6366f1");
                        let (cx, cy) = if scene.plot_box.w > 0.0 && scene.plot_box.h > 0.0 {
                            (
                                scene.plot_box.x + scene.plot_box.w * 0.5,
                                scene.plot_box.y + scene.plot_box.h * 0.5,
                            )
                        } else {
                            (scene.width * 0.5, scene.height * 0.5)
                        };
                        let arc_d = if let (Some(in_r), Some(out_r), Some(s), Some(e)) =
                            (sel.in_r, sel.out_r, sel.start_deg, sel.end_deg)
                        {
                            Some(donut_arc_path(cx, cy, in_r, out_r + 1.5, s, e))
                        } else {
                            None
                        };
                        rsx! {
                            if let Some(d) = arc_d {
                                path {
                                    "data-part": "selection-ring",
                                    d: "{d}",
                                    fill: "{col}",
                                    fill_opacity: "1.0",
                                    stroke: "#ffffff",
                                    stroke_width: "2.0",
                                }
                            }
                        }
                    }
                    HitMode::PolarRadar => rsx! {
                        if let (Some(ax), Some(ay)) = (sel.x, sel.y) {
                            line {
                                "data-part": "selection-line",
                                x1: "{scene.width * 0.5}",
                                y1: "{scene.height * 0.5}",
                                x2: "{ax}",
                                y2: "{ay}",
                                stroke: "var(--dx-accent, #6366f1)",
                                stroke_width: "2.0",
                            }
                            circle {
                                "data-part": "selection-dot",
                                cx: "{ax}",
                                cy: "{ay}",
                                r: "6.0",
                                fill: "var(--dx-accent, #6366f1)",
                                stroke: "#ffffff",
                                stroke_width: "2.0",
                            }
                        }
                    },
                    _ => rsx! {},
                }
            }
        }

        // Ephemeral pointer/keyboard hover overlay
        if let Some(bucket) = active_bucket {
            if selected_bucket.is_none_or(|s| s.index != bucket.index) {
                g { "data-chart-overlay": "",
                    match scene.hit_mode {
                        HitMode::CartesianX => rsx! {
                            if let Some(bx) = bucket.x {
                                line {
                                    "data-part": "crosshair",
                                    x1: "{bx}",
                                    y1: "{scene.plot_box.y}",
                                    x2: "{bx}",
                                    y2: "{scene.plot_box.y + scene.plot_box.h}",
                                    stroke: "currentColor",
                                    stroke_opacity: "0.28",
                                    stroke_width: "1.2",
                                    stroke_dasharray: "3 3",
                                }
                            }
                            for (ri, row) in bucket.rows.iter().enumerate() {
                                if let (Some(px), Some(py)) = (row.px, row.py) {
                                    circle {
                                        key: "hr-{ri}",
                                        "data-part": "hover-dot",
                                        cx: "{px}",
                                        cy: "{py}",
                                        r: "4.8",
                                        fill: "{row.color}",
                                        stroke: "var(--dx-chart-surface, #09090b)",
                                        stroke_width: "2",
                                    }
                                }
                            }
                        },
                        HitMode::CartesianY => rsx! {
                            if let Some(by) = bucket.y {
                                line {
                                    "data-part": "crosshair",
                                    x1: "{scene.plot_box.x}",
                                    y1: "{by}",
                                    x2: "{scene.plot_box.x + scene.plot_box.w}",
                                    y2: "{by}",
                                    stroke: "currentColor",
                                    stroke_opacity: "0.28",
                                    stroke_width: "1.2",
                                    stroke_dasharray: "3 3",
                                }
                            }
                            for (ri, row) in bucket.rows.iter().enumerate() {
                                if let (Some(px), Some(py)) = (row.px, row.py) {
                                    circle {
                                        key: "hy-{ri}",
                                        "data-part": "hover-dot",
                                        cx: "{px}",
                                        cy: "{py}",
                                        r: "4.8",
                                        fill: "{row.color}",
                                        stroke: "var(--dx-chart-surface, #09090b)",
                                        stroke_width: "2",
                                    }
                                }
                            }
                        },
                        HitMode::PolarSlice | HitMode::PolarRing | HitMode::PolarRadar => rsx! {
                            for (ri, row) in bucket.rows.iter().enumerate() {
                                if let (Some(px), Some(py)) = (row.px, row.py) {
                                    circle {
                                        key: "hp-{ri}",
                                        "data-part": "hover-dot",
                                        cx: "{px}",
                                        cy: "{py}",
                                        r: "5.2",
                                        fill: "{row.color}",
                                        stroke: "var(--dx-chart-surface, #09090b)",
                                        stroke_width: "2",
                                    }
                                }
                            }
                        },
                        _ => rsx! {},
                    }
                }
            }
        }

        if let Some(c) = peak_callout {
            g { "data-chart-callout": "",
                circle { cx: "{c.ax}", cy: "{c.ay}", r: "3.4", fill: "{c.color}" }
                line {
                    x1: "{c.ax}",
                    y1: "{c.ay}",
                    x2: "{c.ex}",
                    y2: "{c.ey}",
                    stroke: "{c.color}",
                    stroke_width: "1.3",
                    stroke_dasharray: "2.5 2",
                }
                rect {
                    x: "{c.tx}",
                    y: "{c.ty}",
                    width: "{c.box_w}",
                    height: "22",
                    rx: "7",
                    fill: "var(--dx-chart-surface, #09090b)",
                    stroke: "{c.color}",
                    stroke_width: "1.1",
                }
                text {
                    x: "{c.tx + c.box_w * 0.5}",
                    y: "{c.ty + 14.5}",
                    text_anchor: "middle",
                    fill: "currentColor",
                    font_size: "10",
                    font_weight: "600",
                    "{c.text}"
                }
            }
        }
    }
}
