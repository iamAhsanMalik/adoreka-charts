//! `world_map::Root` — owns reactive `Memo<Rc<ProjectedWorldScene>>`, controlled/uncontrolled
//! projection/camera/theme/selection state, deterministic instance IDs, reactive hover &
//! auto-rotate flags, smooth `requestAnimationFrame` camera fly-to transitions, and
//! `requestAnimationFrame`-driven 3D Globe auto-rotation (both respect `prefers-reduced-motion`).

use std::collections::HashMap;
use std::rc::Rc;

#[cfg(target_arch = "wasm32")]
use adoreka_charts_core::world_map::interpolate_camera;
use adoreka_charts_core::world_map::{
    ChoroplethScale, CountryLabelConfig, MapCamera, MapMarker, MapProjection, MapRoute, MapTheme,
    PinnedCountryCallout, WorldMapConfig, build_world_map_scene_full,
};
use dioxus::prelude::*;

use super::context::{
    CountryClickEvent, FlyToState, HoveredMapTarget, MapClickEvent, MapContextMenuEvent,
    MarkerClickEvent, WorldMapContext, resolve_initial_camera,
};

#[cfg(target_arch = "wasm32")]
type RafCallbackSlot =
    Rc<std::cell::RefCell<Option<wasm_bindgen::closure::Closure<dyn FnMut(f64)>>>>;

#[cfg(target_arch = "wasm32")]
struct RafGuard {
    active: std::rc::Rc<std::cell::Cell<bool>>,
    raf_id: std::rc::Rc<std::cell::Cell<Option<i32>>>,
    _cb: RafCallbackSlot,
}

#[cfg(target_arch = "wasm32")]
impl Drop for RafGuard {
    fn drop(&mut self) {
        self.active.set(false);
        if let Some(id) = self.raf_id.take()
            && let Some(window) = web_sys::window()
        {
            let _ = window.cancel_animation_frame(id);
        }
        *self._cb.borrow_mut() = None;
    }
}

#[cfg(target_arch = "wasm32")]
fn read_document_theme_attr() -> Option<String> {
    let doc = web_sys::window()?.document()?;
    if let Some(el) = doc.document_element()
        && let Some(val) = el.get_attribute("data-theme")
    {
        let norm = val.trim().to_ascii_lowercase();
        if norm == "light" || norm == "dark" {
            return Some(norm);
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
fn map_theme_for_doc_attr(attr: &str) -> Option<MapTheme> {
    match attr {
        "light" => Some(MapTheme::AppleLight),
        "dark" => Some(MapTheme::AppleDark),
        _ => None,
    }
}

#[cfg(target_arch = "wasm32")]
fn prefers_reduced_motion(window: &web_sys::Window) -> bool {
    window
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .is_some_and(|mql| mql.matches())
}

/// Headless root container for the 177-country interactive 3D Orthographic Globe and Flat WorldMap.
#[component]
pub fn Root(
    /// Optional explicit instance ID used to scope SVG `<defs>` gradient IDs.
    /// Defaults to the deterministic Dioxus `ScopeId` for hydration-safe SSR/WASM parity.
    #[props(default)]
    id: Option<String>,
    #[props(default)] initial_projection: MapProjection,
    #[props(default)] initial_camera: MapCamera,
    #[props(default)] initial_theme: MapTheme,
    /// Optional controlled projection signal (captured at mount; switching `Some`/`None`
    /// after mount is ignored).
    #[props(default)]
    projection: Option<Signal<MapProjection>>,
    /// Optional controlled camera signal (captured at mount; switching `Some`/`None`
    /// after mount is ignored).
    #[props(default)]
    camera: Option<Signal<MapCamera>>,
    /// Optional controlled theme signal (captured at mount; switching `Some`/`None`
    /// after mount is ignored).
    #[props(default)]
    theme: Option<Signal<MapTheme>>,
    /// Optional controlled selected-country signal (captured at mount; switching `Some`/`None`
    /// after mount is ignored).
    #[props(default)]
    selected_country: Option<Signal<Option<String>>>,
    #[props(default = true)] show_country_on_hover: ReadSignal<bool>,
    #[props(default = false)] auto_rotate: ReadSignal<bool>,
    /// When `true`, plain wheel scrolling zooms the map; when `false` (default), Ctrl/Cmd + wheel
    /// zooms so page scrolling is never hijacked.
    #[props(default = false)]
    wheel_zoom: ReadSignal<bool>,
    /// When `true`, renders progressive zoom-aware country labels with collision avoidance.
    #[props(default = false)]
    show_country_labels: ReadSignal<bool>,
    /// Optional configuration for progressive country label zoom thresholds and caps.
    #[props(default)]
    country_label_config: ReadSignal<CountryLabelConfig>,
    /// Choropleth scaling mode (`Linear`, `Log`, `Quantile`; defaults to `Linear`).
    #[props(default)]
    choropleth_scale: ReadSignal<ChoroplethScale>,
    #[props(default)] pinned_callouts: ReadSignal<Vec<PinnedCountryCallout>>,
    #[props(default)] country_values: ReadSignal<HashMap<String, f64>>,
    #[props(default)] custom_metadata: ReadSignal<HashMap<String, Vec<(String, String)>>>,
    #[props(default)] routes: ReadSignal<Vec<MapRoute>>,
    /// Optional proportional markers / bubbles rendered on top of countries.
    #[props(default)]
    markers: ReadSignal<Vec<MapMarker>>,
    #[props(default)] on_hover: Option<EventHandler<Option<HoveredMapTarget>>>,
    #[props(default)] on_camera_change: Option<EventHandler<MapCamera>>,
    #[props(default)] on_projection_change: Option<EventHandler<MapProjection>>,
    #[props(default)] on_country_click: Option<EventHandler<CountryClickEvent>>,
    #[props(default)] on_map_click: Option<EventHandler<MapClickEvent>>,
    /// Optional callback fired when a user clicks a proportional [`MapMarker`].
    #[props(default)]
    on_marker_click: Option<EventHandler<MarkerClickEvent>>,
    /// Optional headless right-click context menu hook. When `Some`, `Canvas` calls
    /// `prevent_default()` on `contextmenu` and emits the clicked coordinates and target.
    #[props(default)]
    on_context_menu: Option<EventHandler<MapContextMenuEvent>>,
    #[props(default = 880.0)] width: ReadSignal<f64>,
    #[props(default = 410.0)] height: ReadSignal<f64>,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let resolved_id =
        use_hook(|| id.unwrap_or_else(|| crate::viewbox::deterministic_scope_id('m')));
    let surface_id = use_signal(|| resolved_id.clone());

    let local_projection = use_signal(|| initial_projection);
    let proj_sig = projection.unwrap_or(local_projection);
    #[cfg(target_arch = "wasm32")]
    let auto_follow_doc_theme =
        theme.is_none() && matches!(initial_theme, MapTheme::AppleDark | MapTheme::AppleLight);
    let local_theme = use_signal(|| {
        #[cfg(target_arch = "wasm32")]
        if auto_follow_doc_theme
            && let Some(attr) = read_document_theme_attr()
            && let Some(mapped) = map_theme_for_doc_attr(&attr)
        {
            return mapped;
        }
        initial_theme
    });
    let theme_sig = theme.unwrap_or(local_theme);

    #[cfg(target_arch = "wasm32")]
    {
        let theme_tick = use_signal(|| 0u32);
        let _theme_guard = use_hook(move || {
            auto_follow_doc_theme.then(|| Rc::new(crate::chart::theme_bus::subscribe(theme_tick)))
        });
        let mut last_doc_theme = use_signal(read_document_theme_attr);
        let mut theme_sync = theme_sig;
        use_effect(move || {
            if !auto_follow_doc_theme {
                return;
            }
            let _ = *theme_tick.read();
            let current = read_document_theme_attr();
            if *last_doc_theme.peek() != current {
                last_doc_theme.set(current.clone());
                if let Some(ref attr) = current
                    && let Some(mapped) = map_theme_for_doc_attr(attr)
                    && *theme_sync.peek() != mapped
                {
                    theme_sync.set(mapped);
                }
            }
        });
    }
    let resolved_cam = resolve_initial_camera(initial_projection, initial_camera);
    let local_camera = use_signal(|| resolved_cam);
    let cam_sig = camera.unwrap_or(local_camera);
    let local_selected = use_signal(|| None::<String>);
    let sel_sig = selected_country.unwrap_or(local_selected);
    let selected_marker = use_signal(|| None::<String>);

    let mut hover_enabled = use_signal(|| *show_country_on_hover.peek());
    let mut rotate = use_signal(|| *auto_rotate.peek());
    let is_dragging = use_signal(|| false);
    let last_map_click = use_signal(|| None::<MapClickEvent>);
    let hovered_target = use_signal(|| None::<HoveredMapTarget>);
    let hovered_region = use_signal(|| None::<String>);
    let hover_client = use_signal(|| None::<(f64, f64)>);
    let fly_to_state = use_signal(|| None::<FlyToState>);

    // Keep reactive props synchronized when parent toggles them after mount.
    use_effect(move || {
        let next_hover = *show_country_on_hover.read();
        if *hover_enabled.peek() != next_hover {
            hover_enabled.set(next_hover);
        }
    });
    use_effect(move || {
        let next_rot = *auto_rotate.read();
        if *rotate.peek() != next_rot {
            rotate.set(next_rot);
        }
    });

    // Smooth `requestAnimationFrame` camera fly-to transition (cancels on drag/wheel/drop).
    #[cfg(target_arch = "wasm32")]
    {
        let fly_raf = use_hook(|| Rc::new(std::cell::RefCell::new(None::<RafGuard>)));
        let fly_eff = Rc::clone(&fly_raf);
        let mut cam_fly = cam_sig;
        let mut fly_sig = fly_to_state;
        use_effect(move || {
            let Some(req) = *fly_sig.read() else {
                *fly_eff.borrow_mut() = None;
                return;
            };
            let Some(window) = web_sys::window() else {
                cam_fly.set(req.to);
                if let Some(cb) = on_camera_change {
                    cb.call(req.to);
                }
                fly_sig.set(None);
                return;
            };
            if prefers_reduced_motion(&window) || req.duration_ms <= 0.0 {
                *fly_eff.borrow_mut() = None;
                cam_fly.set(req.to);
                if let Some(cb) = on_camera_change {
                    cb.call(req.to);
                }
                fly_sig.set(None);
                return;
            }
            *fly_eff.borrow_mut() = None;

            use wasm_bindgen::JsCast;
            let running = Rc::new(std::cell::Cell::new(true));
            let raf_id = Rc::new(std::cell::Cell::new(None::<i32>));
            let cb_slot: RafCallbackSlot = Rc::new(std::cell::RefCell::new(None));
            let start_ts = std::cell::Cell::new(None::<f64>);

            let running_cb = Rc::clone(&running);
            let raf_id_cb = Rc::clone(&raf_id);
            let slot_cb = Rc::clone(&cb_slot);
            let cb = wasm_bindgen::closure::Closure::<dyn FnMut(f64)>::new(move |ts: f64| {
                raf_id_cb.set(None);
                if !running_cb.get() || fly_sig.peek().is_none() || *is_dragging.peek() {
                    running_cb.set(false);
                    if *is_dragging.peek() && fly_sig.peek().is_some() {
                        fly_sig.set(None);
                    }
                    return;
                }
                let t0 = match start_ts.get() {
                    Some(v) => v,
                    None => {
                        start_ts.set(Some(ts));
                        ts
                    }
                };
                let elapsed = (ts - t0).max(0.0);
                let progress = (elapsed / req.duration_ms).clamp(0.0, 1.0);
                let next_cam = interpolate_camera(req.from, req.to, progress);
                cam_fly.set(next_cam);
                if progress >= 1.0 {
                    running_cb.set(false);
                    if let Some(cb_h) = on_camera_change {
                        cb_h.call(next_cam);
                    }
                    fly_sig.set(None);
                    return;
                }
                if let Some(win) = web_sys::window()
                    && let Some(ref f) = *slot_cb.borrow()
                {
                    raf_id_cb.set(win.request_animation_frame(f.as_ref().unchecked_ref()).ok());
                }
            });
            raf_id.set(
                window
                    .request_animation_frame(cb.as_ref().unchecked_ref())
                    .ok(),
            );
            *cb_slot.borrow_mut() = Some(cb);
            *fly_eff.borrow_mut() = Some(RafGuard {
                active: running,
                raf_id,
                _cb: cb_slot,
            });
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        let raf_holder = use_hook(|| Rc::new(std::cell::RefCell::new(None::<RafGuard>)));
        let raf_eff = Rc::clone(&raf_holder);
        let mut cam_rot = cam_sig;
        use_effect(move || {
            let active = *rotate.read()
                && !*is_dragging.read()
                && fly_to_state.read().is_none()
                && *proj_sig.read() == MapProjection::Globe;
            if !active {
                *raf_eff.borrow_mut() = None;
                return;
            }
            let Some(window) = web_sys::window() else {
                return;
            };
            if prefers_reduced_motion(&window) {
                *raf_eff.borrow_mut() = None;
                return;
            }
            if raf_eff.borrow().as_ref().is_some_and(|g| g.active.get()) {
                return;
            }
            *raf_eff.borrow_mut() = None;

            use wasm_bindgen::JsCast;
            let running = Rc::new(std::cell::Cell::new(true));
            let raf_id = Rc::new(std::cell::Cell::new(None::<i32>));
            let cb_slot: RafCallbackSlot = Rc::new(std::cell::RefCell::new(None));
            let last_ts = std::cell::Cell::new(0.0_f64);

            let running_cb = Rc::clone(&running);
            let raf_id_cb = Rc::clone(&raf_id);
            let slot_cb = Rc::clone(&cb_slot);
            let cb = wasm_bindgen::closure::Closure::<dyn FnMut(f64)>::new(move |ts: f64| {
                raf_id_cb.set(None);
                if !running_cb.get() {
                    return;
                }
                if !*rotate.peek()
                    || *is_dragging.peek()
                    || fly_to_state.peek().is_some()
                    || *proj_sig.peek() != MapProjection::Globe
                {
                    running_cb.set(false);
                    return;
                }
                let prev = last_ts.get();
                // Cap step at ~30 FPS equivalent so rotation speed is independent of refresh rate.
                if prev == 0.0 || ts - prev >= 30.0 {
                    let dt = if prev == 0.0 {
                        0.033
                    } else {
                        ((ts - prev) / 1000.0).clamp(0.016, 0.1)
                    };
                    last_ts.set(ts);
                    let mut c = *cam_rot.peek();
                    c.lon = (c.lon + 9.0 * dt + 180.0).rem_euclid(360.0) - 180.0;
                    cam_rot.set(c);
                }
                if let Some(win) = web_sys::window()
                    && let Some(ref f) = *slot_cb.borrow()
                {
                    raf_id_cb.set(win.request_animation_frame(f.as_ref().unchecked_ref()).ok());
                }
            });
            raf_id.set(
                window
                    .request_animation_frame(cb.as_ref().unchecked_ref())
                    .ok(),
            );
            *cb_slot.borrow_mut() = Some(cb);
            *raf_eff.borrow_mut() = Some(RafGuard {
                active: running,
                raf_id,
                _cb: cb_slot,
            });
        });
    }

    let scene = use_memo(move || {
        let proj = *proj_sig.read();
        let cam = *cam_sig.read();
        let w = *width.read();
        let h = *height.read();
        let cfg = WorldMapConfig::default()
            .with_choropleth_scale(*choropleth_scale.read())
            .with_country_labels(*show_country_labels.read())
            .with_country_label_config(*country_label_config.read());
        Rc::new(build_world_map_scene_full(
            proj,
            cam,
            w,
            h,
            &country_values.read(),
            &routes.read(),
            &markers.read(),
            &pinned_callouts.read(),
            cfg,
        ))
    });

    use_context_provider(|| WorldMapContext {
        surface_id: surface_id.into(),
        projection: proj_sig,
        theme: theme_sig,
        camera: cam_sig,
        show_country_on_hover: hover_enabled,
        auto_rotate: rotate,
        wheel_zoom,
        is_dragging,
        pinned_callouts,
        country_values,
        choropleth_scale,
        show_country_labels,
        country_label_config,
        custom_metadata,
        routes,
        markers,
        selected_country: sel_sig,
        selected_marker,
        last_map_click,
        hovered_target,
        hovered_region,
        hover_client,
        on_hover,
        on_camera_change,
        on_projection_change,
        on_country_click,
        on_map_click,
        on_marker_click,
        on_context_menu,
        fly_to_state,
        scene,
        width,
        height,
    });

    let active_theme = *theme_sig.read();
    rsx! {
        div {
            class: "{class}",
            style: "position:relative;",
            "data-world-map": "",
            "data-map-theme": active_theme.as_str(),
            "data-hover-enabled": if *hover_enabled.read() { "true" } else { "false" },
            {children}
        }
    }
}
