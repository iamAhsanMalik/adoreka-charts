//! `chart::Canvas` — renders `Rc<SceneIr>` to pure SVG (universal: Web/Desktop/Mobile/SSR/Blitz)
//! or HiDPI HTML5 Canvas2D (`wasm32`, 1 DOM node for 50K+ raw marks, zero `document::eval`)
//! with click-to-highlight selection, interactive drag-to-zoom / brush range selection,
//! pure-Rust offscreen PNG export (`export_scene_to_png_data_url`), plot-box clipping, a single
//! shared dark/light theme & DPR observer, inherited typography, full CSS `var(--*)` / `oklch()`
//! / `color-mix()` resolution, viewBox-scaled `O(log N)` binary-search hit-testing, zero-clone
//! `HoverState`, an isolated `ChartHoverOverlay`, `data-part` theming hooks, a visually-hidden
//! accessible data table fallback, and Dioxus 0.8 `NamedKey` navigation.

use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use adoreka_charts::{
    HitMode, SceneOp, TextKind, TooltipMode, compute_peak_callout, donut_arc_path,
    hit_test_scene_index,
};
use dioxus::prelude::*;

use crate::chart::context::{HoverState, use_chart};

static NEXT_SURFACE_ID: AtomicU64 = AtomicU64::new(1);

fn next_surface_id() -> u64 {
    NEXT_SURFACE_ID.fetch_add(1, Ordering::Relaxed)
}

/// Applies an opacity factor `[0.0, 1.0]` to any resolved CSS color string for Canvas2D gradients.
#[cfg(any(target_arch = "wasm32", test))]
fn mix_color_with_alpha(color: &str, alpha: f64) -> String {
    let trimmed = color.trim();
    if trimmed.is_empty() {
        return "transparent".to_string();
    }
    let a = alpha.clamp(0.0, 1.0);
    if (a - 1.0).abs() < 1e-6 {
        return trimmed.to_string();
    }

    if let Some(hex) = trimmed.strip_prefix('#') {
        if hex.len() == 6
            && let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&hex[0..2], 16),
                u8::from_str_radix(&hex[2..4], 16),
                u8::from_str_radix(&hex[4..6], 16),
            )
        {
            return format!("rgba({r}, {g}, {b}, {a:.3})");
        }
        if hex.len() == 3
            && let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&hex[0..1], 16),
                u8::from_str_radix(&hex[1..2], 16),
                u8::from_str_radix(&hex[2..3], 16),
            )
        {
            return format!("rgba({}, {}, {}, {a:.3})", r * 17, g * 17, b * 17);
        }
    }

    if let Some(inner) = trimmed
        .strip_prefix("rgb(")
        .and_then(|s| s.strip_suffix(')'))
        && inner.contains(',')
    {
        return format!("rgba({inner}, {a:.3})");
    }

    if let Some(inner) = trimmed
        .strip_prefix("rgba(")
        .and_then(|s| s.strip_suffix(')'))
        && inner.contains(',')
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 4 {
            let base_a = parts[3].parse::<f64>().unwrap_or(1.0);
            return format!(
                "rgba({}, {}, {}, {:.3})",
                parts[0],
                parts[1],
                parts[2],
                (base_a * a).clamp(0.0, 1.0)
            );
        }
    }

    format!(
        "color-mix(in srgb, {trimmed} {:.1}%, transparent)",
        a * 100.0
    )
}

#[cfg(target_arch = "wasm32")]
fn resolve_css_color(raw: &str, style: Option<&web_sys::CssStyleDeclaration>) -> String {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix("var(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let mut parts = inner.splitn(2, ',');
        let var_name = parts.next().unwrap_or("").trim();
        let fallback = parts.next().map(str::trim).unwrap_or("");
        if let Some(st) = style
            && let Ok(val) = st.get_property_value(var_name)
        {
            let v = val.trim();
            if !v.is_empty() {
                return v.to_string();
            }
        }
        if !fallback.is_empty() {
            return resolve_css_color(fallback, style);
        }
    }
    trimmed.to_string()
}

#[cfg(target_arch = "wasm32")]
fn color_with_alpha(
    color: &str,
    alpha: f64,
    style: Option<&web_sys::CssStyleDeclaration>,
) -> String {
    let resolved = resolve_css_color(color, style);
    mix_color_with_alpha(&resolved, alpha)
}

#[cfg(target_arch = "wasm32")]
fn resolve_canvas_paint(
    paint: &adoreka_charts::Paint,
    fg_color: &str,
    surface_color: &str,
    candle_up: &str,
    candle_down: &str,
    style: Option<&web_sys::CssStyleDeclaration>,
) -> Option<(String, f64)> {
    use adoreka_charts::Paint;
    match paint {
        Paint::None | Paint::Gradient(_) => None,
        Paint::Grid => Some((fg_color.to_string(), 0.14)),
        Paint::GridStrong => Some((fg_color.to_string(), 0.26)),
        Paint::Surface => Some((surface_color.to_string(), 1.0)),
        Paint::CandleUp => Some((candle_up.to_string(), 1.0)),
        Paint::CandleDown => Some((candle_down.to_string(), 1.0)),
        Paint::Color(c) => Some((resolve_css_color(c, style), 1.0)),
    }
}

/// Shared pure-Rust `web-sys` Canvas2D renderer used by both live `chart::Canvas` and
/// offscreen HiDPI PNG export (`export_scene_to_png_data_url`).
#[cfg(target_arch = "wasm32")]
fn draw_scene_to_canvas_el(
    window: &web_sys::Window,
    canvas: &web_sys::HtmlCanvasElement,
    style_el: &web_sys::Element,
    scene: &adoreka_charts::SceneIr,
    dpr: f64,
    fill_background: bool,
) {
    use adoreka_charts::{Paint, TextAlign};
    use std::collections::HashMap;
    use wasm_bindgen::{JsCast, JsValue};

    let dpr = dpr.clamp(1.0, 4.0);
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

    let computed = window.get_computed_style(style_el).ok().flatten();
    let st_ref = computed.as_ref();

    let read_prop = |name: &str, default: &str| -> String {
        st_ref
            .and_then(|st| st.get_property_value(name).ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default.to_string())
    };

    let fg_color = read_prop("color", "#e4e4e7");
    let font_family = read_prop("font-family", "system-ui, sans-serif");
    let surface_color = read_prop("--dx-chart-surface", "#09090b");
    let candle_up = read_prop("--dx-chart-candle-up", "#22c55e");
    let candle_down = read_prop("--dx-chart-candle-down", "#f43f5e");

    if fill_background {
        ctx.set_global_alpha(1.0);
        ctx.set_fill_style_str(&surface_color);
        ctx.fill_rect(0.0, 0.0, scene.width, scene.height);
    }

    let kpi_font = format!("700 24px {font_family}");
    let val_font = format!("600 11px {font_family}");
    let axis_font = format!("500 10.5px {font_family}");

    let mut gradients: HashMap<&str, web_sys::CanvasGradient> =
        HashMap::with_capacity(scene.gradients.len());
    let grad_top = scene.plot_box.y;
    let grad_bot = (scene.plot_box.y + scene.plot_box.h).max(grad_top + 1.0);
    for g in &scene.gradients {
        let cg = ctx.create_linear_gradient(0.0, grad_top, 0.0, grad_bot);
        let top_col = color_with_alpha(&g.color, g.top_opacity, st_ref);
        let bot_col = color_with_alpha(&g.color, g.bot_opacity, st_ref);
        let _ = cg.add_color_stop(0.0, &top_col);
        let _ = cg.add_color_stop(1.0, &bot_col);
        gradients.insert(g.id.as_str(), cg);
    }

    let dash_val = JsValue::from_f64(3.0);
    let dash_on = js_sys::Array::of2(&dash_val, &dash_val);
    let dash_off = js_sys::Array::new();

    for op in &scene.ops {
        let clipped = scene.clip_marks && op.is_clipped_mark();
        if clipped {
            ctx.save();
            ctx.begin_path();
            ctx.rect(
                scene.plot_box.x,
                scene.plot_box.y,
                scene.plot_box.w,
                scene.plot_box.h,
            );
            ctx.clip();
        }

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
                    st_ref,
                ) {
                    ctx.set_global_alpha(alpha);
                    ctx.set_stroke_style_str(&col);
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
                if !d.is_empty()
                    && let Ok(path) = web_sys::Path2d::new_with_path_string(d)
                {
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
                                st_ref,
                            ) {
                                ctx.set_global_alpha(alpha * *fill_opacity);
                                ctx.set_fill_style_str(&col);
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
                            st_ref,
                        )
                    {
                        ctx.set_global_alpha(alpha);
                        ctx.set_stroke_style_str(&col);
                        ctx.set_line_width(*stroke_width);
                        let _ = ctx.set_line_dash(&dash_off);
                        ctx.stroke_with_path(&path);
                    }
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
                    st_ref,
                ) {
                    ctx.set_global_alpha(alpha * *fill_opacity);
                    ctx.set_fill_style_str(&col);
                    ctx.fill();
                }
                if *stroke_width > 0.0
                    && let Some((col, alpha)) = resolve_canvas_paint(
                        stroke,
                        &fg_color,
                        &surface_color,
                        &candle_up,
                        &candle_down,
                        st_ref,
                    )
                {
                    ctx.set_global_alpha(alpha);
                    ctx.set_stroke_style_str(&col);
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
                    TextKind::Kpi => (1.0, kpi_font.as_str()),
                    TextKind::Value => (0.92, val_font.as_str()),
                    TextKind::Axis => (0.68, axis_font.as_str()),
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

        if clipped {
            ctx.restore();
        }
    }
    ctx.set_global_alpha(1.0);
}

#[cfg(target_arch = "wasm32")]
fn draw_scene_to_canvas2d(canvas_id: &str, scene: &adoreka_charts::SceneIr) {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let Some(el) = document.get_element_by_id(canvas_id) else {
        return;
    };
    let Ok(canvas) = el.clone().dyn_into::<web_sys::HtmlCanvasElement>() else {
        return;
    };
    let dpr = window.device_pixel_ratio().clamp(1.0, 3.0);
    draw_scene_to_canvas_el(&window, &canvas, &el, scene, dpr, false);
}

/// Renders any compiled [`adoreka_charts::SceneIr`] onto an offscreen HiDPI HTML5 `<canvas>`
/// on `wasm32` and returns a `data:image/png;base64,...` data URL suitable for `<img>` preview
/// or `<a download="chart.png">` downloads. Returns `None` on non-wasm targets.
pub fn export_scene_to_png_data_url(scene: &adoreka_charts::SceneIr, scale: f64) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let window = web_sys::window()?;
        let document = window.document()?;
        let el = document.create_element("canvas").ok()?;
        let canvas = el.dyn_into::<web_sys::HtmlCanvasElement>().ok()?;
        let style_el = document.document_element()?;
        draw_scene_to_canvas_el(&window, &canvas, &style_el, scene, scale, true);
        canvas.to_data_url_with_type("image/png").ok()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (scene, scale);
        None
    }
}

/// Shared single-instance browser theme & DPR observer bus across all mounted `chart::Canvas`
/// components.
#[cfg(target_arch = "wasm32")]
mod shared_theme_bus {
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicU64, Ordering};

    use dioxus::prelude::*;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    static NEXT_SUB_ID: AtomicU64 = AtomicU64::new(1);

    #[derive(Default)]
    struct ThemeBus {
        initialized: bool,
        subscribers: Vec<(u64, Signal<u32>)>,
        _observer: Option<web_sys::MutationObserver>,
        _mut_cb: Option<Closure<dyn FnMut(js_sys::Array)>>,
        _mql: Option<web_sys::MediaQueryList>,
        _mql_cb: Option<Closure<dyn FnMut()>>,
        _resize_cb: Option<Closure<dyn FnMut()>>,
    }

    thread_local! {
        static BUS: RefCell<ThemeBus> = RefCell::new(ThemeBus::default());
    }

    fn notify_all() {
        let targets: Vec<Signal<u32>> =
            BUS.with(|cell| cell.borrow().subscribers.iter().map(|(_, s)| *s).collect());
        for mut sig in targets {
            if let Ok(mut w) = sig.try_write() {
                *w = w.wrapping_add(1);
            }
        }
    }

    fn ensure_initialized(bus: &mut ThemeBus) {
        if bus.initialized {
            return;
        }
        bus.initialized = true;
        let Some(window) = web_sys::window() else {
            return;
        };

        if let Some(doc) = window.document()
            && let Some(root_el) = doc.document_element()
        {
            let cb = Closure::<dyn FnMut(js_sys::Array)>::new(move |_records: js_sys::Array| {
                notify_all();
            });
            if let Ok(obs) = web_sys::MutationObserver::new(cb.as_ref().unchecked_ref()) {
                let opts = web_sys::MutationObserverInit::new();
                opts.set_attributes(true);
                let filter =
                    js_sys::Array::of3(&"data-theme".into(), &"class".into(), &"style".into());
                opts.set_attribute_filter(&filter);
                let _ = obs.observe_with_options(&root_el, &opts);
                bus._observer = Some(obs);
                bus._mut_cb = Some(cb);
            }
        }

        if let Ok(Some(mql)) = window.match_media("(prefers-color-scheme: dark)") {
            let cb = Closure::<dyn FnMut()>::new(move || {
                notify_all();
            });
            let _ = mql.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
            bus._mql = Some(mql);
            bus._mql_cb = Some(cb);
        }

        let resize_cb = Closure::<dyn FnMut()>::new(move || {
            notify_all();
        });
        let _ =
            window.add_event_listener_with_callback("resize", resize_cb.as_ref().unchecked_ref());
        bus._resize_cb = Some(resize_cb);
    }

    pub struct ThemeSubscriptionGuard {
        id: u64,
    }

    impl Drop for ThemeSubscriptionGuard {
        fn drop(&mut self) {
            let id = self.id;
            let _ = BUS.try_with(|cell| {
                if let Ok(mut bus) = cell.try_borrow_mut() {
                    bus.subscribers.retain(|(sid, _)| *sid != id);
                }
            });
        }
    }

    pub fn subscribe(sig: Signal<u32>) -> ThemeSubscriptionGuard {
        let id = NEXT_SUB_ID.fetch_add(1, Ordering::Relaxed);
        BUS.with(|cell| {
            let mut bus = cell.borrow_mut();
            ensure_initialized(&mut bus);
            bus.subscribers.push((id, sig));
        });
        ThemeSubscriptionGuard { id }
    }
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

/// Headless chart surface supporting both pure SVG and HiDPI HTML5 Canvas2D (`wasm32`)
/// with click-to-highlight selection, interactive drag-to-zoom / brush range selection,
/// plot-box clipping for fixed domains, a shared dark/light theme & DPR redraw observer,
/// an isolated hover/selection/brush overlay, `data-part` styling hooks, keyboard navigation,
/// and screen-reader data table fallback.
#[component]
pub fn Canvas(
    #[props(default)] class: String,
    #[props(default)] aria_label: Option<String>,
) -> Element {
    let mut ctx = use_chart();
    let scene = Rc::clone(&ctx.scene.read());
    let is_canvas = ctx.active_renderer() == "canvas";
    let has_selection = ctx.selected_bucket.read().is_some();
    let is_brushable = *ctx.brush_enabled.read() && scene.hit_mode == HitMode::CartesianX;
    let surface_id = use_signal(next_surface_id);
    let mut surface_rect = use_signal(|| None::<(f64, f64, f64, f64)>);
    let mut mounted_surface = use_signal(|| None::<Rc<MountedData>>);
    let mut brush_anchor = use_signal(|| None::<(f64, usize)>);
    let mut did_brush_drag = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    {
        let theme_tick = use_signal(|| 0u32);
        let _theme_guard = use_hook(move || Rc::new(shared_theme_bus::subscribe(theme_tick)));

        let sid = surface_id;
        use_effect(move || {
            let _tick = *theme_tick.read();
            if ctx.active_renderer() == "canvas" {
                let sc = Rc::clone(&ctx.scene.read());
                let id = format!("dx-chart-canvas-{}", *sid.read());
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
    let canvas_opacity = if has_selection { "0.55" } else { "1" };
    let cursor_css = if is_brushable { "crosshair" } else { "pointer" };
    let canvas_style = format!(
        "display:block;width:100%;height:auto;aspect-ratio:{} / {};opacity:{canvas_opacity};cursor:{cursor_css};user-select:none;transition:opacity 160ms ease;",
        scene.width, scene.height
    );
    let svg_style = format!("cursor:{cursor_css};user-select:none;");
    let scene_opacity = if has_selection { "0.52" } else { "1" };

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
                            let id = format!("dx-chart-canvas-{}", *surface_id.peek());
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
                    onpointermove: on_pointer_move,
                    onpointerdown: on_pointer_down,
                    onpointerup: on_pointer_up,
                    onclick: on_click,
                    ondoubleclick: move |_| {
                        if *ctx.brush_enabled.peek() {
                            ctx.reset_zoom();
                        }
                    },
                    onpointerleave: move |_| {
                        brush_anchor.set(None);
                        if ctx.brush_preview.peek().is_some() {
                            ctx.brush_preview.set(None);
                        }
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
                    onpointermove: on_pointer_move,
                    onpointerdown: on_pointer_down,
                    onpointerup: on_pointer_up,
                    onclick: on_click,
                    ondoubleclick: move |_| {
                        if *ctx.brush_enabled.peek() {
                            ctx.reset_zoom();
                        }
                    },
                    onpointerleave: move |_| {
                        brush_anchor.set(None);
                        if ctx.brush_preview.peek().is_some() {
                            ctx.brush_preview.set(None);
                        }
                        if ctx.hover_state.peek().is_some() {
                            ctx.set_hover(None);
                        }
                    },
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

                    // Static Scene IR Layer — never re-renders on pointer hover
                    g {
                        "data-chart-scene": "",
                        opacity: "{scene_opacity}",
                        style: "transition:opacity 160ms ease;",
                        for (idx, op) in scene.ops.iter().enumerate() {
                            match op {
                                SceneOp::Line { x1, y1, x2, y2, stroke, stroke_width, dashed } => rsx! {
                                    line {
                                        key: "l-{idx}",
                                        "data-part": if stroke.is_grid() { "grid" } else { "mark" },
                                        clip_path: if scene.clip_marks && !stroke.is_grid() { Some(clip_url.as_str()) } else { None },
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

/// Isolated reactive overlay component for hover crosshairs, pinned click-to-highlight
/// selection bands/arcs/halos, drag-brush preview windows, and idle peak callouts.
#[component]
fn ChartHoverOverlay() -> Element {
    let ctx = use_chart();
    let scene = Rc::clone(&ctx.scene.read());
    let hover = ctx.effective_hover();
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
                        let cx = if scene.plot_box.w > 0.0 {
                            scene.plot_box.x
                        } else {
                            scene.width * 0.5
                        };
                        let cy = if scene.plot_box.h > 0.0 {
                            scene.plot_box.y
                        } else {
                            scene.height * 0.5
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

#[cfg(test)]
mod tests {
    use super::mix_color_with_alpha;

    #[test]
    fn color_alpha_mixing_handles_hex_rgb_oklch_lab_and_named() {
        assert_eq!(
            mix_color_with_alpha("#6366f1", 0.36),
            "rgba(99, 102, 241, 0.360)"
        );
        assert_eq!(
            mix_color_with_alpha("#f0a", 0.5),
            "rgba(255, 0, 170, 0.500)"
        );
        assert_eq!(
            mix_color_with_alpha("rgb(10, 20, 30)", 0.25),
            "rgba(10, 20, 30, 0.250)"
        );
        assert_eq!(
            mix_color_with_alpha("rgba(10, 20, 30, 0.5)", 0.5),
            "rgba(10, 20, 30, 0.250)"
        );
        assert_eq!(
            mix_color_with_alpha("rgb(99 102 241)", 0.3),
            "color-mix(in srgb, rgb(99 102 241) 30.0%, transparent)"
        );
        assert_eq!(
            mix_color_with_alpha("oklch(0.65 0.2 260)", 0.36),
            "color-mix(in srgb, oklch(0.65 0.2 260) 36.0%, transparent)"
        );
        assert_eq!(
            mix_color_with_alpha("red", 0.4),
            "color-mix(in srgb, red 40.0%, transparent)"
        );
        assert_eq!(
            mix_color_with_alpha("oklch(0.65 0.2 260)", 1.0),
            "oklch(0.65 0.2 260)"
        );
    }
}
