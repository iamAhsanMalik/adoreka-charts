//! `chart::Canvas` — renders `Rc<SceneIr>` to pure SVG (Blitz/SSR/Web/Desktop) with
//! viewBox-scaled O(log N) binary-search hit-testing, an isolated `ChartHoverOverlay`
//! component so pointer moves never re-render static SVG geometry, `data-part` theming hooks,
//! a visually-hidden accessible data table fallback, and Dioxus 0.8 `NamedKey` navigation.

use std::rc::Rc;

use adoreka_charts::{
    HitMode, SceneOp, TextKind, TooltipMode, compute_peak_callout, hit_test_scene_index,
};
use dioxus::prelude::*;

use crate::chart::context::{HoverState, use_chart};

/// Headless SVG chart surface with isolated hover overlay, `data-part` styling hooks,
/// keyboard navigation, and screen-reader data table fallback.
#[component]
pub fn Canvas(
    #[props(default)] class: String,
    #[props(default)] aria_label: Option<String>,
) -> Element {
    let mut ctx = use_chart();
    // O(1) Rc::clone — zero deep-copy of scene ops, paths, or hit buckets.
    let scene = Rc::clone(&ctx.scene.read());
    let mut svg_rect = use_signal(|| None::<(f64, f64, f64, f64)>);
    let mut mounted_svg = use_signal(|| None::<Rc<MountedData>>);

    let on_key_down = move |evt: KeyboardEvent| {
        let sc = Rc::clone(&ctx.scene.read());
        let buckets = &sc.hit_buckets;
        if buckets.is_empty() {
            return;
        }
        let cur_idx = ctx
            .hover_state
            .read()
            .as_ref()
            .and_then(|h| buckets.iter().position(|b| b.index == h.bucket.index));

        let next_idx = match evt.key() {
            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => {
                evt.prevent_default();
                Some(cur_idx.map(|i| (i + 1) % buckets.len()).unwrap_or(0))
            }
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => {
                evt.prevent_default();
                Some(match cur_idx {
                    Some(0) | None => buckets.len() - 1,
                    Some(i) => i - 1,
                })
            }
            Key::Named(NamedKey::Home) => {
                evt.prevent_default();
                Some(0)
            }
            Key::Named(NamedKey::End) => {
                evt.prevent_default();
                Some(buckets.len() - 1)
            }
            Key::Named(NamedKey::Escape) => {
                if ctx.hover_state.read().is_some() {
                    evt.prevent_default();
                    ctx.set_hover(None);
                }
                return;
            }
            _ => return,
        };

        if let Some(idx) = next_idx {
            let bx = buckets[idx].x.unwrap_or(sc.width * 0.5);
            let by = buckets[idx].y.unwrap_or(sc.height * 0.3);
            let (cx, cy) = if let Some((left, top, rw, rh)) = *svg_rect.read() {
                let scale = if sc.width > 0.0 && sc.height > 0.0 {
                    (rw / sc.width).min(rh / sc.height).max(1e-6)
                } else {
                    1.0
                };
                let ox = (rw - sc.width * scale) * 0.5;
                let oy = (rh - sc.height * scale) * 0.5;
                (left + ox + bx * scale, top + oy + by * scale)
            } else {
                (bx, by)
            };
            ctx.set_hover(Some(HoverState {
                bucket: buckets[idx].clone(),
                client_x: cx,
                client_y: cy,
                is_synced: false,
            }));
        }
    };

    let on_pointer = move |evt: PointerEvent| {
        let sc = Rc::clone(&ctx.scene.peek());
        let coords = evt.element_coordinates();
        let (vx, vy) = if let Some((_, _, rw, rh)) = *svg_rect.peek() {
            if rw > 1.0 && rh > 1.0 && sc.width > 0.0 && sc.height > 0.0 {
                let scale = (rw / sc.width).min(rh / sc.height).max(1e-6);
                let ox = (rw - sc.width * scale) * 0.5;
                let oy = (rh - sc.height * scale) * 0.5;
                ((coords.x - ox) / scale, (coords.y - oy) / scale)
            } else {
                (coords.x, coords.y)
            }
        } else {
            (coords.x, coords.y)
        };

        if let Some(idx) = hit_test_scene_index(&sc, vx, vy) {
            let client = evt.client_coordinates();
            let target_index = sc.hit_buckets[idx].index;
            let same_bucket = ctx
                .hover_state
                .peek()
                .as_ref()
                .is_some_and(|h| !h.is_synced && h.bucket.index == target_index);
            if same_bucket {
                if *ctx.tooltip_mode.peek() == TooltipMode::Cursor
                    && let Some(h) = ctx.hover_state.write().as_mut()
                {
                    h.client_x = client.x;
                    h.client_y = client.y;
                }
                return;
            }
            ctx.set_hover(Some(HoverState {
                bucket: sc.hit_buckets[idx].clone(),
                client_x: client.x,
                client_y: client.y,
                is_synced: false,
            }));
        } else if ctx.hover_state.peek().is_some() {
            ctx.set_hover(None);
        }
    };

    let view_box = format!("0 0 {} {}", scene.width, scene.height);
    let resolved_label = aria_label.unwrap_or_else(|| {
        format!(
            "Interactive {} chart. Use arrow keys or pointer to inspect data points.",
            ctx.kind.read().as_str()
        )
    });

    rsx! {
        div {
            "data-chart-canvas-wrap": "",
            style: "position:relative;",
            class: "{class}",
            svg {
                "data-chart-canvas": "",
                tabindex: "0",
                role: "img",
                "aria-roledescription": "interactive chart",
                "aria-label": "{resolved_label}",
                view_box: "{view_box}",
                onmounted: move |evt| async move {
                    let data = evt.data();
                    mounted_svg.set(Some(data.clone()));
                    if let Ok(rect) = data.get_client_rect().await {
                        svg_rect.set(Some((
                            rect.origin.x,
                            rect.origin.y,
                            rect.size.width,
                            rect.size.height,
                        )));
                    }
                },
                onpointerenter: move |_| async move {
                    if let Some(data) = mounted_svg.peek().clone()
                        && let Ok(rect) = data.get_client_rect().await
                    {
                        let next = (
                            rect.origin.x,
                            rect.origin.y,
                            rect.size.width,
                            rect.size.height,
                        );
                        let changed = match *svg_rect.peek() {
                            Some((x, y, w, h)) => {
                                (x - next.0).abs() > 0.5
                                    || (y - next.1).abs() > 0.5
                                    || (w - next.2).abs() > 0.5
                                    || (h - next.3).abs() > 0.5
                            }
                            None => true,
                        };
                        if changed {
                            svg_rect.set(Some(next));
                        }
                    }
                },
                onpointermove: on_pointer,
                onpointerdown: on_pointer,
                onpointerleave: move |_| {
                    if ctx.hover_state.peek().is_some() {
                        ctx.set_hover(None);
                    }
                },
                onkeydown: on_key_down,

                if !scene.gradients.is_empty() {
                    defs {
                        for g in scene.gradients.iter() {
                            linearGradient {
                                key: "{g.id}",
                                id: "{g.id}",
                                x1: "0",
                                y1: "0",
                                x2: "0",
                                y2: "1",
                                stop { offset: "0%", stop_color: "{g.color}", stop_opacity: "{g.top_opacity}" }
                                stop { offset: "100%", stop_color: "{g.color}", stop_opacity: "{g.bot_opacity}" }
                            }
                        }
                    }
                }

                // Static Scene IR Layer — never re-renders on pointer hover because
                // hover_state is read exclusively inside ChartHoverOverlay below.
                g { "data-chart-scene": "",
                    for (idx, op) in scene.ops.iter().enumerate() {
                        match op {
                            SceneOp::Line { x1, y1, x2, y2, stroke, stroke_width, dashed } => rsx! {
                                line {
                                    key: "l-{idx}",
                                    "data-part": if stroke == "grid" || stroke == "grid-strong" { "grid" } else { "mark" },
                                    x1: "{x1}",
                                    y1: "{y1}",
                                    x2: "{x2}",
                                    y2: "{y2}",
                                    stroke: if stroke == "grid" { "var(--dx-chart-grid, currentColor)" } else if stroke == "grid-strong" { "var(--dx-chart-grid-strong, currentColor)" } else { "{stroke}" },
                                    stroke_opacity: if stroke == "grid" { "0.14" } else if stroke == "grid-strong" { "0.26" } else { "1" },
                                    stroke_width: "{stroke_width}",
                                    stroke_dasharray: if *dashed { Some("3 3") } else { None },
                                }
                            },
                            SceneOp::Path { d, fill, fill_opacity, stroke, stroke_width } => rsx! {
                                path {
                                    key: "p-{idx}",
                                    "data-part": "mark",
                                    d: "{d}",
                                    fill: "{fill}",
                                    fill_opacity: "{fill_opacity}",
                                    stroke: if stroke == "surface" { "var(--dx-chart-surface, #09090b)" } else { "{stroke}" },
                                    stroke_width: "{stroke_width}",
                                }
                            },
                            SceneOp::Circle { cx, cy, r, fill, fill_opacity, stroke, stroke_width } => rsx! {
                                circle {
                                    key: "c-{idx}",
                                    "data-part": "point",
                                    cx: "{cx}",
                                    cy: "{cy}",
                                    r: "{r}",
                                    fill: "{fill}",
                                    fill_opacity: "{fill_opacity}",
                                    stroke: if stroke == "surface" { "var(--dx-chart-surface, #09090b)" } else { "{stroke}" },
                                    stroke_width: "{stroke_width}",
                                }
                            },
                            SceneOp::Text { x, y, text, align, kind } => rsx! {
                                text {
                                    key: "t-{idx}",
                                    "data-part": "label",
                                    x: "{x}",
                                    y: "{y}",
                                    text_anchor: align.svg_anchor(),
                                    fill: "currentColor",
                                    fill_opacity: match kind { TextKind::Axis => "0.68", TextKind::Value => "0.92", TextKind::Kpi => "1.0" },
                                    font_size: match kind { TextKind::Kpi => "24", TextKind::Value => "11", TextKind::Axis => "10.5" },
                                    font_weight: match kind { TextKind::Kpi => "700", TextKind::Value => "600", TextKind::Axis => "500" },
                                    "{text}"
                                }
                            },
                        }
                    }
                }

                // Isolated hover crosshair, active markers, and idle peak callout layer
                ChartHoverOverlay {}
            }

            // Visually-hidden accessible data table for screen reader navigation
            if !scene.hit_buckets.is_empty() {
                table {
                    "data-chart-a11y-table": "",
                    style: "position:absolute;left:0;top:0;display:block;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip:rect(0,0,0,0);clip-path:inset(50%);white-space:nowrap;border:0;",
                    caption { "{resolved_label}" }
                    thead {
                        tr {
                            th { scope: "col", "Category" }
                            th { scope: "col", "Values" }
                        }
                    }
                    tbody {
                        for b in scene.hit_buckets.iter() {
                            tr { key: "sr-{b.index}",
                                th { scope: "row", "{b.label}" }
                                td {
                                    for (ri, r) in b.rows.iter().enumerate() {
                                        if ri > 0 { ", " }
                                        "{r.name}: {r.value}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Isolated reactive overlay component for hover crosshairs, active markers, and idle peak callouts.
/// Subscribes to `hover_state`, `SyncGroup`, and `show_callouts` independently of `Canvas`
/// so pointer motion never re-renders the static SVG scene layer.
#[component]
fn ChartHoverOverlay() -> Element {
    let ctx = use_chart();
    let scene = Rc::clone(&ctx.scene.read());
    let hover = ctx.effective_hover();
    let show_callouts = *ctx.show_callouts.read();

    let peak_callout = if show_callouts && hover.is_none() {
        compute_peak_callout(&scene)
    } else {
        None
    };

    rsx! {
        if let Some(h) = hover.as_ref() {
            g { "data-chart-overlay": "",
                match scene.hit_mode {
                    HitMode::CartesianX => rsx! {
                        if let Some(bx) = h.bucket.x {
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
                        for (ri, row) in h.bucket.rows.iter().enumerate() {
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
                        if let Some(by) = h.bucket.y {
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
                        for (ri, row) in h.bucket.rows.iter().enumerate() {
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
                        for (ri, row) in h.bucket.rows.iter().enumerate() {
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
