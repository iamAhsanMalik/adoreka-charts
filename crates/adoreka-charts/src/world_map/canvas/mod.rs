//! `world_map::Canvas` rendering the 177-country Natural Earth globe/flat map with scoped
//! `<defs>` gradient IDs, delegated `<svg>` hit-testing (zero per-country or per-marker boxed
//! closures!), proportional markers with pulse rings, progressive zoom-aware country labels,
//! weighted & animated great-circle routes, headless `on_context_menu` hook, Ctrl/Cmd-gated
//! wheel zoom, keyboard navigation (+/-/Enter/Space/Escape), optional SVG annotation `children`,
//! isolated `WorldMapSelectionOverlay`, and `WorldMapA11yTable`.

mod hit_test;
mod keyboard;
mod layers;

use std::rc::Rc;

use adoreka_charts_core::format_number;
use adoreka_charts_core::world_map::{
    MapProjection, country_index_at_lon_lat, iso2_to_flag, nearest_country, unproject_point,
};
use dioxus::prelude::*;

use crate::viewbox::ViewBoxTransform;

use super::a11y::WorldMapA11yTable;
use super::context::{
    CountryClickEvent, HoveredMapTarget, MapClickEvent, MapContextMenuEvent, MapContextTarget,
    MarkerClickEvent, use_world_map,
};
use super::overlay::WorldMapSelectionOverlay;

use hit_test::{format_marker_hover_label, hit_test_marker, hit_test_route_endpoint};
use keyboard::handle_map_keydown;
use layers::{
    render_callouts, render_countries, render_country_labels, render_markers, render_routes,
};

/// Renders the memoized 177-country Natural Earth globe/flat map surface.
#[component]
pub fn Canvas(
    #[props(default)] class: String,
    #[props(default = true)] show_selection_callout: bool,
    /// Optional custom SVG annotation elements rendered on top of the map inside the `<svg>`.
    #[props(default)]
    children: Option<Element>,
) -> Element {
    let mut ctx = use_world_map();
    let scene = Rc::clone(&ctx.scene.read());
    let active_theme = *ctx.theme.read();
    let sid = ctx.surface_id.read().clone();
    let w = scene.width;
    let h = scene.height;
    let view_box = format!("0 0 {w} {h}");
    let ocean_grad_id = format!("dx-map-{sid}-ocean");
    let atmo_grad_id = format!("dx-map-{sid}-atmo");
    let ocean_grad_url = format!("url(#{ocean_grad_id})");
    let atmo_grad_url = format!("url(#{atmo_grad_id})");
    let a11y_table_id = format!("dx-map-{sid}-a11y");
    let has_a11y_table = !scene.callouts.is_empty()
        || !scene.routes.is_empty()
        || !scene.markers.is_empty()
        || scene.countries.iter().any(|c| c.value.is_some());
    let described_by = has_a11y_table.then(|| a11y_table_id.clone());

    let needs_anim_css =
        scene.routes.iter().any(|r| r.animated) || scene.markers.iter().any(|m| m.pulse);
    let anim_css = if needs_anim_css {
        format!(
            "@keyframes dx-map-dash-{sid}{{from{{stroke-dashoffset:26;}}to{{stroke-dashoffset:0;}}}}\
             @keyframes dx-map-pulse-{sid}{{0%{{opacity:0.75;transform:scale(1);}}100%{{opacity:0;transform:scale(2.35);}}}}\
             @media (prefers-reduced-motion:reduce){{[data-world-map-canvas] [data-animated=\"true\"],[data-world-map-canvas] [data-part=\"marker-pulse\"]{{animation:none!important;}}}}",
        )
    } else {
        String::new()
    };

    let mut drag_anchor = use_signal(|| None::<(f64, f64, f64, f64)>);
    let mut last_drag_px = use_signal(|| (0.0_f64, 0.0_f64));
    let mut did_drag = use_signal(|| false);
    let active_pin_idx = use_signal(|| None::<usize>);
    let mut active_overlay_key = use_signal(|| None::<String>);
    let mut svg_rect = use_signal(|| None::<(f64, f64, f64, f64)>);
    let wheel_rect_in_flight = use_hook(|| Rc::new(std::cell::Cell::new(false)));
    let mut mounted_svg = use_signal(|| None::<Rc<MountedData>>);

    let (ocean_inner, ocean_outer) = active_theme.ocean_colors();
    let base_stroke = active_theme.land_stroke();

    let countries_layer = render_countries(&scene.countries, active_theme, base_stroke);
    let routes_layer = render_routes(&scene.routes, &sid, ctx, active_overlay_key);
    let markers_layer = render_markers(&scene.markers, &sid);
    let labels_layer = render_country_labels(&scene.country_labels);
    let callouts_layer = render_callouts(&scene.callouts, ctx, active_overlay_key);

    rsx! {
        div {
            "data-world-map-canvas-wrap": "",
            style: "position:relative;",
            class: "{class}",
            svg {
                "data-world-map-canvas": "",
                tabindex: "0",
                role: "group",
                "aria-roledescription": "interactive world map",
                "aria-label": "Interactive 177-country geospatial world map. Drag to rotate, use + and - keys (or Ctrl+scroll) to zoom, click any country, marker, or ocean point to inspect, or use arrow keys.",
                "aria-describedby": described_by,
                view_box: "{view_box}",
                width: "{w}",
                height: "{h}",
                style: "display:block;width:100%;height:auto;",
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
                        svg_rect.set(Some((
                            rect.origin.x,
                            rect.origin.y,
                            rect.size.width,
                            rect.size.height,
                        )));
                    }
                },
                onkeydown: move |evt| handle_map_keydown(evt, ctx, active_pin_idx),
                onwheel: move |evt| {
                    let mods = evt.modifiers();
                    let allow = *ctx.wheel_zoom.peek() || mods.ctrl() || mods.meta();
                    if !allow {
                        // Refresh cached SVG rect asynchronously when page scrolls beneath cursor,
                        // gated by an in-flight flag so trackpad scrolling cannot flood tasks.
                        if !wheel_rect_in_flight.get() {
                            wheel_rect_in_flight.set(true);
                            let in_flight = Rc::clone(&wheel_rect_in_flight);
                            let m_svg = mounted_svg;
                            let mut rect_sig = svg_rect;
                            spawn(async move {
                                if let Some(data) = m_svg.peek().clone()
                                    && let Ok(rect) = data.get_client_rect().await
                                {
                                    let next = (
                                        rect.origin.x,
                                        rect.origin.y,
                                        rect.size.width,
                                        rect.size.height,
                                    );
                                    let changed = (*rect_sig.peek()).is_none_or(|p| {
                                        (p.0 - next.0).abs() > 0.5
                                            || (p.1 - next.1).abs() > 0.5
                                            || (p.2 - next.2).abs() > 0.5
                                            || (p.3 - next.3).abs() > 0.5
                                    });
                                    if changed {
                                        rect_sig.set(Some(next));
                                    }
                                }
                                in_flight.set(false);
                            });
                        }
                        return;
                    }
                    evt.prevent_default();
                    ctx.cancel_fly_to();
                    let delta = evt.delta().strip_units().y;
                    if delta < 0.0 {
                        ctx.zoom_by(1.12);
                    } else if delta > 0.0 {
                        ctx.zoom_by(0.89);
                    }
                },
                oncontextmenu: move |evt| {
                    // Only suppress browser context menu when consumer attached `on_context_menu`.
                    let Some(cb) = ctx.on_context_menu else {
                        return;
                    };
                    evt.prevent_default();
                    let client = evt.client_coordinates();
                    let coords = evt.element_coordinates();
                    let sc = Rc::clone(&ctx.scene.peek());
                    let cam = *ctx.camera.peek();
                    let tf = ViewBoxTransform::from_rect(*svg_rect.peek(), sc.width, sc.height);
                    let (vx, vy) = if tf.valid {
                        tf.client_to_viewbox(client.x, client.y)
                    } else {
                        (coords.x, coords.y)
                    };
                    let Some((lon, lat)) =
                        unproject_point(vx, vy, sc.projection, cam, sc.width, sc.height)
                    else {
                        return;
                    };
                    let active_ov = active_overlay_key.peek().clone();
                    let target = if let Some(m) = hit_test_marker(vx, vy, &sc.markers) {
                        MapContextTarget::Marker {
                            id: m.id.clone(),
                            label: m.label.clone(),
                        }
                    } else if let Some(route_id) =
                        active_ov.as_deref().and_then(|k| k.strip_prefix("rt-"))
                        && let Some(r) = sc.routes.iter().find(|r| r.id == route_id)
                    {
                        MapContextTarget::Route {
                            id: r.id.clone(),
                            label: r.label.clone(),
                        }
                    } else if let Some(r) = hit_test_route_endpoint(vx, vy, &sc.routes) {
                        MapContextTarget::Route {
                            id: r.id.clone(),
                            label: r.label.clone(),
                        }
                    } else if let Some(gidx) = country_index_at_lon_lat(lon, lat)
                        && let Some(country) = sc.countries.iter().find(|c| c.index == gidx)
                    {
                        MapContextTarget::Country {
                            name: country.name.to_string(),
                            value: country.value,
                        }
                    } else {
                        MapContextTarget::Ocean
                    };
                    cb.call(MapContextMenuEvent {
                        client_x: client.x,
                        client_y: client.y,
                        lon,
                        lat,
                        target,
                    });
                },
                onpointerdown: move |evt| {
                    if evt
                        .trigger_button()
                        .is_some_and(|b| b != dioxus::html::input_data::MouseButton::Primary)
                    {
                        return;
                    }
                    ctx.cancel_fly_to();
                    active_overlay_key.set(None);
                    let pt = evt.client_coordinates();
                    let c = *ctx.camera.peek();
                    drag_anchor.set(Some((pt.x, pt.y, c.lon, c.lat)));
                    last_drag_px.set((pt.x, pt.y));
                    did_drag.set(false);
                    ctx.is_dragging.set(true);
                },
                onpointermove: move |evt| {
                    let pt = evt.client_coordinates();
                    if let Some((sx, sy, start_lon, start_lat)) = *drag_anchor.peek() {
                        let (lx, ly) = *last_drag_px.peek();
                        if (pt.x - lx).abs() < 1.5 && (pt.y - ly).abs() < 1.5 {
                            return;
                        }
                        last_drag_px.set((pt.x, pt.y));
                        let dx = pt.x - sx;
                        let dy = pt.y - sy;
                        if dx.abs() > 3.0 || dy.abs() > 3.0 {
                            did_drag.set(true);
                        }
                        let mut c = *ctx.camera.peek();
                        c.lon = (start_lon - dx * 0.35 + 180.0).rem_euclid(360.0) - 180.0;
                        c.lat = (start_lat + dy * 0.25).clamp(-75.0, 75.0);
                        ctx.set_camera(c);
                        return;
                    }
                    if !*ctx.show_country_on_hover.peek() {
                        return;
                    }
                    let sc = Rc::clone(&ctx.scene.peek());
                    let ov_key_opt = active_overlay_key.peek().clone();
                    if let Some(ov_key) = ov_key_opt {
                        let still_exists = ov_key
                            .strip_prefix("rt-")
                            .is_some_and(|id| sc.routes.iter().any(|r| r.id == id))
                            || ov_key
                                .strip_prefix("pc-")
                                .is_some_and(|code| sc.callouts.iter().any(|c| c.code == code));
                        if still_exists {
                            let moved = (*ctx.hover_client.peek()).is_none_or(|(px, py)| {
                                (pt.x - px).abs() >= 1.0 || (pt.y - py).abs() >= 1.0
                            });
                            if moved {
                                ctx.hover_client.set(Some((pt.x, pt.y)));
                            }
                            return;
                        }
                        active_overlay_key.set(None);
                    }
                    // Delegated hit-testing avoids per-country and per-marker closures.
                    let coords = evt.element_coordinates();
                    let cam = *ctx.camera.peek();
                    let tf = ViewBoxTransform::from_rect(*svg_rect.peek(), sc.width, sc.height);
                    let (vx, vy) = if tf.valid {
                        tf.client_to_viewbox(pt.x, pt.y)
                    } else {
                        (coords.x, coords.y)
                    };
                    if let Some(m) = hit_test_marker(vx, vy, &sc.markers) {
                        let lbl = format_marker_hover_label(m);
                        ctx.set_hovered(
                            Some(HoveredMapTarget::Marker {
                                id: m.id.clone(),
                                label: m.label.clone(),
                                value: m.value,
                                status: m.status,
                            }),
                            Some(lbl),
                            Some((pt.x, pt.y)),
                        );
                        return;
                    }
                    if let Some((lon, lat)) = unproject_point(
                        vx,
                        vy,
                        sc.projection,
                        cam,
                        sc.width,
                        sc.height,
                    ) && let Some(gidx) = country_index_at_lon_lat(lon, lat)
                        && let Some(country) = sc.countries.iter().find(|c| c.index == gidx)
                    {
                        let flag = iso2_to_flag(country.iso2);
                        let lbl = match country.value {
                            Some(v) => format!("{flag} {} — {}", country.name, format_number(v)),
                            None => format!("{flag} {}", country.name),
                        };
                        ctx.set_hovered(
                            Some(HoveredMapTarget::Country {
                                name: country.name.to_string(),
                                iso2: country.iso2.to_string(),
                                value: country.value,
                            }),
                            Some(lbl),
                            Some((pt.x, pt.y)),
                        );
                    } else {
                        ctx.clear_hover();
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
                    active_overlay_key.set(None);
                    ctx.is_dragging.set(false);
                    ctx.clear_hover();
                },
                onclick: move |evt| {
                    let client = evt.client_coordinates();
                    let coords = evt.element_coordinates();
                    // Snapshot scene & camera synchronously BEFORE await so auto-rotate cannot
                    // shift the unprojected country during `get_client_rect()`.
                    let click_sc = Rc::clone(&ctx.scene.peek());
                    let click_cam = *ctx.camera.peek();
                    async move {
                        if *did_drag.peek() {
                            did_drag.set(false);
                            return;
                        }
                        if let Some(data) = mounted_svg.peek().clone()
                            && let Ok(rect) = data.get_client_rect().await
                        {
                            svg_rect.set(Some((
                                rect.origin.x,
                                rect.origin.y,
                                rect.size.width,
                                rect.size.height,
                            )));
                        }
                        let tf =
                            ViewBoxTransform::from_rect(*svg_rect.peek(), click_sc.width, click_sc.height);
                        let (vx, vy) = if tf.valid {
                            tf.client_to_viewbox(client.x, client.y)
                        } else {
                            (coords.x, coords.y)
                        };
                        if let Some(m) = hit_test_marker(vx, vy, &click_sc.markers) {
                            ctx.selected_marker.set(Some(m.id.clone()));
                            if let Some(cb) = ctx.on_marker_click {
                                cb.call(MarkerClickEvent {
                                    id: m.id.clone(),
                                    label: m.label.clone(),
                                    lon: m.lon,
                                    lat: m.lat,
                                    value: m.value,
                                    status: m.status,
                                    client_x: client.x,
                                    client_y: client.y,
                                });
                            }
                            return;
                        }
                        if let Some((lon, lat)) = unproject_point(
                            vx,
                            vy,
                            click_sc.projection,
                            click_cam,
                            click_sc.width,
                            click_sc.height,
                        ) {
                            if let Some(gidx) = country_index_at_lon_lat(lon, lat)
                                && let Some(country) =
                                    click_sc.countries.iter().find(|c| c.index == gidx)
                            {
                                let country_name = country.name;
                                ctx.selected_marker.set(None);
                                ctx.selected_country.set(Some(country_name.to_string()));
                                if let Some(info) = ctx.country_info_peek(country_name) {
                                    let map_evt = MapClickEvent {
                                        lon,
                                        lat,
                                        country: Some(info.clone()),
                                        nearest_country: Some((info.name.clone(), 0.0)),
                                    };
                                    ctx.last_map_click.set(Some(map_evt.clone()));
                                    if let Some(cb) = ctx.on_country_click {
                                        cb.call(CountryClickEvent {
                                            info,
                                            client_x: client.x,
                                            client_y: client.y,
                                        });
                                    }
                                    if let Some(cb) = ctx.on_map_click {
                                        cb.call(map_evt);
                                    }
                                }
                                return;
                            }
                            let nearest = nearest_country(lon, lat).map(|(n, d)| (n.to_string(), d));
                            let map_evt = MapClickEvent {
                                lon,
                                lat,
                                country: None,
                                nearest_country: nearest,
                            };
                            ctx.selected_country.set(None);
                            ctx.selected_marker.set(None);
                            ctx.last_map_click.set(Some(map_evt.clone()));
                            if let Some(cb) = ctx.on_map_click {
                                cb.call(map_evt);
                            }
                        }
                    }
                },

                defs {
                    radialGradient {
                        id: "{ocean_grad_id}",
                        cx: "40%",
                        cy: "36%",
                        r: "68%",
                        stop { offset: "0%", stop_color: "{ocean_inner}" }
                        stop { offset: "100%", stop_color: "{ocean_outer}" }
                    }
                    radialGradient {
                        id: "{atmo_grad_id}",
                        cx: "50%",
                        cy: "50%",
                        r: "50%",
                        stop { offset: "86%", stop_color: "#38bdf8", stop_opacity: "0" }
                        stop { offset: "100%", stop_color: "#60a5fa", stop_opacity: "0.26" }
                    }
                    if needs_anim_css {
                        style { "{anim_css}" }
                    }
                }

                if scene.projection == MapProjection::Globe {
                    circle {
                        cx: "{w * 0.5}",
                        cy: "{h * 0.5}",
                        r: "{scene.globe_radius + 4.0}",
                        fill: "{atmo_grad_url}",
                        "aria-hidden": "true",
                    }
                    circle {
                        cx: "{w * 0.5}",
                        cy: "{h * 0.5}",
                        r: "{scene.globe_radius}",
                        fill: "{ocean_grad_url}",
                        stroke: "rgba(96, 165, 250, 0.35)",
                        stroke_width: "1.4",
                    }
                } else {
                    rect {
                        x: "0",
                        y: "0",
                        width: "{w}",
                        height: "{h}",
                        rx: "10",
                        fill: "{ocean_grad_url}",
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
                            stroke_width: "0.55",
                            stroke_opacity: "0.24",
                        }
                    }
                }

                // 177 Natural Earth 1:110m countries — ZERO per-country closures, never re-diffs on click
                {countries_layer}

                WorldMapSelectionOverlay { show_callout: show_selection_callout }

                {routes_layer}

                // Proportional markers / bubbles — ZERO per-marker closures (delegated hit-testing)
                {markers_layer}

                // Zoom-aware progressive country labels with collision avoidance
                {labels_layer}

                {callouts_layer}

                if let Some(annotations) = children {
                    {annotations}
                }
            }

            WorldMapA11yTable { scene, table_id: a11y_table_id }
        }
    }
}
