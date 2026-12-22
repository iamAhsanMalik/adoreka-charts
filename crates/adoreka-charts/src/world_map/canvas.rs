//! `world_map::Canvas` and isolated `WorldMapSelectionOverlay` rendering the 177-country
//! Natural Earth globe/flat map, graticule, SLERP routes, pinned callouts, and a11y table.

use std::rc::Rc;

use adoreka_charts_core::format_number;
use adoreka_charts_core::world_map::{
    MapProjection, iso2_to_flag, nearest_country, project_point, unproject_point,
};
use dioxus::prelude::*;

use super::context::{CountryClickEvent, MapClickEvent, use_world_map};

/// Renders the memoized 177-country Natural Earth globe/flat map surface with Apple Maps–style
/// color themes, exact orthographic horizon clipping, choropleth fills, great-circle SLERP routes,
/// click-anywhere coordinate unprojection, isolated 1-path selection overlay + pin-style callout,
/// drag rotation, wheel zoom, keyboard nav, and a11y table.
#[component]
pub fn Canvas(
    #[props(default)] class: String,
    #[props(default = true)] show_selection_callout: bool,
) -> Element {
    let mut ctx = use_world_map();
    let scene = Rc::clone(&ctx.scene.read());
    let active_theme = *ctx.theme.read();
    let w = scene.width;
    let h = scene.height;
    let view_box = format!("0 0 {w} {h}");
    let mut drag_anchor = use_signal(|| None::<(f64, f64, f64, f64)>);
    let mut last_drag_px = use_signal(|| (0.0_f64, 0.0_f64));
    let mut did_drag = use_signal(|| false);
    let mut active_pin_idx = use_signal(|| None::<usize>);
    let mut svg_rect = use_signal(|| None::<(f64, f64, f64, f64)>);
    let mut mounted_svg = use_signal(|| None::<Rc<MountedData>>);

    let (ocean_inner, ocean_outer) = active_theme.ocean_colors();
    let base_stroke = active_theme.land_stroke();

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
                    let has_state = ctx.hovered_region.peek().is_some()
                        || ctx.selected_country.peek().is_some();
                    if has_state {
                        evt.prevent_default();
                        active_pin_idx.set(None);
                        ctx.hovered_region.set(None);
                        ctx.hover_client.set(None);
                        ctx.clear_selection();
                    }
                    return;
                }
                _ => return,
            };
            if let Some(idx) = next {
                active_pin_idx.set(Some(idx));
                ctx.hover_client.set(None);
                let c = &list[idx];
                ctx.hovered_region.set(Some(format!(
                    "{} {} ({}) — {}",
                    iso2_to_flag(&c.code),
                    c.name,
                    c.code,
                    c.primary_metric
                )));
            }
            return;
        }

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
                let has_state =
                    ctx.hovered_region.peek().is_some() || ctx.selected_country.peek().is_some();
                if has_state {
                    evt.prevent_default();
                    ctx.hovered_region.set(None);
                    ctx.hover_client.set(None);
                    ctx.clear_selection();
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
                role: "group",
                "aria-roledescription": "interactive world map",
                "aria-label": "Interactive 177-country geospatial world map. Drag to rotate, scroll to zoom, click any country or ocean point to inspect, or use arrow keys.",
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
                        svg_rect.set(Some(next));
                    }
                },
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
                    last_drag_px.set((pt.x, pt.y));
                    did_drag.set(false);
                    ctx.is_dragging.set(true);
                },
                onpointermove: move |evt| {
                    let pt = evt.client_coordinates();
                    if let Some((sx, sy, start_lon, start_lat)) = *drag_anchor.peek() {
                        let (lx, ly) = *last_drag_px.peek();
                        if (pt.x - lx).abs() < 0.75 && (pt.y - ly).abs() < 0.75 {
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
                        ctx.camera.set(c);
                    } else if ctx.hovered_region.peek().is_some()
                        && *ctx.show_country_on_hover.peek()
                    {
                        ctx.hover_client.set(Some((pt.x, pt.y)));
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
                    if ctx.hover_client.peek().is_some() {
                        ctx.hover_client.set(None);
                    }
                },
                onclick: move |evt| {
                    if *did_drag.peek() {
                        return;
                    }
                    let sc = ctx.scene.peek();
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
                    if let Some((lon, lat)) = unproject_point(
                        vx,
                        vy,
                        sc.projection,
                        *ctx.camera.peek(),
                        sc.width,
                        sc.height,
                    ) {
                        let nearest = nearest_country(lon, lat).map(|(n, d)| (n.to_string(), d));
                        let map_evt = MapClickEvent {
                            lon,
                            lat,
                            country: None,
                            nearest_country: nearest,
                        };
                        ctx.selected_country.set(None);
                        ctx.last_map_click.set(Some(map_evt.clone()));
                        if let Some(cb) = ctx.on_map_click {
                            cb.call(map_evt);
                        }
                    }
                },

                defs {
                    radialGradient {
                        id: "dx-ocean-grad",
                        cx: "40%",
                        cy: "36%",
                        r: "68%",
                        stop { offset: "0%", stop_color: "{ocean_inner}" }
                        stop { offset: "100%", stop_color: "{ocean_outer}" }
                    }
                    radialGradient {
                        id: "dx-globe-atmo",
                        cx: "50%",
                        cy: "50%",
                        r: "50%",
                        stop { offset: "86%", stop_color: "#38bdf8", stop_opacity: "0" }
                        stop { offset: "100%", stop_color: "#60a5fa", stop_opacity: "0.26" }
                    }
                }

                if scene.projection == MapProjection::Globe {
                    circle {
                        cx: "{w * 0.5}",
                        cy: "{h * 0.5}",
                        r: "{scene.globe_radius + 4.0}",
                        fill: "url(#dx-globe-atmo)",
                        "aria-hidden": "true",
                    }
                    circle {
                        cx: "{w * 0.5}",
                        cy: "{h * 0.5}",
                        r: "{scene.globe_radius}",
                        fill: "url(#dx-ocean-grad)",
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
                        fill: "url(#dx-ocean-grad)",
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

                // 177 Natural Earth 1:110m countries — never re-diffs on country click/selection
                g { "data-world-map-land": "",
                    for country in scene.countries.iter() {
                        {
                            let country_name = country.name;
                            let country_iso2 = country.iso2;
                            let country_cont = country.continent;
                            let has_val = country.value.is_some();
                            let fill = if has_val {
                                "var(--dx-accent, #6366f1)"
                            } else {
                                active_theme.country_fill(country_cont, country.index)
                            };
                            let fill_opacity = if has_val {
                                format!("{:.2}", 0.36 + country.intensity * 0.60)
                            } else {
                                "1".to_string()
                            };
                            let flag = iso2_to_flag(country_iso2);
                            let hover_label = match country.value {
                                Some(v) => format!("{flag} {country_name} — {}", format_number(v)),
                                None => format!("{flag} {country_name}"),
                            };
                            rsx! {
                                path {
                                    key: "ctry-{country_name}",
                                    "data-part": "country",
                                    "data-country": "{country_name}",
                                    "data-iso2": "{country_iso2}",
                                    "data-continent": "{country_cont.slug()}",
                                    "data-has-value": if has_val { "true" } else { "false" },
                                    d: "{country.d}",
                                    fill: "{fill}",
                                    fill_opacity: "{fill_opacity}",
                                    stroke: "{base_stroke}",
                                    stroke_width: "0.55",
                                    style: "cursor:pointer;",
                                    onpointerenter: move |evt| {
                                        let pt = evt.client_coordinates();
                                        if *ctx.show_country_on_hover.peek() {
                                            ctx.hover_client.set(Some((pt.x, pt.y)));
                                        }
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
                                        if *did_drag.peek() {
                                            return;
                                        }
                                        ctx.selected_country.set(Some(country_name.to_string()));
                                        if let Some(info) = ctx.country_info(country_name) {
                                            let client = evt.client_coordinates();
                                            let lon = info.centroid_lon;
                                            let lat = info.centroid_lat;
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
                                    },
                                }
                            }
                        }
                    }
                }

                // Isolated 1-path selection overlay + pin-style callout — never re-diffs 177 paths
                WorldMapSelectionOverlay { show_callout: show_selection_callout }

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
                                        onpointerenter: move |evt| {
                                            let pt = evt.client_coordinates();
                                            if *ctx.show_country_on_hover.peek() {
                                                ctx.hover_client.set(Some((pt.x, pt.y)));
                                            }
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
                                            stroke_dasharray: if route.mode == adoreka_charts_core::world_map::RouteMode::Sea { Some("4 3") } else { None },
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

                // Data-driven Pinned Country Callout Arrows (with collision avoidance + flags)
                g { "data-world-map-callouts": "",
                    for item in scene.callouts.iter() {
                        {
                            let flag = iso2_to_flag(&item.code);
                            let hover_text = format!(
                                "{flag} {} ({}) — {}",
                                item.name, item.code, item.primary_metric
                            );
                            rsx! {
                                g {
                                    key: "pc-{item.code}",
                                    "data-world-map-callout": "{item.code}",
                                    onpointerenter: move |evt| {
                                        let pt = evt.client_coordinates();
                                        if *ctx.show_country_on_hover.peek() {
                                            ctx.hover_client.set(Some((pt.x, pt.y)));
                                        }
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
                                        "{flag} {item.name} ({item.code})"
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

/// Isolated 1-path selection overlay + pin-style callout so clicking any country highlights it
/// and displays an anchored callout without re-diffing the 177-country base layer.
#[component]
fn WorldMapSelectionOverlay(show_callout: bool) -> Element {
    let ctx = use_world_map();
    let selected = ctx.selected_country.read().clone();
    let Some(name) = selected else {
        return rsx! {};
    };
    let scene = Rc::clone(&ctx.scene.read());
    let Some(country) = scene.countries.iter().find(|c| c.name == name) else {
        return rsx! {};
    };

    let already_pinned = ctx
        .pinned_callouts
        .read()
        .iter()
        .any(|p| p.name.eq_ignore_ascii_case(country.name));

    let callout_geom = if show_callout && !already_pinned {
        ctx.country_info(country.name).and_then(|info| {
            let pt = project_point(
                info.centroid_lon,
                info.centroid_lat,
                scene.projection,
                *ctx.camera.read(),
                scene.width,
                scene.height,
            );
            if !pt.visible {
                return None;
            }
            let title = format!("{} {} ({})", info.flag, info.name, info.iso2);
            let sub = match info.metric_value {
                Some(v) => format!("{} · {}", info.capital, format_number(v)),
                None => format!("{} · {}", info.capital, info.utc_offset),
            };
            let max_chars = title.chars().count().max(sub.chars().count());
            let box_w = ((max_chars as f64) * 5.9 + 20.0).clamp(112.0, 210.0);
            let box_h = 34.0;
            let on_right = pt.x < scene.width * 0.62;
            let tx = (if on_right {
                pt.x + 28.0
            } else {
                pt.x - box_w - 28.0
            })
            .clamp(8.0, (scene.width - box_w - 8.0).max(8.0));
            let ty = (pt.y - 36.0).clamp(8.0, (scene.height - box_h - 8.0).max(8.0));
            let bx = if on_right { tx } else { tx + box_w };
            let by = ty + box_h * 0.5;
            Some((
                info.iso2, pt.x, pt.y, bx, by, tx, ty, box_w, box_h, title, sub,
            ))
        })
    } else {
        None
    };

    rsx! {
        g { "data-world-map-selection": "", style: "pointer-events:none;",
            path {
                "data-part": "selected-country",
                "data-country": "{country.name}",
                "data-selected": "true",
                d: "{country.d}",
                fill: "var(--dx-accent, #6366f1)",
                fill_opacity: "0.92",
                stroke: "#ffffff",
                stroke_width: "1.4",
            }
            if let Some((iso2, px, py, bx, by, tx, ty, box_w, box_h, title, sub)) = callout_geom {
                g { "data-world-map-selection-callout": "{iso2}",
                    line {
                        x1: "{px}",
                        y1: "{py}",
                        x2: "{bx}",
                        y2: "{by}",
                        stroke: "var(--dx-accent, #6366f1)",
                        stroke_width: "1.4",
                        stroke_dasharray: "3 2",
                    }
                    circle {
                        cx: "{px}",
                        cy: "{py}",
                        r: "4.2",
                        fill: "var(--dx-accent, #6366f1)",
                        stroke: "#ffffff",
                        stroke_width: "1.4",
                    }
                    rect {
                        x: "{tx}",
                        y: "{ty}",
                        width: "{box_w}",
                        height: "{box_h}",
                        rx: "7",
                        fill: "var(--dx-chart-surface, #111114)",
                        stroke: "var(--dx-accent, #6366f1)",
                        stroke_width: "1.2",
                    }
                    text {
                        x: "{tx + 8.0}",
                        y: "{ty + 13.5}",
                        fill: "currentColor",
                        font_size: "10",
                        font_weight: "600",
                        "{title}"
                    }
                    text {
                        x: "{tx + 8.0}",
                        y: "{ty + 26.0}",
                        fill: "currentColor",
                        fill_opacity: "0.78",
                        font_size: "9",
                        font_weight: "500",
                        "{sub}"
                    }
                }
            }
        }
    }
}
