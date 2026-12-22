//! `world_map::Root` — owns reactive `Memo<Rc<ProjectedWorldScene>>`, camera/theme signals,
//! selection state, and reduced-motion-aware 3D Globe auto-rotation.

use std::collections::HashMap;
use std::rc::Rc;

use adoreka_charts_core::world_map::{
    MapCamera, MapProjection, MapRoute, MapTheme, PinnedCountryCallout, build_world_map_scene,
};
use dioxus::prelude::*;

use super::context::{CountryClickEvent, MapClickEvent, WorldMapContext, resolve_initial_camera};

/// Headless root container for the 177-country interactive 3D Orthographic Globe and Flat WorldMap.
#[component]
pub fn Root(
    #[props(default)] initial_projection: MapProjection,
    #[props(default)] initial_camera: MapCamera,
    #[props(default)] initial_theme: MapTheme,
    #[props(default = true)] show_country_on_hover: bool,
    #[props(default = false)] auto_rotate: bool,
    #[props(default)] pinned_callouts: ReadSignal<Vec<PinnedCountryCallout>>,
    #[props(default)] country_values: ReadSignal<HashMap<String, f64>>,
    #[props(default)] custom_metadata: ReadSignal<HashMap<String, Vec<(String, String)>>>,
    #[props(default)] routes: ReadSignal<Vec<MapRoute>>,
    #[props(default)] on_country_click: Option<EventHandler<CountryClickEvent>>,
    #[props(default)] on_map_click: Option<EventHandler<MapClickEvent>>,
    #[props(default = 880.0)] width: ReadSignal<f64>,
    #[props(default = 410.0)] height: ReadSignal<f64>,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let projection = use_signal(|| initial_projection);
    let theme = use_signal(|| initial_theme);
    let resolved_cam = resolve_initial_camera(initial_projection, initial_camera);
    let camera = use_signal(|| resolved_cam);
    let hover_enabled = use_signal(|| show_country_on_hover);
    let rotate = use_signal(|| auto_rotate);
    let is_dragging = use_signal(|| false);
    let selected_country = use_signal(|| None::<String>);
    let last_map_click = use_signal(|| None::<MapClickEvent>);
    let hovered_region = use_signal(|| None::<String>);
    let hover_client = use_signal(|| None::<(f64, f64)>);

    #[cfg(target_arch = "wasm32")]
    {
        let mut cam_rot = camera;
        let _rotation = use_resource(move || async move {
            let active = *rotate.read()
                && !*is_dragging.read()
                && *projection.read() == MapProjection::Globe;
            if !active {
                return;
            }
            let reduced_motion = web_sys::window()
                .and_then(|w| w.match_media("(prefers-reduced-motion: reduce)").ok())
                .flatten()
                .is_some_and(|mql| mql.matches());
            if reduced_motion {
                return;
            }
            loop {
                gloo_timers::future::TimeoutFuture::new(50).await;
                if !*rotate.peek()
                    || *is_dragging.peek()
                    || *projection.peek() != MapProjection::Globe
                {
                    break;
                }
                let mut c = *cam_rot.peek();
                c.lon = (c.lon + 0.45 + 180.0).rem_euclid(360.0) - 180.0;
                cam_rot.set(c);
            }
        });
    }

    let scene = use_memo(move || {
        let proj = *projection.read();
        let cam = *camera.read();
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
        projection,
        theme,
        camera,
        show_country_on_hover: hover_enabled,
        auto_rotate: rotate,
        is_dragging,
        pinned_callouts,
        country_values,
        custom_metadata,
        routes,
        selected_country,
        last_map_click,
        hovered_region,
        hover_client,
        on_country_click,
        on_map_click,
        scene,
        width,
        height,
    });

    let active_theme = *theme.read();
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
