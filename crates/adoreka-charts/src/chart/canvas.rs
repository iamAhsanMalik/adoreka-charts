//! `chart::Canvas` — renders `Rc<SceneIr>` to pure SVG (universal: Web/Desktop/Mobile/SSR/Blitz)
//! or HiDPI HTML5 Canvas2D (`wasm32`, 1 DOM node for 50K+ raw marks, zero `document::eval`)
//! with click-to-highlight selection (dimming only marks while keeping axis labels at 100%
//! contrast), touch-friendly drag-to-zoom / brush range selection (`touch-action: none`),
//! plot-box clipping, shared dark/light theme & DPR observer, viewBox-scaled `O(log N)`
//! hit-testing, zero-clone `HoverState`, isolated `ChartHoverOverlay`, accessible data table
//! fallback, and Dioxus 0.8 `NamedKey` navigation.

use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use adoreka_charts_core::{HitMode, SceneOp, TextKind, TooltipMode, hit_test_scene_index};
use dioxus::prelude::*;

use crate::chart::context::{HoverState, use_chart};
use crate::chart::overlay::ChartHoverOverlay;

static NEXT_SURFACE_ID: AtomicU64 = AtomicU64::new(1);

fn next_surface_id() -> u64 {
    NEXT_SURFACE_ID.fetch_add(1, Ordering::Relaxed)
}

/// Converts element-local pointer coordinates into logical `SceneIr` viewBox coordinates.
fn element_to_viewbox(
    coords_x: f64,
    coords_y: f64,
    rect: Option<(f64, f64, f64, f64)>,
    scene_w: f64,
    scene_h: f64,
) -> (f64, f64) {
    if let Some((_, _, rw, rh)) = rect
        && rw > 1.0
        && rh > 1.0
        && scene_w > 0.0
        && scene_h > 0.0
    {
        let scale = (rw / scene_w).min(rh / scene_h).max(1e-6);
        let ox = (rw - scene_w * scale) * 0.5;
        let oy = (rh - scene_h * scale) * 0.5;
        return ((coords_x - ox) / scale, (coords_y - oy) / scale);
    }
    (coords_x, coords_y)
}

/// Headless chart surface supporting both pure SVG and HiDPI HTML5 Canvas2D (`wasm32`).
#[component]
pub fn Canvas(
    #[props(default)] class: String,
    #[props(default)] aria_label: Option<String>,
) -> Element {
    let mut ctx = use_chart();
    let scene = Rc::clone(&ctx.scene.read());
    let is_canvas = ctx.active_renderer() == "canvas";
    let has_selection = ctx.has_valid_selection();
    let is_brushable = *ctx.brush_enabled.read() && scene.hit_mode == HitMode::CartesianX;
    let surface_id = use_signal(next_surface_id);
    let mut surface_rect = use_signal(|| None::<(f64, f64, f64, f64)>);
    let mut mounted_surface = use_signal(|| None::<Rc<MountedData>>);
    let mut brush_anchor = use_signal(|| None::<(f64, usize)>);
    let mut did_brush_drag = use_signal(|| false);

    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    let path_cache = use_hook(|| {
        Rc::new(std::cell::RefCell::new(
            crate::chart::canvas2d::Path2dCache::default(),
        ))
    });
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    let last_draw = use_hook(|| {
        Rc::new(std::cell::RefCell::new(
            None::<(std::rc::Weak<adoreka_charts_core::SceneIr>, bool, u32)>,
        ))
    });
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    let theme_tick = use_signal(|| 0u32);
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    let _theme_guard = use_hook(move || Rc::new(crate::chart::theme_bus::subscribe(theme_tick)));
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    {
        let sid = surface_id;
        let cache = Rc::clone(&path_cache);
        let draw_key = Rc::clone(&last_draw);
        use_effect(move || {
            let tick = *theme_tick.read();
            let dim_marks = ctx.has_valid_selection();
            if ctx.active_renderer() == "canvas" {
                let sc = Rc::clone(&ctx.scene.read());
                let weak = Rc::downgrade(&sc);
                let already = draw_key.borrow().as_ref().is_some_and(|(w, d, t)| {
                    std::rc::Weak::ptr_eq(w, &weak) && *d == dim_marks && *t == tick
                });
                if already {
                    return;
                }
                let id = format!("dx-chart-canvas-{}", *sid.read());
                let mut cache_mut = cache.borrow_mut();
                if crate::chart::canvas2d::draw_scene_to_canvas2d(
                    &id,
                    &sc,
                    dim_marks,
                    &mut cache_mut,
                ) {
                    *draw_key.borrow_mut() = Some((weak, dim_marks, tick));
                }
            } else {
                // Reset cached draw state when leaving Canvas mode so switching back redraws.
                *draw_key.borrow_mut() = None;
            }
        });
    }

    let on_key_down = move |evt: KeyboardEvent| {
        let sc = Rc::clone(&ctx.scene.peek());
        let buckets = &sc.hit_buckets;
        if buckets.is_empty() {
            return;
        }
        let cur_idx = (*ctx.hover_state.peek())
            .map(|h| h.bucket_idx)
            .or(*ctx.selected_bucket.peek());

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
            Key::Named(NamedKey::Enter) => {
                if let Some(idx) = cur_idx {
                    evt.prevent_default();
                    ctx.toggle_select_bucket(idx);
                }
                return;
            }
            Key::Character(ref s) if s == " " => {
                if let Some(idx) = cur_idx {
                    evt.prevent_default();
                    ctx.toggle_select_bucket(idx);
                }
                return;
            }
            Key::Named(NamedKey::Escape) => {
                let had_state = ctx.hover_state.peek().is_some()
                    || ctx.selected_bucket.peek().is_some()
                    || ctx.brush_range.peek().is_some();
                if had_state {
                    evt.prevent_default();
                    ctx.set_hover(None);
                    ctx.clear_selection();
                    ctx.reset_zoom();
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
                is_selected: false,
            }));
        }
    };

    let on_pointer_down = move |evt: PointerEvent| {
        let sc = Rc::clone(&ctx.scene.peek());
        let coords = evt.element_coordinates();
        let (vx, vy) = element_to_viewbox(
            coords.x,
            coords.y,
            *surface_rect.peek(),
            sc.width,
            sc.height,
        );
        did_brush_drag.set(false);
        if *ctx.brush_enabled.peek()
            && sc.hit_mode == HitMode::CartesianX
            && let Some(idx) = hit_test_scene_index(&sc, vx, vy)
        {
            let clamped_vx = vx.clamp(sc.plot_box.x, sc.plot_box.x + sc.plot_box.w);
            brush_anchor.set(Some((clamped_vx, idx)));
            return;
        }
        if let Some(idx) = hit_test_scene_index(&sc, vx, vy) {
            let client = evt.client_coordinates();
            ctx.set_hover(Some(HoverState {
                bucket_idx: idx,
                client_x: client.x,
                client_y: client.y,
                is_synced: false,
                is_selected: false,
            }));
        }
    };

    let on_pointer_move = move |evt: PointerEvent| {
        let sc = Rc::clone(&ctx.scene.peek());
        let coords = evt.element_coordinates();
        let (vx, vy) = element_to_viewbox(
            coords.x,
            coords.y,
            *surface_rect.peek(),
            sc.width,
            sc.height,
        );

        let anchor = *brush_anchor.peek();
        if let Some((start_vx, _)) = anchor {
            let clamped_vx = vx.clamp(sc.plot_box.x, sc.plot_box.x + sc.plot_box.w);
            if (clamped_vx - start_vx).abs() > 6.0 {
                did_brush_drag.set(true);
                ctx.brush_preview.set(Some((start_vx, clamped_vx)));
            }
            return;
        }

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
                is_selected: false,
            }));
        } else if ctx.hover_state.peek().is_some() {
            ctx.set_hover(None);
        }
    };

    let on_pointer_up = move |evt: PointerEvent| {
        let anchor = *brush_anchor.peek();
        if let Some((start_vx, start_idx)) = anchor {
            brush_anchor.set(None);
            ctx.brush_preview.set(None);
            let sc = Rc::clone(&ctx.scene.peek());
            let coords = evt.element_coordinates();
            let (vx, vy) = element_to_viewbox(
                coords.x,
                coords.y,
                *surface_rect.peek(),
                sc.width,
                sc.height,
            );
            let clamped_vx = vx.clamp(sc.plot_box.x, sc.plot_box.x + sc.plot_box.w);
            if (clamped_vx - start_vx).abs() > 6.0
                && let Some(end_idx) = hit_test_scene_index(&sc, clamped_vx, vy)
                && end_idx != start_idx
            {
                ctx.apply_brush_subrange(start_idx, end_idx);
            }
        }
    };

    let on_click = move |evt: MouseEvent| {
        if *did_brush_drag.peek() {
            did_brush_drag.set(false);
            return;
        }
        let sc = Rc::clone(&ctx.scene.peek());
        let coords = evt.element_coordinates();
        let (vx, vy) = element_to_viewbox(
            coords.x,
            coords.y,
            *surface_rect.peek(),
            sc.width,
            sc.height,
        );
        if let Some(idx) = hit_test_scene_index(&sc, vx, vy) {
            ctx.toggle_select_bucket(idx);
        } else if ctx.selected_bucket.peek().is_some() {
            ctx.clear_selection();
        }
    };

    let on_pointer_leave = move |_| {
        brush_anchor.set(None);
        if ctx.brush_preview.peek().is_some() {
            ctx.brush_preview.set(None);
        }
        if ctx.hover_state.peek().is_some() {
            ctx.set_hover(None);
        }
    };

    let on_double_click = move |_| {
        if *ctx.brush_enabled.peek() {
            ctx.reset_zoom();
        }
    };

    let on_pointer_enter = move |_| async move {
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
    };

    let view_box = format!("0 0 {} {}", scene.width, scene.height);
    let resolved_label = aria_label.unwrap_or_else(|| {
        format!(
            "Interactive {} chart. Click or use arrow keys and Enter to inspect and highlight data points.",
            ctx.kind.read().as_str()
        )
    });
    let sid_num = *surface_id.read();
    let cid_str = format!("dx-chart-canvas-{sid_num}");
    let clip_id = format!("dx-chart-clip-{sid_num}");
    let clip_url = format!("url(#{clip_id})");
    let cursor_css = if is_brushable { "crosshair" } else { "pointer" };
    let touch_css = if is_brushable {
        "touch-action:none;"
    } else {
        ""
    };
    let canvas_style = format!(
        "display:block;width:100%;height:auto;aspect-ratio:{} / {};cursor:{cursor_css};user-select:none;{touch_css}",
        scene.width, scene.height
    );
    let svg_style = format!("cursor:{cursor_css};user-select:none;{touch_css}");
    let mark_opacity = if has_selection { "0.52" } else { "1" };

    rsx! {
        div {
            "data-chart-canvas-wrap": "",
            "data-has-selection": if has_selection { "true" } else { "false" },
            style: "position:relative;",
            class: "{class}",
            if is_canvas {
                canvas {
                    id: "{cid_str}",
                    "data-chart-canvas": "",
                    "data-renderer": "canvas",
                    tabindex: "0",
                    role: "group",
                    "aria-roledescription": "interactive chart",
                    "aria-label": "{resolved_label}",
                    style: "{canvas_style}",
                    onmounted: move |evt| {
                        #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
                        let mount_cache = Rc::clone(&path_cache);
                        #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
                        let mount_draw_key = Rc::clone(&last_draw);
                        async move {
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
                            #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
                            {
                                let sc = Rc::clone(&ctx.scene.peek());
                                let weak = Rc::downgrade(&sc);
                                let id = format!("dx-chart-canvas-{}", *surface_id.peek());
                                let dim = ctx.has_valid_selection();
                                let tick = *theme_tick.peek();
                                let already = mount_draw_key.borrow().as_ref().is_some_and(
                                    |(w, d, t)| std::rc::Weak::ptr_eq(w, &weak) && *d == dim && *t == tick,
                                );
                                if !already {
                                    let mut cache_mut = mount_cache.borrow_mut();
                                    if crate::chart::canvas2d::draw_scene_to_canvas2d(
                                        &id,
                                        &sc,
                                        dim,
                                        &mut cache_mut,
                                    ) {
                                        *mount_draw_key.borrow_mut() = Some((weak, dim, tick));
                                    }
                                }
                            }
                        }
                    },
                    onpointerenter: on_pointer_enter,
                    onpointermove: on_pointer_move,
                    onpointerdown: on_pointer_down,
                    onpointerup: on_pointer_up,
                    onclick: on_click,
                    ondoubleclick: on_double_click,
                    onpointerleave: on_pointer_leave,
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
                    role: "group",
                    "aria-roledescription": "interactive chart",
                    "aria-label": "{resolved_label}",
                    view_box: "{view_box}",
                    style: "{svg_style}",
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
                    onpointerenter: on_pointer_enter,
                    onpointermove: on_pointer_move,
                    onpointerdown: on_pointer_down,
                    onpointerup: on_pointer_up,
                    onclick: on_click,
                    ondoubleclick: on_double_click,
                    onpointerleave: on_pointer_leave,
                    onkeydown: on_key_down,

                    if !scene.gradients.is_empty() || scene.clip_marks {
                        defs {
                            if scene.clip_marks {
                                clipPath {
                                    id: "{clip_id}",
                                    rect {
                                        x: "{scene.plot_box.x}",
                                        y: "{scene.plot_box.y}",
                                        width: "{scene.plot_box.w}",
                                        height: "{scene.plot_box.h}",
                                    }
                                }
                            }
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

                    // Static Scene IR Layer — dims only marks on selection; axis labels keep full contrast
                    g { "data-chart-scene": "",
                        for (idx, op) in scene.ops.iter().enumerate() {
                            match op {
                                SceneOp::Line { x1, y1, x2, y2, stroke, stroke_width, dashed } => rsx! {
                                    line {
                                        key: "l-{idx}",
                                        "data-part": if stroke.is_grid() { "grid" } else { "mark" },
                                        clip_path: if scene.clip_marks && !stroke.is_grid() { Some(clip_url.as_str()) } else { None },
                                        opacity: if stroke.is_grid() { "1" } else { mark_opacity },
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
                                        clip_path: if scene.clip_marks { Some(clip_url.as_str()) } else { None },
                                        opacity: "{mark_opacity}",
                                        style: "transition:opacity 160ms ease;",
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
                                        clip_path: if scene.clip_marks { Some(clip_url.as_str()) } else { None },
                                        opacity: "{mark_opacity}",
                                        style: "transition:opacity 160ms ease;",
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
                                        opacity: "1",
                                        x: "{x}",
                                        y: "{y}",
                                        text_anchor: align.svg_anchor(),
                                        fill: "currentColor",
                                        fill_opacity: match kind { TextKind::Axis => "0.68", TextKind::Value => "0.92", TextKind::Kpi => "1.0", _ => "0.92" },
                                        font_size: match kind { TextKind::Kpi => "24", TextKind::Value => "11", TextKind::Axis => "10.5", _ => "11" },
                                        font_weight: match kind { TextKind::Kpi => "700", TextKind::Value => "600", TextKind::Axis => "500", _ => "500" },
                                        "{text}"
                                    }
                                },
                                _ => rsx! {},
                            }
                        }
                    }

                    // Isolated hover crosshair, pinned click-selection highlight, brush preview, and idle peak callout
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
