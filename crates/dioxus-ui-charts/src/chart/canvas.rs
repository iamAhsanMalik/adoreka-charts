//! `chart::Canvas` — renders `Rc<SceneIr>` to pure SVG (universal: Web/Desktop/Mobile/SSR/Blitz)
//! or HiDPI HTML5 Canvas2D (`wasm32`, 1 DOM node for 50K+ raw marks, zero `document::eval`)
//! with viewBox-scaled `O(log N)` binary-search hit-testing, zero-clone `HoverState`, an isolated
//! `ChartHoverOverlay` component so pointer moves never re-render static chart geometry,
//! `data-part` theming hooks, a visually-hidden accessible data table fallback, and Dioxus 0.8
//! `NamedKey` navigation.

use std::rc::Rc;
#[cfg(target_arch = "wasm32")]
use std::sync::atomic::{AtomicU64, Ordering};

use adoreka_charts::{
    HitMode, SceneOp, TextKind, TooltipMode, compute_peak_callout, hit_test_scene_index,
};
use dioxus::prelude::*;

use crate::chart::context::{HoverState, use_chart};

#[cfg(target_arch = "wasm32")]
static NEXT_CANVAS_ID: AtomicU64 = AtomicU64::new(1);

#[cfg(target_arch = "wasm32")]
fn next_canvas_id() -> String {
    let id = NEXT_CANVAS_ID.fetch_add(1, Ordering::Relaxed);
    format!("dx-chart-canvas-{id}")
}

#[cfg(not(target_arch = "wasm32"))]
fn next_canvas_id() -> String {
    String::new()
}

#[cfg(target_arch = "wasm32")]
fn resolve_canvas_paint<'a>(
    paint: &'a adoreka_charts::Paint,
    fg_color: &'a str,
    surface_color: &'a str,
    candle_up: &'a str,
    candle_down: &'a str,
) -> Option<(&'a str, f64)> {
    use adoreka_charts::Paint;
    match paint {
        Paint::None | Paint::Gradient(_) => None,
        Paint::Grid => Some((fg_color, 0.14)),
        Paint::GridStrong => Some((fg_color, 0.26)),
        Paint::Surface => Some((surface_color, 1.0)),
        Paint::CandleUp => Some((candle_up, 1.0)),
        Paint::CandleDown => Some((candle_down, 1.0)),
        Paint::Color(c) => Some((c.as_str(), 1.0)),
    }
}

/// Pure-Rust `web-sys` HTML5 Canvas2D renderer for `SceneIr` (zero `document::eval`).
/// Supports HiDPI `devicePixelRatio` scaling, CSS variable resolution, `CanvasGradient` area
/// fills, `Path2d` vector curves, circles, dashed gridlines, and crisp axis/value labels.
#[cfg(target_arch = "wasm32")]
fn draw_scene_to_canvas2d(canvas_id: &str, scene: &adoreka_charts::SceneIr) {
    use adoreka_charts::{Paint, TextAlign};
    use std::collections::HashMap;
    use wasm_bindgen::{JsCast, JsValue};

    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let Some(el) = document.get_element_by_id(canvas_id) else {
        return;
    };
    let Ok(canvas) = el.dyn_into::<web_sys::HtmlCanvasElement>() else {
        return;
    };

    let dpr = window.device_pixel_ratio().clamp(1.0, 3.0);
    let target_w = (scene.width * dpr).round().max(1.0) as u32;
    let target_h = (scene.height * dpr).round().max(1.0) as u32;
    if canvas.width() != target_w {
        canvas.set_width(target_w);
    }
    if canvas.height() != target_h {
        canvas.set_height(target_h);
    }

    let Ok(Some(ctx_obj)) = canvas.get_context("2d") else {
        return;
    };
    let Ok(ctx) = ctx_obj.dyn_into::<web_sys::CanvasRenderingContext2d>() else {
        return;
    };

    let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    ctx.clear_rect(0.0, 0.0, scene.width, scene.height);

    // Resolve inherited text color and optional CSS theme tokens
    let (fg_color, surface_color, candle_up, candle_down) = window
        .get_computed_style(&canvas)
        .ok()
        .flatten()
        .map(|st| {
            let fg = st
                .get_property_value("color")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "#e4e4e7".to_string());
            let surf = st
                .get_property_value("--dx-chart-surface")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "#09090b".to_string());
            let up = st
                .get_property_value("--dx-chart-candle-up")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "#22c55e".to_string());
            let down = st
                .get_property_value("--dx-chart-candle-down")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "#f43f5e".to_string());
            (fg, surf, up, down)
        })
        .unwrap_or_else(|| {
            (
                "#e4e4e7".to_string(),
                "#09090b".to_string(),
                "#22c55e".to_string(),
                "#f43f5e".to_string(),
            )
        });

    let mut gradients: HashMap<&str, web_sys::CanvasGradient> =
        HashMap::with_capacity(scene.gradients.len());
    let grad_top = scene.plot_box.y;
    let grad_bot = (scene.plot_box.y + scene.plot_box.h).max(grad_top + 1.0);
    for g in &scene.gradients {
        let cg = ctx.create_linear_gradient(0.0, grad_top, 0.0, grad_bot);
        let top_col = hex_with_alpha(&g.color, g.top_opacity);
        let bot_col = hex_with_alpha(&g.color, g.bot_opacity);
        let _ = cg.add_color_stop(0.0, &top_col);
        let _ = cg.add_color_stop(1.0, &bot_col);
        gradients.insert(g.id.as_str(), cg);
    }

    let dash_val = JsValue::from_f64(3.0);
    let dash_on = js_sys::Array::of2(&dash_val, &dash_val);
    let dash_off = js_sys::Array::new();

    for op in &scene.ops {
        match op {
            SceneOp::Line {
                x1,
                y1,
                x2,
                y2,
                stroke,
                stroke_width,
                dashed,
            } => {
                if let Some((col, alpha)) = resolve_canvas_paint(
                    stroke,
                    &fg_color,
                    &surface_color,
                    &candle_up,
                    &candle_down,
                ) {
                    ctx.set_global_alpha(alpha);
                    ctx.set_stroke_style_str(col);
                    ctx.set_line_width(*stroke_width);
                    let _ = ctx.set_line_dash(if *dashed { &dash_on } else { &dash_off });
                    ctx.begin_path();
                    ctx.move_to(*x1, *y1);
                    ctx.line_to(*x2, *y2);
                    ctx.stroke();
                }
            }
            SceneOp::Path {
                d,
                fill,
                fill_opacity,
                stroke,
                stroke_width,
            } => {
                if d.is_empty() {
                    continue;
                }
                let Ok(path) = web_sys::Path2d::new_with_path_string(d) else {
                    continue;
                };
                match fill {
                    Paint::None => {}
                    Paint::Gradient(id) => {
                        if let Some(grad) = gradients.get(id.as_str()) {
                            ctx.set_global_alpha(*fill_opacity);
                            ctx.set_fill_style_canvas_gradient(grad);
                            ctx.fill_with_path_2d(&path);
                        }
                    }
                    other => {
                        if let Some((col, alpha)) = resolve_canvas_paint(
                            other,
                            &fg_color,
                            &surface_color,
                            &candle_up,
                            &candle_down,
                        ) {
                            ctx.set_global_alpha(alpha * *fill_opacity);
                            ctx.set_fill_style_str(col);
                            ctx.fill_with_path_2d(&path);
                        }
                    }
                }
                if *stroke_width > 0.0
                    && let Some((col, alpha)) = resolve_canvas_paint(
                        stroke,
                        &fg_color,
                        &surface_color,
                        &candle_up,
                        &candle_down,
                    )
                {
                    ctx.set_global_alpha(alpha);
                    ctx.set_stroke_style_str(col);
                    ctx.set_line_width(*stroke_width);
                    let _ = ctx.set_line_dash(&dash_off);
                    ctx.stroke_with_path(&path);
                }
            }
            SceneOp::Circle {
                cx,
                cy,
                r,
                fill,
                fill_opacity,
                stroke,
                stroke_width,
            } => {
                ctx.begin_path();
                let _ = ctx.arc(*cx, *cy, *r, 0.0, std::f64::consts::TAU);
                if let Some((col, alpha)) = resolve_canvas_paint(
                    fill,
                    &fg_color,
                    &surface_color,
                    &candle_up,
                    &candle_down,
                ) {
                    ctx.set_global_alpha(alpha * *fill_opacity);
                    ctx.set_fill_style_str(col);
                    ctx.fill();
                }
                if *stroke_width > 0.0
                    && let Some((col, alpha)) = resolve_canvas_paint(
                        stroke,
                        &fg_color,
                        &surface_color,
                        &candle_up,
                        &candle_down,
                    )
                {
                    ctx.set_global_alpha(alpha);
                    ctx.set_stroke_style_str(col);
                    ctx.set_line_width(*stroke_width);
                    let _ = ctx.set_line_dash(&dash_off);
                    ctx.stroke();
                }
            }
            SceneOp::Text {
                x,
                y,
                text,
                align,
                kind,
            } => {
                let (alpha, font) = match kind {
                    TextKind::Kpi => (1.0, "700 24px system-ui, sans-serif"),
                    TextKind::Value => (0.92, "600 11px system-ui, sans-serif"),
                    TextKind::Axis => (0.68, "500 10.5px system-ui, sans-serif"),
                };
                ctx.set_global_alpha(alpha);
                ctx.set_fill_style_str(&fg_color);
                ctx.set_font(font);
                ctx.set_text_align(match align {
                    TextAlign::Start => "left",
                    TextAlign::Middle => "center",
                    TextAlign::End => "right",
                });
                let _ = ctx.fill_text(text, *x, *y);
            }
        }
    }
    ctx.set_global_alpha(1.0);
}

#[cfg(target_arch = "wasm32")]
fn hex_with_alpha(color: &str, alpha: f64) -> String {
    let trimmed = color.trim();
    if let Some(hex) = trimmed.strip_prefix('#')
        && hex.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&hex[0..2], 16),
            u8::from_str_radix(&hex[2..4], 16),
            u8::from_str_radix(&hex[4..6], 16),
        )
    {
        return format!("rgba({r}, {g}, {b}, {:.3})", alpha.clamp(0.0, 1.0));
    }
    trimmed.to_string()
}

/// Headless chart surface supporting both pure SVG and HiDPI HTML5 Canvas2D (`wasm32`)
/// with an isolated hover overlay, `data-part` styling hooks, keyboard navigation, and
/// screen-reader data table fallback.
#[component]
pub fn Canvas(
    #[props(default)] class: String,
    #[props(default)] aria_label: Option<String>,
) -> Element {
    let mut ctx = use_chart();
    let scene = Rc::clone(&ctx.scene.read());
    let is_canvas = ctx.active_renderer() == "canvas";
    let canvas_id = use_signal(next_canvas_id);
    let mut surface_rect = use_signal(|| None::<(f64, f64, f64, f64)>);
    let mut mounted_surface = use_signal(|| None::<Rc<MountedData>>);

    #[cfg(target_arch = "wasm32")]
    {
        let cid = canvas_id;
        use_effect(move || {
            if ctx.active_renderer() == "canvas" {
                let sc = Rc::clone(&ctx.scene.read());
                let id = cid.read().clone();
                draw_scene_to_canvas2d(&id, &sc);
            }
        });
    }

    let on_key_down = move |evt: KeyboardEvent| {
        let sc = Rc::clone(&ctx.scene.peek());
        let buckets = &sc.hit_buckets;
        if buckets.is_empty() {
            return;
        }
        let cur_idx = (*ctx.hover_state.peek()).map(|h| h.bucket_idx);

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
                if ctx.hover_state.peek().is_some() {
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
            let (cx, cy) = if let Some((left, top, rw, rh)) = *surface_rect.peek() {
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
                bucket_idx: idx,
                client_x: cx,
                client_y: cy,
                is_synced: false,
            }));
        }
    };

    let on_pointer = move |evt: PointerEvent| {
        let sc = Rc::clone(&ctx.scene.peek());
        let coords = evt.element_coordinates();
        let (vx, vy) = if let Some((_, _, rw, rh)) = *surface_rect.peek() {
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
            let same_bucket =
                (*ctx.hover_state.peek()).is_some_and(|h| !h.is_synced && h.bucket_idx == idx);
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
                bucket_idx: idx,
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
    let cid_str = canvas_id.read().clone();
    let canvas_style = format!(
        "display:block;width:100%;height:auto;aspect-ratio:{} / {};",
        scene.width, scene.height
    );

    rsx! {
        div {
            "data-chart-canvas-wrap": "",
            style: "position:relative;",
            class: "{class}",
            if is_canvas {
                canvas {
                    id: "{cid_str}",
                    "data-chart-canvas": "",
                    "data-renderer": "canvas",
                    tabindex: "0",
                    role: "img",
                    "aria-roledescription": "interactive chart",
                    "aria-label": "{resolved_label}",
                    style: "{canvas_style}",
                    onmounted: move |evt| async move {
                        let data = evt.data();
                        mounted_surface.set(Some(data.clone()));
                        if let Ok(rect) = data.get_client_rect().await {
                            surface_rect.set(Some((
                                rect.origin.x,
                                rect.origin.y,
                                rect.size.width,
                                rect.size.height,
                            )));
                        }
                        #[cfg(target_arch = "wasm32")]
                        {
                            let sc = Rc::clone(&ctx.scene.peek());
                            let id = canvas_id.peek().clone();
                            draw_scene_to_canvas2d(&id, &sc);
                        }
                    },
                    onpointerenter: move |_| async move {
                        if let Some(data) = mounted_surface.peek().clone()
                            && let Ok(rect) = data.get_client_rect().await
                        {
                            let next = (
                                rect.origin.x,
                                rect.origin.y,
                                rect.size.width,
                                rect.size.height,
                            );
                            surface_rect.set(Some(next));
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
                }
                svg {
                    "data-chart-overlay-svg": "",
                    "aria-hidden": "true",
                    view_box: "{view_box}",
                    style: "position:absolute;inset:0;width:100%;height:100%;pointer-events:none;",
                    ChartHoverOverlay {}
                }
            } else {
                svg {
                    "data-chart-canvas": "",
                    "data-renderer": "svg",
                    tabindex: "0",
                    role: "img",
                    "aria-roledescription": "interactive chart",
                    "aria-label": "{resolved_label}",
                    view_box: "{view_box}",
                    onmounted: move |evt| async move {
                        let data = evt.data();
                        mounted_surface.set(Some(data.clone()));
                        if let Ok(rect) = data.get_client_rect().await {
                            surface_rect.set(Some((
                                rect.origin.x,
                                rect.origin.y,
                                rect.size.width,
                                rect.size.height,
                            )));
                        }
                    },
                    onpointerenter: move |_| async move {
                        if let Some(data) = mounted_surface.peek().clone()
                            && let Ok(rect) = data.get_client_rect().await
                        {
                            let next = (
                                rect.origin.x,
                                rect.origin.y,
                                rect.size.width,
                                rect.size.height,
                            );
                            let changed = match *surface_rect.peek() {
                                Some((x, y, w, h)) => {
                                    (x - next.0).abs() > 0.5
                                        || (y - next.1).abs() > 0.5
                                        || (w - next.2).abs() > 0.5
                                        || (h - next.3).abs() > 0.5
                                }
                                None => true,
                            };
                            if changed {
                                surface_rect.set(Some(next));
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

                    // Static Scene IR Layer — never re-renders on pointer hover
                    g { "data-chart-scene": "",
                        for (idx, op) in scene.ops.iter().enumerate() {
                            match op {
                                SceneOp::Line { x1, y1, x2, y2, stroke, stroke_width, dashed } => rsx! {
                                    line {
                                        key: "l-{idx}",
                                        "data-part": if stroke.is_grid() { "grid" } else { "mark" },
                                        x1: "{x1}",
                                        y1: "{y1}",
                                        x2: "{x2}",
                                        y2: "{y2}",
                                        stroke: "{stroke.as_svg()}",
                                        stroke_opacity: "{stroke.stroke_opacity()}",
                                        stroke_width: "{stroke_width}",
                                        stroke_dasharray: if *dashed { Some("3 3") } else { None },
                                    }
                                },
                                SceneOp::Path { d, fill, fill_opacity, stroke, stroke_width } => rsx! {
                                    path {
                                        key: "p-{idx}",
                                        "data-part": "mark",
                                        d: "{d}",
                                        fill: "{fill.as_svg()}",
                                        fill_opacity: "{fill_opacity}",
                                        stroke: "{stroke.as_svg()}",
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
                                        fill: "{fill.as_svg()}",
                                        fill_opacity: "{fill_opacity}",
                                        stroke: "{stroke.as_svg()}",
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
            }

            // Visually-hidden accessible data table (capped at 64 rows so 10K+ plots stay lightweight)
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
                        for b in scene.hit_buckets.iter().take(64) {
                            tr { key: "sr-{b.index}",
                                th { scope: "row", "{b.label}" }
                                td {
                                    for (ri, r) in b.rows.iter().enumerate() {
                                        if ri > 0 { ", " }
                                        "{r.name}: {r.display_value()}"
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
#[component]
fn ChartHoverOverlay() -> Element {
    let ctx = use_chart();
    let scene = Rc::clone(&ctx.scene.read());
    let hover = ctx.effective_hover();
    let show_callouts = *ctx.show_callouts.read();

    let active_bucket = hover.and_then(|h| scene.hit_buckets.get(h.bucket_idx));
    let peak_callout = if show_callouts && active_bucket.is_none() {
        compute_peak_callout(&scene)
    } else {
        None
    };

    rsx! {
        if let Some(bucket) = active_bucket {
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
