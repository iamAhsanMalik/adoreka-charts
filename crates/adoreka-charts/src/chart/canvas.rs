//! Interactive chart surface (`chart::Canvas`) supporting SVG and optional `wasm32` Canvas2D,
//! pointer/keyboard hit-testing, brush zoom, and an isolated accessibility table.

use std::rc::Rc;

use adoreka_charts_core::{HitMode, TooltipMode, hit_test_scene_index};
use dioxus::prelude::*;

use crate::chart::a11y_table::ChartA11yTable;
use crate::chart::context::{HoverState, use_chart};
use crate::chart::overlay::ChartHoverOverlay;
use crate::chart::svg_layer::{SceneProp, SvgSceneLayer};
use crate::viewbox::ViewBoxTransform;

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
type CanvasDrawKey = (
    std::rc::Weak<adoreka_charts_core::SceneIr>,
    bool,
    u32,
    Option<(i32, i32)>,
    u16,
);

#[cfg(all(target_arch = "wasm32", feature = "canvas"))]
fn draw_canvas_if_dirty(
    canvas_id: &str,
    scene: &Rc<adoreka_charts_core::SceneIr>,
    dim_marks: bool,
    theme_tick: u32,
    client_sz: Option<(i32, i32)>,
    draw_key: &std::cell::RefCell<Option<CanvasDrawKey>>,
    cache: &std::cell::RefCell<crate::chart::canvas2d::Path2dCache>,
) {
    let weak = Rc::downgrade(scene);
    let dpr_q = web_sys::window()
        .map(|w| (w.device_pixel_ratio().clamp(1.0, 4.0) * 100.0).round() as u16)
        .unwrap_or(100);
    let already = draw_key.borrow().as_ref().is_some_and(|(w, d, t, sz, dq)| {
        std::rc::Weak::ptr_eq(w, &weak)
            && *d == dim_marks
            && *t == theme_tick
            && *sz == client_sz
            && *dq == dpr_q
    });
    if already {
        return;
    }
    let mut cache_mut = cache.borrow_mut();
    if crate::chart::canvas2d::draw_scene_to_canvas2d(
        canvas_id,
        scene,
        dim_marks,
        theme_tick,
        client_sz,
        &mut cache_mut,
    ) {
        *draw_key.borrow_mut() = Some((weak, dim_marks, theme_tick, client_sz, dpr_q));
    }
}

/// Headless chart surface supporting both pure SVG and HiDPI HTML5 Canvas2D (`wasm32`).
#[component]
pub fn Canvas(
    #[props(default)] class: String,
    #[props(default)] aria_label: Option<String>,
    /// Optional custom SVG annotation elements rendered on top of the chart inside the `<svg>`.
    #[props(default)]
    children: Option<Element>,
) -> Element {
    let mut ctx = use_chart();
    let scene = Rc::clone(&ctx.scene.read());
    #[cfg(all(target_arch = "wasm32", any(feature = "canvas", feature = "world-map")))]
    let a11y_scene = {
        let mut a11y_sig = use_signal(|| Rc::clone(&scene));
        let last_a11y_ms = use_hook(|| Rc::new(std::cell::Cell::new(f64::NEG_INFINITY)));
        let last_a11y_eff = Rc::clone(&last_a11y_ms);
        use_effect(move || {
            let cur = Rc::clone(&ctx.scene.read());
            let now = js_sys::Date::now();
            if now - last_a11y_eff.get() >= 1000.0 {
                last_a11y_eff.set(now);
                if !Rc::ptr_eq(&*a11y_sig.peek(), &cur) {
                    a11y_sig.set(cur);
                }
            }
        });
        Rc::clone(&a11y_sig.read())
    };
    #[cfg(not(all(target_arch = "wasm32", any(feature = "canvas", feature = "world-map"))))]
    let a11y_scene = Rc::clone(&scene);
    let is_canvas = ctx.active_renderer() == "canvas";
    let has_selection = ctx.has_valid_selection();
    let is_brushable = *ctx.brush_enabled.read() && scene.hit_mode == HitMode::CartesianX;
    let sid = ctx.surface_id.read().clone();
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
    let last_draw = use_hook(|| Rc::new(std::cell::RefCell::new(None::<CanvasDrawKey>)));
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    let theme_tick = use_signal(|| 0u32);
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    let _theme_guard = use_hook(move || Rc::new(crate::chart::theme_bus::subscribe(theme_tick)));
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    let size_tick = use_signal(|| 0u32);
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    type RafClosureSlot =
        Rc<std::cell::RefCell<Option<wasm_bindgen::closure::Closure<dyn FnMut()>>>>;
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    struct CanvasResizeGuard {
        observer: Option<web_sys::ResizeObserver>,
        _cb: Option<
            wasm_bindgen::closure::Closure<dyn FnMut(js_sys::Array, web_sys::ResizeObserver)>,
        >,
        raf_id: Rc<std::cell::Cell<Option<i32>>>,
        _raf_cb: RafClosureSlot,
    }
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    impl Drop for CanvasResizeGuard {
        fn drop(&mut self) {
            if let Some(obs) = self.observer.take() {
                obs.disconnect();
            }
            if let Some(id) = self.raf_id.take()
                && let Some(win) = web_sys::window()
            {
                let _ = win.cancel_animation_frame(id);
            }
            *self._raf_cb.borrow_mut() = None;
            self._cb = None;
        }
    }
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    let _canvas_ro_guard = use_hook(|| Rc::new(std::cell::RefCell::new(None::<CanvasResizeGuard>)));
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    {
        let cache = Rc::clone(&path_cache);
        let draw_key = Rc::clone(&last_draw);
        let cached_client_sz = use_hook(|| Rc::new(std::cell::Cell::new(None::<(i32, i32)>)));
        let ro_holder = Rc::clone(&_canvas_ro_guard);
        let cid_eff = ctx.canvas_element_id();
        use_effect(move || {
            let tick = *theme_tick.read();
            let _sz = *size_tick.read();
            let dim_marks = ctx.has_valid_selection();
            if ctx.active_renderer() == "canvas" {
                if ro_holder.borrow().is_none()
                    && let Some(win) = web_sys::window()
                    && let Some(doc) = win.document()
                    && let Some(el) = doc.get_element_by_id(&cid_eff)
                {
                    use wasm_bindgen::JsCast;
                    let mut st_sig = size_tick;
                    let init_sz = (el.client_width(), el.client_height());
                    if init_sz.0 > 0 && init_sz.1 > 0 {
                        cached_client_sz.set(Some(init_sz));
                    }
                    let prev_sz = Rc::new(std::cell::Cell::new(init_sz));
                    let pending_sz = Rc::new(std::cell::Cell::new(None::<(i32, i32)>));
                    let raf_id = Rc::new(std::cell::Cell::new(None::<i32>));
                    let raf_cb_slot: RafClosureSlot = Rc::new(std::cell::RefCell::new(None));

                    let prev_flush = Rc::clone(&prev_sz);
                    let pending_flush = Rc::clone(&pending_sz);
                    let raf_id_flush = Rc::clone(&raf_id);
                    let cached_cb = Rc::clone(&cached_client_sz);
                    let raf_closure =
                        wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
                            raf_id_flush.set(None);
                            if let Some(cur) = pending_flush.take()
                                && cur != prev_flush.get()
                            {
                                prev_flush.set(cur);
                                cached_cb.set(if cur.0 > 0 && cur.1 > 0 {
                                    Some(cur)
                                } else {
                                    None
                                });
                                let next = st_sig.peek().wrapping_add(1);
                                st_sig.set(next);
                            }
                        });
                    *raf_cb_slot.borrow_mut() = Some(raf_closure);

                    let prev_obs = Rc::clone(&prev_sz);
                    let pending_obs = Rc::clone(&pending_sz);
                    let raf_id_obs = Rc::clone(&raf_id);
                    let raf_cb_obs = Rc::clone(&raf_cb_slot);
                    let cb = wasm_bindgen::closure::Closure::<
                        dyn FnMut(js_sys::Array, web_sys::ResizeObserver),
                    >::new(
                        move |entries: js_sys::Array, _obs: web_sys::ResizeObserver| {
                            if let Ok(first) =
                                entries.get(0).dyn_into::<web_sys::ResizeObserverEntry>()
                            {
                                let r = first.content_rect();
                                let cur = (r.width().round() as i32, r.height().round() as i32);
                                if cur == prev_obs.get() && pending_obs.get().is_none() {
                                    return;
                                }
                                pending_obs.set(Some(cur));
                                if raf_id_obs.get().is_none()
                                    && let Some(win) = web_sys::window()
                                    && let Some(cb_ref) = raf_cb_obs.borrow().as_ref()
                                    && let Ok(id) =
                                        win.request_animation_frame(cb_ref.as_ref().unchecked_ref())
                                {
                                    raf_id_obs.set(Some(id));
                                }
                            }
                        },
                    );
                    if let Ok(obs) = web_sys::ResizeObserver::new(cb.as_ref().unchecked_ref()) {
                        obs.observe(&el);
                        *ro_holder.borrow_mut() = Some(CanvasResizeGuard {
                            observer: Some(obs),
                            _cb: Some(cb),
                            raf_id,
                            _raf_cb: raf_cb_slot,
                        });
                    }
                }
                let sc = Rc::clone(&ctx.scene.read());
                let client_sz = cached_client_sz.get().or_else(|| {
                    let sz = crate::chart::canvas2d::canvas_client_size(&cid_eff);
                    if sz.is_some() {
                        cached_client_sz.set(sz);
                    }
                    sz
                });
                draw_canvas_if_dirty(&cid_eff, &sc, dim_marks, tick, client_sz, &draw_key, &cache);
            } else {
                drop(ro_holder.borrow_mut().take());
                cached_client_sz.set(None);
                *draw_key.borrow_mut() = None;
            }
        });
    }
    #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
    {
        let ro_drop = Rc::clone(&_canvas_ro_guard);
        use_drop(move || {
            drop(ro_drop.borrow_mut().take());
        });
    }

    let on_key_down = move |evt: KeyboardEvent| {
        let sc = Rc::clone(&ctx.scene.peek());
        let buckets = &sc.hit_buckets;
        if buckets.is_empty() {
            return;
        }
        let cur_idx = (*ctx.hover_bucket.peek())
            .map(|h| h.bucket_idx)
            .or(*ctx.selected_bucket.peek())
            .filter(|&i| i < buckets.len());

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
            k if matches!(k, Key::Named(NamedKey::Enter))
                || matches!(k, Key::Character(ref s) if s == " ") =>
            {
                if let Some(idx) = cur_idx {
                    evt.prevent_default();
                    ctx.toggle_select_bucket(idx);
                }
                return;
            }
            Key::Named(NamedKey::Escape) => {
                let had_state = ctx.hover_bucket.peek().is_some()
                    || ctx.selected_bucket.peek().is_some()
                    || ctx.brush_range.peek().is_some()
                    || brush_anchor.peek().is_some()
                    || ctx.brush_preview.peek().is_some();
                if had_state {
                    evt.prevent_default();
                    brush_anchor.set(None);
                    did_brush_drag.set(false);
                    if ctx.brush_preview.peek().is_some() {
                        ctx.brush_preview.set(None);
                    }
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
            let tf = ViewBoxTransform::from_rect(*surface_rect.peek(), sc.width, sc.height);
            let (cx, cy) = if tf.valid {
                (
                    tf.origin_x + tf.offset_x + bx * tf.scale,
                    tf.origin_y + tf.offset_y + by * tf.scale,
                )
            } else {
                (bx, by)
            };
            ctx.set_hover_with_source(
                Some(HoverState {
                    bucket_idx: idx,
                    client_x: cx,
                    client_y: cy,
                    is_synced: false,
                    is_selected: false,
                }),
                true,
            );
        }
    };

    let on_pointer_down = move |evt: PointerEvent| {
        if evt
            .trigger_button()
            .is_some_and(|b| b != dioxus::html::input_data::MouseButton::Primary)
        {
            return;
        }
        let sc = Rc::clone(&ctx.scene.peek());
        let coords = evt.element_coordinates();
        let tf = ViewBoxTransform::from_rect(*surface_rect.peek(), sc.width, sc.height);
        let (vx, vy) = tf.element_to_viewbox(coords.x, coords.y);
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
        let tf = ViewBoxTransform::from_rect(*surface_rect.peek(), sc.width, sc.height);
        let (vx, vy) = tf.element_to_viewbox(coords.x, coords.y);

        if let Some((start_vx, _)) = *brush_anchor.peek() {
            let clamped_vx = vx.clamp(sc.plot_box.x, sc.plot_box.x + sc.plot_box.w);
            if (clamped_vx - start_vx).abs() > 6.0 {
                did_brush_drag.set(true);
                let changed = (*ctx.brush_preview.peek())
                    .is_none_or(|(_, prev_x)| (clamped_vx - prev_x).abs() >= 1.0);
                if changed {
                    ctx.brush_preview.set(Some((start_vx, clamped_vx)));
                }
            }
            return;
        }

        if let Some(idx) = hit_test_scene_index(&sc, vx, vy) {
            let client = evt.client_coordinates();
            let same_bucket =
                (*ctx.hover_bucket.peek()).is_some_and(|h| !h.is_synced && h.bucket_idx == idx);
            if same_bucket {
                // Throttle pointer updates to >= 1px movement to avoid re-rendering overlays on sub-pixel jitter.
                if *ctx.tooltip_mode.peek() == TooltipMode::Cursor {
                    let moved = (*ctx.hover_pointer.peek()).is_none_or(|(px, py)| {
                        (client.x - px).abs() >= 1.0 || (client.y - py).abs() >= 1.0
                    });
                    if moved {
                        ctx.hover_pointer.set(Some((client.x, client.y)));
                    }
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
        } else if ctx.hover_bucket.peek().is_some() {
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
            let tf = ViewBoxTransform::from_rect(*surface_rect.peek(), sc.width, sc.height);
            let (vx, vy) = tf.element_to_viewbox(coords.x, coords.y);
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
        let tf = ViewBoxTransform::from_rect(*surface_rect.peek(), sc.width, sc.height);
        let (vx, vy) = tf.element_to_viewbox(coords.x, coords.y);
        if let Some(idx) = hit_test_scene_index(&sc, vx, vy) {
            ctx.toggle_select_bucket(idx);
        } else if ctx.selected_bucket.peek().is_some() {
            ctx.clear_selection();
        }
    };

    let on_pointer_leave = move |_| {
        brush_anchor.set(None);
        did_brush_drag.set(false);
        if ctx.brush_preview.peek().is_some() {
            ctx.brush_preview.set(None);
        }
        if ctx.hover_bucket.peek().is_some() {
            ctx.set_hover(None);
        }
    };
    let on_pointer_cancel = on_pointer_leave;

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
    let cid_str = ctx.canvas_element_id();
    let table_id = ctx.a11y_table_element_id();
    let title_id = ctx.title_element_id();
    let labelled_by = (*ctx.has_title.read()).then_some(title_id.as_str());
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
    let svg_style = format!(
        "display:block;width:100%;height:auto;cursor:{cursor_css};user-select:none;{touch_css}"
    );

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
                    "aria-labelledby": labelled_by,
                    "aria-describedby": if !scene.hit_buckets.is_empty() { Some(table_id.as_str()) } else { None },
                    style: "{canvas_style}",
                    onmounted: move |evt| {
                        #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
                        let mount_cache = Rc::clone(&path_cache);
                        #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
                        let mount_draw_key = Rc::clone(&last_draw);
                        #[cfg(all(target_arch = "wasm32", feature = "canvas"))]
                        let mount_cid = ctx.canvas_element_id();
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
                                let dim = ctx.has_valid_selection();
                                let tick = *theme_tick.peek();
                                let client_sz = crate::chart::canvas2d::canvas_client_size(&mount_cid);
                                draw_canvas_if_dirty(
                                    &mount_cid,
                                    &sc,
                                    dim,
                                    tick,
                                    client_sz,
                                    &mount_draw_key,
                                    &mount_cache,
                                );
                            }
                        }
                    },
                    onpointerenter: on_pointer_enter,
                    onpointermove: on_pointer_move,
                    onpointerdown: on_pointer_down,
                    onpointerup: on_pointer_up,
                    onpointercancel: on_pointer_cancel,
                    onclick: on_click,
                    ondoubleclick: on_double_click,
                    onpointerleave: on_pointer_leave,
                    onkeydown: on_key_down,
                }
                svg {
                    "data-chart-overlay-svg": "",
                    "aria-hidden": "true",
                    view_box: "{view_box}",
                    width: "{scene.width}",
                    height: "{scene.height}",
                    style: "position:absolute;inset:0;width:100%;height:100%;pointer-events:none;",
                    ChartHoverOverlay {}
                    if let Some(annotations) = children {
                        {annotations}
                    }
                }
            } else {
                svg {
                    "data-chart-canvas": "",
                    "data-renderer": "svg",
                    tabindex: "0",
                    role: "group",
                    "aria-roledescription": "interactive chart",
                    "aria-label": "{resolved_label}",
                    "aria-labelledby": labelled_by,
                    "aria-describedby": if !scene.hit_buckets.is_empty() { Some(table_id.as_str()) } else { None },
                    view_box: "{view_box}",
                    width: "{scene.width}",
                    height: "{scene.height}",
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
                    onpointercancel: on_pointer_cancel,
                    onclick: on_click,
                    ondoubleclick: on_double_click,
                    onpointerleave: on_pointer_leave,
                    onkeydown: on_key_down,

                    SvgSceneLayer {
                        scene: SceneProp(Rc::clone(&scene)),
                        sid,
                        has_selection,
                    }
                    ChartHoverOverlay {}
                    if let Some(annotations) = children {
                        {annotations}
                    }
                }
            }

            ChartA11yTable {
                scene: SceneProp(a11y_scene),
                table_id,
                caption: resolved_label,
            }
        }
    }
}
