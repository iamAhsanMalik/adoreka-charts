//! Headless `world_map::Root`, `world_map::Canvas`, and `world_map::Tooltip`
//! primitives powered by the 177-country Natural Earth 1:110m dataset:
//! - `Memo<Rc<ProjectedWorldScene>>` so hovering countries never re-projects any geometry
//! - Exact orthographic 3D Globe horizon clipping & Equirectangular Flat projection
//! - Choropleth metric shading (`country_values`), per-country hover & `on_country_click`
//! - Great-circle SLERP routes (`routes`) with geodesic distance, bearing & transit metrics
//! - Collision-avoiding search-driven `pinned_callouts`, mouse-wheel zoom, drag-to-rotate,
//!   reactive `use_resource` opt-in `auto_rotate` (WCAG 2.2.2), and screen-reader a11y table.

use std::collections::HashMap;
use std::rc::Rc;

use adoreka_charts::format_number;
use adoreka_charts::world_map::{
    MapCamera, MapProjection, MapRoute, PinnedCountryCallout, ProjectedWorldScene,
    build_world_map_scene,
};
use dioxus::prelude::*;

/// Reactive state shared across `world_map::Root`, `world_map::Canvas`, `world_map::Tooltip`,
/// and custom control toolbars via [`use_world_map`].
#[derive(Clone, Copy)]
pub struct WorldMapContext {
    /// Active map projection (`MapProjection::Globe` or `MapProjection::Flat`).
    pub projection: Signal<MapProjection>,
    /// Active camera longitude, latitude, and zoom level.
    pub camera: Signal<MapCamera>,
    /// Whether hovering or keyboard-focusing regions updates the status tooltip.
    pub show_country_on_hover: Signal<bool>,
    /// Whether the 3D Globe continuously rotates when idle (paused while dragging; off by default per WCAG 2.2.2).
    pub auto_rotate: Signal<bool>,
    /// Internal drag state used to pause auto-rotation during pointer drags.
    pub is_dragging: Signal<bool>,
    /// Reactive list of pinned countries rendered with collision-free callout arrows.
    pub pinned_callouts: ReadSignal<Vec<PinnedCountryCallout>>,
    /// Choropleth metric values keyed by Natural Earth country name.
    pub country_values: ReadSignal<HashMap<String, f64>>,
    /// Great-circle SLERP routes rendered on the map.
    pub routes: ReadSignal<Vec<MapRoute>>,
    /// Currently selected Natural Earth country name.
    pub selected_country: Signal<Option<String>>,
    /// Currently hovered or keyboard-selected country/region summary.
    pub hovered_region: Signal<Option<String>>,
    /// Optional callback fired when a user clicks a country polygon.
    pub on_country_click: Option<EventHandler<String>>,
    /// Memoized, reference-counted projected world scene (`O(1)` clone on hot paths).
    pub scene: Memo<Rc<ProjectedWorldScene>>,
    /// Logical SVG viewport width.
    pub width: Signal<f64>,
    /// Logical SVG viewport height.
    pub height: Signal<f64>,
}

impl WorldMapContext {
    /// Smoothly centers/rotates the map camera onto a geographic coordinate `(lon, lat)`
    /// and pauses auto-rotation so the focused country stays centered.
    pub fn focus_country(&mut self, lon: f64, lat: f64) {
        if !lon.is_finite() || !lat.is_finite() {
            return;
        }
        self.auto_rotate.set(false);
        let mut cam = *self.camera.peek();
        cam.lon = ((lon + 180.0).rem_euclid(360.0)) - 180.0;
        cam.lat = lat.clamp(-55.0, 55.0);
        self.camera.set(cam);
    }

    /// Adjusts camera zoom by a multiplicative factor, clamped safely to `[0.6, 5.0]`.
    pub fn zoom_by(&mut self, factor: f64) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let mut cam = *self.camera.peek();
        let cur = if cam.zoom.is_finite() { cam.zoom } else { 1.0 };
        cam.zoom = (cur * factor).clamp(0.6, 5.0);
        self.camera.set(cam);
    }

    /// Resets the camera to the default framing for the active projection.
    pub fn reset_view(&mut self) {
        let proj = *self.projection.peek();
        self.camera
            .set(resolve_initial_camera(proj, MapCamera::default()));
    }
}

/// Escape-hatch hook to read or control the nearest ancestor `world_map::Root`.
pub fn use_world_map() -> WorldMapContext {
    use_context::<WorldMapContext>()
}

/// Headless root container for the 177-country interactive 3D Orthographic Globe and Flat WorldMap.
#[component]
pub fn Root(
    #[props(default)] initial_projection: MapProjection,
    #[props(default)] initial_camera: MapCamera,
    #[props(default = true)] show_country_on_hover: bool,
    #[props(default = false)] auto_rotate: bool,
    #[props(default)] pinned_callouts: ReadSignal<Vec<PinnedCountryCallout>>,
    #[props(default)] country_values: ReadSignal<HashMap<String, f64>>,
    #[props(default)] routes: ReadSignal<Vec<MapRoute>>,
    #[props(default)] on_country_click: Option<EventHandler<String>>,
    #[props(default = 880.0)] width: f64,
    #[props(default = 410.0)] height: f64,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let projection = use_signal(|| initial_projection);
    let resolved_cam = resolve_initial_camera(initial_projection, initial_camera);
    let camera = use_signal(|| resolved_cam);
    let hover_enabled = use_signal(|| show_country_on_hover);
    let rotate = use_signal(|| auto_rotate);
    let is_dragging = use_signal(|| false);
    let selected_country = use_signal(|| None::<String>);
    let hovered_region = use_signal(|| None::<String>);
    let mut width_sig = use_signal(|| width);
    if (*width_sig.peek() - width).abs() > 1e-6 {
        width_sig.set(width);
    }
    let mut height_sig = use_signal(|| height);
    if (*height_sig.peek() - height).abs() > 1e-6 {
        height_sig.set(height);
    }

    // Reactive 50ms animation timer on wasm32 driven by `use_resource`:
    // subscribes to `rotate`, `is_dragging`, and `projection` so toggling auto-rotate on/off
    // or ending a pointer drag cleanly starts or cancels the loop with zero idle timers.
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

    // Memoized 177-country projection scene: hovering a country never triggers re-projection.
    let scene = use_memo(move || {
        let proj = *projection.read();
        let cam = *camera.read();
        let w = *width_sig.read();
        let h = *height_sig.read();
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
        camera,
        show_country_on_hover: hover_enabled,
        auto_rotate: rotate,
        is_dragging,
        pinned_callouts,
        country_values,
        routes,
        selected_country,
        hovered_region,
        on_country_click,
        scene,
        width: width_sig,
        height: height_sig,
    });

    rsx! {
        div {
            class: "{class}",
            "data-world-map": "",
            "data-hover-enabled": if *hover_enabled.read() { "true" } else { "false" },
            {children}
        }
    }
}

fn resolve_initial_camera(
    initial_projection: MapProjection,
    initial_camera: MapCamera,
) -> MapCamera {
    if initial_projection == MapProjection::Flat && initial_camera == MapCamera::default() {
        MapCamera {
            lon: 5.0,
            lat: 12.0,
            zoom: 1.0,
        }
    } else {
        initial_camera
    }
}

/// Renders the memoized 177-country Natural Earth globe/flat map surface with exact orthographic
/// horizon clipping, choropleth fills, great-circle SLERP routes, drag rotation, wheel zoom,
/// keyboard navigation, collision-free callout arrows, and screen-reader data table.
#[component]
pub fn Canvas(#[props(default)] class: String) -> Element {
    let mut ctx = use_world_map();
    let scene = Rc::clone(&ctx.scene.read());
    let selected = ctx.selected_country.read().clone();
    let w = scene.width;
    let h = scene.height;
    let view_box = format!("0 0 {w} {h}");
    let mut drag_anchor = use_signal(|| None::<(f64, f64, f64, f64)>);
    let mut active_pin_idx = use_signal(|| None::<usize>);

    let on_key_down = move |evt: KeyboardEvent| {
        let list = ctx.pinned_callouts.peek().clone();
        if !list.is_empty() {
            let cur = *active_pin_idx.peek();
            let next = match evt.key() {
                Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => {
                    evt.prevent_default();
                    Some(cur.map(|i| (i + 1) % list.len()).unwrap_or(0))
                }
                Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => {
                    evt.prevent_default();
                    Some(match cur {
                        Some(0) | None => list.len() - 1,
                        Some(i) => i - 1,
                    })
                }
                Key::Named(NamedKey::Home) => {
                    evt.prevent_default();
                    Some(0)
                }
                Key::Named(NamedKey::End) => {
                    evt.prevent_default();
                    Some(list.len() - 1)
                }
                Key::Named(NamedKey::Escape) => {
                    if ctx.hovered_region.peek().is_some() || ctx.selected_country.peek().is_some()
                    {
                        evt.prevent_default();
                        active_pin_idx.set(None);
                        ctx.hovered_region.set(None);
                        ctx.selected_country.set(None);
                    }
                    return;
                }
                _ => return,
            };
            if let Some(idx) = next {
                active_pin_idx.set(Some(idx));
                let c = &list[idx];
                ctx.hovered_region.set(Some(format!(
                    "{} ({}) — {}",
                    c.name, c.code, c.primary_metric
                )));
            }
            return;
        }

        // Fallback keyboard camera pan/reset when no pinned callouts exist
        let mut cam = *ctx.camera.peek();
        match evt.key() {
            Key::Named(NamedKey::ArrowLeft) => {
                evt.prevent_default();
                cam.lon = (cam.lon - 12.0 + 180.0).rem_euclid(360.0) - 180.0;
                ctx.camera.set(cam);
            }
            Key::Named(NamedKey::ArrowRight) => {
                evt.prevent_default();
                cam.lon = (cam.lon + 12.0 + 180.0).rem_euclid(360.0) - 180.0;
                ctx.camera.set(cam);
            }
            Key::Named(NamedKey::ArrowUp) => {
                evt.prevent_default();
                cam.lat = (cam.lat + 8.0).clamp(-75.0, 75.0);
                ctx.camera.set(cam);
            }
            Key::Named(NamedKey::ArrowDown) => {
                evt.prevent_default();
                cam.lat = (cam.lat - 8.0).clamp(-75.0, 75.0);
                ctx.camera.set(cam);
            }
            Key::Named(NamedKey::Home) => {
                evt.prevent_default();
                ctx.reset_view();
            }
            Key::Named(NamedKey::Escape) => {
                if ctx.hovered_region.peek().is_some() || ctx.selected_country.peek().is_some() {
                    evt.prevent_default();
                    ctx.hovered_region.set(None);
                    ctx.selected_country.set(None);
                }
            }
            _ => {}
        }
    };

    rsx! {
        div {
            "data-world-map-canvas-wrap": "",
            style: "position:relative;",
            class: "{class}",
            svg {
                "data-world-map-canvas": "",
                tabindex: "0",
                role: "img",
                "aria-roledescription": "interactive world map",
                "aria-label": "Interactive 177-country geospatial world map. Drag to rotate, scroll to zoom, click countries to select, or use arrow keys to inspect.",
                view_box: "{view_box}",
                onkeydown: on_key_down,
                onwheel: move |evt| {
                    evt.prevent_default();
                    let delta = evt.delta().strip_units().y;
                    if delta < 0.0 {
                        ctx.zoom_by(1.12);
                    } else if delta > 0.0 {
                        ctx.zoom_by(0.89);
                    }
                },
                onpointerdown: move |evt| {
                    let pt = evt.client_coordinates();
                    let c = *ctx.camera.peek();
                    drag_anchor.set(Some((pt.x, pt.y, c.lon, c.lat)));
                    ctx.is_dragging.set(true);
                },
                onpointermove: move |evt| {
                    if let Some((sx, sy, start_lon, start_lat)) = *drag_anchor.peek() {
                        let pt = evt.client_coordinates();
                        let dx = pt.x - sx;
                        let dy = pt.y - sy;
                        let mut c = *ctx.camera.peek();
                        c.lon = (start_lon - dx * 0.35 + 180.0).rem_euclid(360.0) - 180.0;
                        c.lat = (start_lat + dy * 0.25).clamp(-75.0, 75.0);
                        ctx.camera.set(c);
                    }
                },
                onpointerup: move |_| {
                    drag_anchor.set(None);
                    ctx.is_dragging.set(false);
                },
                onpointercancel: move |_| {
                    drag_anchor.set(None);
                    ctx.is_dragging.set(false);
                },
                onpointerleave: move |_| {
                    drag_anchor.set(None);
                    ctx.is_dragging.set(false);
                    if ctx.hovered_region.peek().is_some() {
                        ctx.hovered_region.set(None);
                    }
                },

                if scene.projection == MapProjection::Globe {
                    circle {
                        cx: "{w * 0.5}",
                        cy: "{h * 0.5}",
                        r: "{scene.globe_radius}",
                        fill: "var(--dx-map-ocean, #0b1220)",
                        stroke: "var(--dx-map-border, #3f3f46)",
                        stroke_width: "1.2",
                    }
                } else {
                    rect {
                        x: "0",
                        y: "0",
                        width: "{w}",
                        height: "{h}",
                        rx: "10",
                        fill: "var(--dx-map-ocean, #0b1220)",
                        stroke: "var(--dx-map-border, #3f3f46)",
                        stroke_width: "1",
                    }
                }

                // Memoized graticule parallels & meridians
                g { "data-world-map-graticule": "", "aria-hidden": "true",
                    for (gi, d) in scene.graticule.iter().enumerate() {
                        path {
                            key: "grat-{gi}",
                            d: "{d}",
                            fill: "none",
                            stroke: "var(--dx-map-border, #3f3f46)",
                            stroke_width: "0.6",
                            stroke_opacity: "0.32",
                        }
                    }
                }

                // 177 Natural Earth 1:110m countries with choropleth shading, hover & click
                g { "data-world-map-land": "",
                    for country in scene.countries.iter() {
                        {
                            let country_name = country.name;
                            let is_selected = selected.as_deref() == Some(country_name);
                            let has_val = country.value.is_some();
                            let fill = if is_selected {
                                "var(--dx-accent, #6366f1)"
                            } else if has_val {
                                "var(--dx-accent, #6366f1)"
                            } else {
                                "var(--dx-map-land, #1e293b)"
                            };
                            let fill_opacity = if is_selected {
                                "0.95".to_string()
                            } else if has_val {
                                format!("{:.2}", 0.25 + country.intensity * 0.70)
                            } else {
                                "1".to_string()
                            };
                            let stroke = if is_selected {
                                "var(--dx-fg, #fafafa)"
                            } else {
                                "var(--dx-map-land-stroke, #475569)"
                            };
                            let stroke_width = if is_selected { "1.2" } else { "0.6" };
                            let hover_label = match country.value {
                                Some(v) => format!("{country_name} — {}", format_number(v)),
                                None => country_name.to_string(),
                            };
                            rsx! {
                                path {
                                    key: "ctry-{country_name}",
                                    "data-part": "country",
                                    "data-country": "{country_name}",
                                    "data-selected": if is_selected { "true" } else { "false" },
                                    "data-has-value": if has_val { "true" } else { "false" },
                                    d: "{country.d}",
                                    fill: "{fill}",
                                    fill_opacity: "{fill_opacity}",
                                    stroke: "{stroke}",
                                    stroke_width: "{stroke_width}",
                                    style: "cursor:pointer;",
                                    onpointerenter: move |_| {
                                        if ctx.hovered_region.peek().as_deref() != Some(hover_label.as_str()) {
                                            ctx.hovered_region.set(Some(hover_label.clone()));
                                        }
                                    },
                                    onpointerleave: move |_| {
                                        if ctx.hovered_region.peek().is_some() {
                                            ctx.hovered_region.set(None);
                                        }
                                    },
                                    onclick: move |evt| {
                                        evt.stop_propagation();
                                        ctx.selected_country.set(Some(country_name.to_string()));
                                        if let Some(cb) = ctx.on_country_click {
                                            cb.call(country_name.to_string());
                                        }
                                    },
                                }
                            }
                        }
                    }
                }

                // Great-circle SLERP routes
                if !scene.routes.is_empty() {
                    g { "data-world-map-routes": "",
                        for route in scene.routes.iter() {
                            {
                                let route_summary = format!(
                                    "{} · {} km · {}° {} · {:.0}h ({})",
                                    route.label,
                                    format_number(route.distance_km),
                                    route.bearing_deg.round() as i64,
                                    route.compass,
                                    route.transit_hours,
                                    route.mode.as_str()
                                );
                                rsx! {
                                    g {
                                        key: "rt-{route.id}",
                                        "data-world-map-route": "{route.id}",
                                        onpointerenter: move |_| {
                                            ctx.hovered_region.set(Some(route_summary.clone()));
                                        },
                                        onpointerleave: move |_| {
                                            if ctx.hovered_region.peek().is_some() {
                                                ctx.hovered_region.set(None);
                                            }
                                        },
                                        path {
                                            "data-part": "route",
                                            d: "{route.d}",
                                            fill: "none",
                                            stroke: "{route.color}",
                                            stroke_width: "1.8",
                                            stroke_dasharray: if route.mode == adoreka_charts::world_map::RouteMode::Sea { Some("4 3") } else { None },
                                            stroke_linecap: "round",
                                        }
                                        if route.start.visible {
                                            circle {
                                                cx: "{route.start.x}",
                                                cy: "{route.start.y}",
                                                r: "3.6",
                                                fill: "{route.color}",
                                                stroke: "var(--dx-chart-surface, #111114)",
                                                stroke_width: "1.2",
                                            }
                                        }
                                        if route.end.visible {
                                            circle {
                                                cx: "{route.end.x}",
                                                cy: "{route.end.y}",
                                                r: "3.6",
                                                fill: "{route.color}",
                                                stroke: "var(--dx-chart-surface, #111114)",
                                                stroke_width: "1.2",
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Data-driven Pinned Country Callout Arrows (with collision avoidance)
                g { "data-world-map-callouts": "",
                    for item in scene.callouts.iter() {
                        {
                            let hover_text = format!(
                                "{} ({}) — {}",
                                item.name, item.code, item.primary_metric
                            );
                            rsx! {
                                g {
                                    key: "pc-{item.code}",
                                    "data-world-map-callout": "{item.code}",
                                    onpointerenter: move |_| {
                                        ctx.hovered_region.set(Some(hover_text.clone()));
                                    },
                                    onpointerleave: move |_| {
                                        if ctx.hovered_region.peek().is_some() {
                                            ctx.hovered_region.set(None);
                                        }
                                    },
                                    line {
                                        x1: "{item.px}",
                                        y1: "{item.py}",
                                        x2: "{item.bx}",
                                        y2: "{item.by}",
                                        stroke: "{item.color}",
                                        stroke_width: "1.3",
                                        stroke_dasharray: "3 2",
                                    }
                                    circle {
                                        cx: "{item.px}",
                                        cy: "{item.py}",
                                        r: "4.2",
                                        fill: "{item.color}",
                                        stroke: "var(--dx-chart-surface, #111114)",
                                        stroke_width: "1.4",
                                    }
                                    rect {
                                        x: "{item.tx}",
                                        y: "{item.ty}",
                                        width: "{item.box_w}",
                                        height: "{item.box_h}",
                                        rx: "7",
                                        fill: "var(--dx-chart-surface, #111114)",
                                        stroke: "{item.color}",
                                        stroke_width: "1.1",
                                    }
                                    text {
                                        x: "{item.tx + 8.0}",
                                        y: "{item.ty + 12.5}",
                                        fill: "currentColor",
                                        font_size: "10",
                                        font_weight: "600",
                                        "{item.name} ({item.code})"
                                    }
                                    text {
                                        x: "{item.tx + 8.0}",
                                        y: "{item.ty + 24.5}",
                                        fill: "currentColor",
                                        fill_opacity: "0.92",
                                        font_size: "9.5",
                                        font_weight: "600",
                                        "{item.primary_metric}"
                                    }
                                    if let Some(sec) = &item.secondary_metric {
                                        text {
                                            x: "{item.tx + 8.0}",
                                            y: "{item.ty + 36.0}",
                                            fill: "currentColor",
                                            fill_opacity: "0.72",
                                            font_size: "8.8",
                                            font_weight: "500",
                                            "{sec}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Visually-hidden accessible summary table for screen readers
            if !scene.callouts.is_empty() || !scene.routes.is_empty() {
                table {
                    "data-world-map-a11y-table": "",
                    style: "position:absolute;left:0;top:0;display:block;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip:rect(0,0,0,0);clip-path:inset(50%);white-space:nowrap;border:0;",
                    caption { "World map pinned markets and routes" }
                    thead {
                        tr {
                            th { scope: "col", "Entity" }
                            th { scope: "col", "Metric" }
                        }
                    }
                    tbody {
                        for c in scene.callouts.iter() {
                            tr { key: "sr-c-{c.code}",
                                th { scope: "row", "{c.name} ({c.code})" }
                                td { "{c.primary_metric}" }
                            }
                        }
                        for r in scene.routes.iter() {
                            tr { key: "sr-r-{r.id}",
                                th { scope: "row", "{r.label}" }
                                td { "{format_number(r.distance_km)} km ({r.compass})" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Accessible `role="status"` live-region tooltip displaying the hovered or focused country/route.
#[component]
pub fn Tooltip(#[props(default)] class: String) -> Element {
    let ctx = use_world_map();
    let enabled = *ctx.show_country_on_hover.read();
    let hovered = if enabled {
        ctx.hovered_region.read().clone()
    } else {
        None
    };

    let is_active = hovered.is_some();
    rsx! {
        div {
            role: "status",
            "aria-live": "polite",
            "aria-atomic": "true",
            class: "{class}",
            "data-world-map-tooltip": "",
            "data-active": if is_active { "true" } else { "false" },
            style: if !is_active {
                "position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;"
            } else {
                ""
            },
            if let Some(ref region) = hovered {
                "{region}"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_flat_default_camera_override() {
        let flat = resolve_initial_camera(MapProjection::Flat, MapCamera::default());
        assert_eq!(flat.lon, 5.0);
        assert_eq!(flat.lat, 12.0);
        assert_eq!(flat.zoom, 1.0);
        let globe = resolve_initial_camera(MapProjection::Globe, MapCamera::default());
        assert_eq!(globe, MapCamera::default());
    }
}
