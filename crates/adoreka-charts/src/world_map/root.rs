//! `world_map::Root` — owns reactive `Memo<Rc<ProjectedWorldScene>>`, controlled/uncontrolled
//! projection/camera/theme/selection state, deterministic instance IDs, reactive hover &
//! auto-rotate flags, and `requestAnimationFrame`-driven 3D Globe auto-rotation (pauses in
//! background tabs and respects `prefers-reduced-motion: reduce`).

use std::collections::HashMap;
use std::rc::Rc;

use adoreka_charts_core::world_map::{
    MapCamera, MapProjection, MapRoute, MapTheme, PinnedCountryCallout, build_world_map_scene,
};
use dioxus::prelude::*;

use super::context::{
    CountryClickEvent, HoveredMapTarget, MapClickEvent, WorldMapContext, resolve_initial_camera,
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
    #[props(default)] pinned_callouts: ReadSignal<Vec<PinnedCountryCallout>>,
    #[props(default)] country_values: ReadSignal<HashMap<String, f64>>,
    #[props(default)] custom_metadata: ReadSignal<HashMap<String, Vec<(String, String)>>>,
    #[props(default)] routes: ReadSignal<Vec<MapRoute>>,
    #[props(default)] on_hover: Option<EventHandler<Option<HoveredMapTarget>>>,
    #[props(default)] on_camera_change: Option<EventHandler<MapCamera>>,
    #[props(default)] on_projection_change: Option<EventHandler<MapProjection>>,
    #[props(default)] on_country_click: Option<EventHandler<CountryClickEvent>>,
    #[props(default)] on_map_click: Option<EventHandler<MapClickEvent>>,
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
        let _theme_guard =
            use_hook(move || Rc::new(crate::chart::theme_bus::subscribe(theme_tick)));
        let mut last_doc_theme = use_signal(read_document_theme_attr);
        let mut theme_sync = theme_sig;
        use_effect(move || {
            let _ = *theme_tick.read();
            if !auto_follow_doc_theme {
                return;
            }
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

    let mut hover_enabled = use_signal(|| *show_country_on_hover.peek());
    let mut rotate = use_signal(|| *auto_rotate.peek());
    let is_dragging = use_signal(|| false);
    let last_map_click = use_signal(|| None::<MapClickEvent>);
    let hovered_target = use_signal(|| None::<HoveredMapTarget>);
    let hovered_region = use_signal(|| None::<String>);
    let hover_client = use_signal(|| None::<(f64, f64)>);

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

    #[cfg(target_arch = "wasm32")]
    {
        let raf_holder = use_hook(|| Rc::new(std::cell::RefCell::new(None::<RafGuard>)));
        let raf_eff = Rc::clone(&raf_holder);
        let mut cam_rot = cam_sig;
        use_effect(move || {
            let active =
                *rotate.read() && !*is_dragging.read() && *proj_sig.read() == MapProjection::Globe;
            if !active {
                *raf_eff.borrow_mut() = None;
                return;
            }
            let Some(window) = web_sys::window() else {
                return;
            };
            let reduced_motion = window
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
                .is_some_and(|mql| mql.matches());
            if reduced_motion {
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
                    || *proj_sig.peek() != MapProjection::Globe
                {
                    running_cb.set(false);
                    return;
                }
                let prev = last_ts.get();
                // Cap step at ~30 FPS equivalent so rotation speed is independent of refresh rate.
                if prev == 0.0 || ts - prev >= 33.0 {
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
        Rc::new(build_world_map_scene(
            proj,
            cam,
            w,
            h,
            &country_values.read(),
            &routes.read(),
            &pinned_callouts.read(),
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
        custom_metadata,
        routes,
        selected_country: sel_sig,
        last_map_click,
        hovered_target,
        hovered_region,
        hover_client,
        on_hover,
        on_camera_change,
        on_projection_change,
        on_country_click,
        on_map_click,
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
