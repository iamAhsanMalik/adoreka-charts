//! `world_map::Canvas` rendering the 177-country Natural Earth globe/flat map with scoped
//! `<defs>` gradient IDs, delegated `<svg>` hit-testing (zero per-country or per-marker boxed
//! closures!), proportional markers with pulse rings, progressive zoom-aware country labels,
//! weighted & animated great-circle routes, headless `on_context_menu` hook, Ctrl/Cmd-gated
//! wheel zoom, keyboard navigation (+/-/Enter/Space/Escape), optional SVG annotation `children`,
//! isolated `WorldMapSelectionOverlay`, and `WorldMapA11yTable`.

use std::rc::Rc;

use adoreka_charts_core::format_number;
use adoreka_charts_core::world_map::{
    MapProjection, MarkerStatus, ProjectedMarker, ProjectedRoute, RouteMode,
    country_index_at_lon_lat, iso2_to_flag, nearest_country, unproject_point,
};
use dioxus::prelude::*;

use crate::viewbox::ViewBoxTransform;

use super::a11y::WorldMapA11yTable;
use super::context::{
    CountryClickEvent, HoveredMapTarget, MapClickEvent, MapContextMenuEvent, MapContextTarget,
    MarkerClickEvent, use_world_map,
};
use super::overlay::WorldMapSelectionOverlay;

/// Delegated hit-test for proportional markers in SVG viewBox coordinates.
/// Returns the closest visible marker within `radius + 4px` (preferring topmost on ties).
fn hit_test_marker(vx: f64, vy: f64, markers: &[ProjectedMarker]) -> Option<&ProjectedMarker> {
    if !vx.is_finite() || !vy.is_finite() {
        return None;
    }
    let mut best: Option<(&ProjectedMarker, f64)> = None;
    for m in markers.iter() {
        let hit_r = m.radius + 4.0;
        let dx = vx - m.x;
        let dy = vy - m.y;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= hit_r * hit_r && best.is_none_or(|(_, b_sq)| dist_sq <= b_sq) {
            best = Some((m, dist_sq));
        }
    }
    best.map(|(m, _)| m)
}

/// Checks if a point in SVG viewBox coordinates is near a visible route endpoint.
fn hit_test_route_endpoint(vx: f64, vy: f64, routes: &[ProjectedRoute]) -> Option<&ProjectedRoute> {
    if !vx.is_finite() || !vy.is_finite() {
        return None;
    }
    const HIT_R_SQ: f64 = 64.0; // 8px radius
    for r in routes {
        if r.start.visible {
            let dx = vx - r.start.x;
            let dy = vy - r.start.y;
            if dx * dx + dy * dy <= HIT_R_SQ {
                return Some(r);
            }
        }
        if r.end.visible {
            let dx = vx - r.end.x;
            let dy = vy - r.end.y;
            if dx * dx + dy * dy <= HIT_R_SQ {
                return Some(r);
            }
        }
    }
    None
}

fn format_marker_hover_label(m: &ProjectedMarker) -> String {
    let base = match m.value {
        Some(v) => format!("{} — {}", m.label, format_number(v)),
        None => m.label.clone(),
    };
    match m.status {
        Some(s) if s != MarkerStatus::Normal => format!("{base} ({})", s.as_str()),
        _ => base,
    }
}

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
    let mut active_pin_idx = use_signal(|| None::<usize>);
    let mut active_overlay_key = use_signal(|| None::<String>);
    let mut svg_rect = use_signal(|| None::<(f64, f64, f64, f64)>);
    let wheel_rect_in_flight = use_hook(|| Rc::new(std::cell::Cell::new(false)));
    let mut mounted_svg = use_signal(|| None::<Rc<MountedData>>);

    let (ocean_inner, ocean_outer) = active_theme.ocean_colors();
    let base_stroke = active_theme.land_stroke();

    let on_key_down = move |evt: KeyboardEvent| {
        // Global zoom shortcuts (`+`, `=`, `-`) work with or without pinned callouts.
        match evt.key() {
            Key::Character(ref s) if s == "+" || s == "=" => {
                evt.prevent_default();
                ctx.zoom_by(1.22);
                return;
            }
            Key::Character(ref s) if s == "-" || s == "_" => {
                evt.prevent_default();
                ctx.zoom_by(0.82);
                return;
            }
            _ => {}
        }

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
                        Some(i) => i.min(list.len()).saturating_sub(1),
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
                Key::Named(NamedKey::Enter) => {
                    if let Some(idx) = cur
                        && let Some(c) = list.get(idx)
                    {
                        evt.prevent_default();
                        ctx.select_country(c.name.clone());
                        ctx.focus_country(c.lon, c.lat);
                    }
                    return;
                }
                Key::Character(ref s) if s == " " => {
                    if let Some(idx) = cur
                        && let Some(c) = list.get(idx)
                    {
                        evt.prevent_default();
                        ctx.select_country(c.name.clone());
                        ctx.focus_country(c.lon, c.lat);
                    }
                    return;
                }
                Key::Named(NamedKey::Escape) => {
                    let has_state = ctx.hovered_region.peek().is_some()
                        || ctx.selected_country.peek().is_some()
                        || ctx.selected_marker.peek().is_some();
                    if has_state {
                        evt.prevent_default();
                        active_pin_idx.set(None);
                        ctx.clear_hover();
                        ctx.clear_selection();
                    }
                    return;
                }
                _ => return,
            };
            if let Some(idx) = next {
                let Some(c) = list.get(idx) else {
                    return;
                };
                active_pin_idx.set(Some(idx));
                let lbl = format!(
                    "{} {} ({}) — {}",
                    iso2_to_flag(&c.code),
                    c.name,
                    c.code,
                    c.primary_metric
                );
                ctx.set_hovered(
                    Some(HoveredMapTarget::Callout {
                        name: c.name.clone(),
                        code: c.code.clone(),
                        primary_metric: c.primary_metric.clone(),
                    }),
                    Some(lbl),
                    None,
                );
            }
            return;
        }

        let mut cam = *ctx.camera.peek();
        match evt.key() {
            Key::Named(NamedKey::ArrowLeft) => {
                evt.prevent_default();
                ctx.cancel_fly_to();
                cam.lon = (cam.lon - 12.0 + 180.0).rem_euclid(360.0) - 180.0;
                ctx.set_camera(cam);
            }
            Key::Named(NamedKey::ArrowRight) => {
                evt.prevent_default();
                ctx.cancel_fly_to();
                cam.lon = (cam.lon + 12.0 + 180.0).rem_euclid(360.0) - 180.0;
                ctx.set_camera(cam);
            }
            Key::Named(NamedKey::ArrowUp) => {
                evt.prevent_default();
                ctx.cancel_fly_to();
                cam.lat = (cam.lat + 8.0).clamp(-75.0, 75.0);
                ctx.set_camera(cam);
            }
            Key::Named(NamedKey::ArrowDown) => {
                evt.prevent_default();
                ctx.cancel_fly_to();
                cam.lat = (cam.lat - 8.0).clamp(-75.0, 75.0);
                ctx.set_camera(cam);
            }
            Key::Named(NamedKey::Home) => {
                evt.prevent_default();
                ctx.reset_view();
            }
            Key::Named(NamedKey::Escape) => {
                let has_state = ctx.hovered_region.peek().is_some()
                    || ctx.selected_country.peek().is_some()
                    || ctx.selected_marker.peek().is_some();
                if has_state {
                    evt.prevent_default();
                    ctx.clear_hover();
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
                onkeydown: on_key_down,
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
                        let still_exists = sc
                            .routes
                            .iter()
                            .any(|r| format!("rt-{}", r.id) == ov_key)
                            || sc
                                .callouts
                                .iter()
                                .any(|c| format!("pc-{}", c.code) == ov_key);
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
                    // Delegated hit-testing replaces per-country & per-marker boxed closures!
                    let cam = *ctx.camera.peek();
                    let tf = ViewBoxTransform::from_rect(*svg_rect.peek(), sc.width, sc.height);
                    let (vx, vy) = tf.client_to_viewbox(pt.x, pt.y);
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
                                if let Some(info) = ctx.country_info(country_name) {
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
                g { "data-world-map-land": "",
                    for country in scene.countries.iter() {
                        {
                            let has_val = country.value.is_some();
                            let fill = if has_val {
                                "var(--dx-accent, #6366f1)"
                            } else {
                                active_theme.country_fill(country.continent, country.index)
                            };
                            let fill_opacity = if has_val {
                                format!("{:.2}", 0.36 + country.intensity * 0.60)
                            } else {
                                "1".to_string()
                            };
                            rsx! {
                                path {
                                    key: "ctry-{country.name}",
                                    "data-part": "country",
                                    "data-country": "{country.name}",
                                    "data-iso2": "{country.iso2}",
                                    "data-continent": "{country.continent.slug()}",
                                    "data-has-value": if has_val { "true" } else { "false" },
                                    d: "{country.d}",
                                    fill: "{fill}",
                                    fill_opacity: "{fill_opacity}",
                                    stroke: "{base_stroke}",
                                    stroke_width: "0.55",
                                    style: "cursor:pointer;",
                                }
                            }
                        }
                    }
                }

                WorldMapSelectionOverlay { show_callout: show_selection_callout }

                if !scene.routes.is_empty() {
                    g { "data-world-map-routes": "",
                        for route in scene.routes.iter() {
                            {
                                let route_id = route.id.clone();
                                let route_ov_enter = format!("rt-{}", route.id);
                                let route_ov_leave = route_ov_enter.clone();
                                let route_label = route.label.clone();
                                let route_dist = route.distance_km;
                                let route_summary = format!(
                                    "{} · {} km · {}° {} · {:.0}h ({})",
                                    route.label,
                                    format_number(route.distance_km),
                                    route.bearing_deg.round() as i64,
                                    route.compass,
                                    route.transit_hours,
                                    route.mode.as_str()
                                );
                                let dash = if route.animated {
                                    Some(if route.mode == RouteMode::Sea { "5 4" } else { "8 5" })
                                } else if route.mode == RouteMode::Sea {
                                    Some("4 3")
                                } else {
                                    None
                                };
                                let anim_style = if route.animated {
                                    Some(format!("animation:dx-map-dash-{sid} 2.4s linear infinite;"))
                                } else {
                                    None
                                };
                                let stroke_w = format!("{:.2}", route.stroke_width);
                                rsx! {
                                    g {
                                        key: "rt-{route.id}",
                                        "data-world-map-route": "{route.id}",
                                        onpointerenter: move |evt| {
                                            active_overlay_key.set(Some(route_ov_enter.clone()));
                                            if *ctx.show_country_on_hover.peek() {
                                                let pt = evt.client_coordinates();
                                                ctx.set_hovered(
                                                    Some(HoveredMapTarget::Route {
                                                        id: route_id.clone(),
                                                        label: route_label.clone(),
                                                        distance_km: route_dist,
                                                    }),
                                                    Some(route_summary.clone()),
                                                    Some((pt.x, pt.y)),
                                                );
                                            }
                                        },
                                        onpointerleave: move |_| {
                                            if active_overlay_key.peek().as_deref()
                                                == Some(route_ov_leave.as_str())
                                            {
                                                active_overlay_key.set(None);
                                                ctx.clear_hover();
                                            }
                                        },
                                        path {
                                            "data-part": "route",
                                            "data-animated": if route.animated { "true" } else { "false" },
                                            d: "{route.d}",
                                            fill: "none",
                                            stroke: "{route.color}",
                                            stroke_width: "{stroke_w}",
                                            stroke_dasharray: dash,
                                            stroke_linecap: "round",
                                            style: anim_style,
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

                // Proportional markers / bubbles — ZERO per-marker closures (delegated hit-testing)
                if !scene.markers.is_empty() {
                    g { "data-world-map-markers": "",
                        for marker in scene.markers.iter() {
                            {
                                let status_str = marker
                                    .status
                                    .unwrap_or(MarkerStatus::Normal)
                                    .as_str();
                                let pulse_style = format!(
                                    "animation:dx-map-pulse-{sid} 2.2s ease-out infinite;transform-box:fill-box;transform-origin:center;pointer-events:none;"
                                );
                                rsx! {
                                    g {
                                        key: "mk-{marker.id}",
                                        "data-world-map-marker": "{marker.id}",
                                        "data-status": "{status_str}",
                                        if marker.pulse {
                                            circle {
                                                "data-part": "marker-pulse",
                                                cx: "{marker.x:.2}",
                                                cy: "{marker.y:.2}",
                                                r: "{marker.radius:.2}",
                                                fill: "none",
                                                stroke: "{marker.color}",
                                                stroke_width: "1.8",
                                                style: "{pulse_style}",
                                            }
                                        }
                                        circle {
                                            "data-part": "marker",
                                            "data-marker-id": "{marker.id}",
                                            "data-status": "{status_str}",
                                            cx: "{marker.x:.2}",
                                            cy: "{marker.y:.2}",
                                            r: "{marker.radius:.2}",
                                            fill: "{marker.color}",
                                            fill_opacity: "0.86",
                                            stroke: "var(--dx-chart-surface, #111114)",
                                            stroke_width: "1.35",
                                            style: "cursor:pointer;",
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Zoom-aware progressive country labels with collision avoidance
                if !scene.country_labels.is_empty() {
                    g {
                        "data-world-map-labels": "",
                        "aria-hidden": "true",
                        style: "pointer-events:none;user-select:none;",
                        for lbl in scene.country_labels.iter() {
                            {
                                let font_size = match lbl.tier {
                                    0 => "10.0",
                                    1 => "9.0",
                                    _ => "8.2",
                                };
                                rsx! {
                                    text {
                                        key: "clbl-{lbl.iso2}-{lbl.name}",
                                        "data-part": "country-label",
                                        "data-country": "{lbl.name}",
                                        "data-iso2": "{lbl.iso2}",
                                        "data-tier": "{lbl.tier}",
                                        x: "{lbl.x:.1}",
                                        y: "{lbl.y:.1}",
                                        text_anchor: "middle",
                                        dominant_baseline: "central",
                                        font_size: "{font_size}",
                                        font_weight: "600",
                                        fill: "var(--dx-map-label-fg, currentColor)",
                                        fill_opacity: "0.88",
                                        style: "paint-order:stroke;stroke:var(--dx-map-label-halo, var(--dx-chart-surface, #111114));stroke-width:2.6px;stroke-linejoin:round;",
                                        "{lbl.display_name}"
                                    }
                                }
                            }
                        }
                    }
                }

                g { "data-world-map-callouts": "",
                    for item in scene.callouts.iter() {
                        {
                            let flag = iso2_to_flag(&item.code);
                            let c_name = item.name.clone();
                            let c_code = item.code.clone();
                            let c_ov_enter = format!("pc-{}", item.code);
                            let c_ov_leave = c_ov_enter.clone();
                            let c_metric = item.primary_metric.clone();
                            let hover_text = format!(
                                "{flag} {} ({}) — {}",
                                item.name, item.code, item.primary_metric
                            );
                            rsx! {
                                g {
                                    key: "pc-{item.code}",
                                    "data-world-map-callout": "{item.code}",
                                    onpointerenter: move |evt| {
                                        active_overlay_key.set(Some(c_ov_enter.clone()));
                                        if *ctx.show_country_on_hover.peek() {
                                            let pt = evt.client_coordinates();
                                            ctx.set_hovered(
                                                Some(HoveredMapTarget::Callout {
                                                    name: c_name.clone(),
                                                    code: c_code.clone(),
                                                    primary_metric: c_metric.clone(),
                                                }),
                                                Some(hover_text.clone()),
                                                Some((pt.x, pt.y)),
                                            );
                                        }
                                    },
                                    onpointerleave: move |_| {
                                        if active_overlay_key.peek().as_deref()
                                            == Some(c_ov_leave.as_str())
                                        {
                                            active_overlay_key.set(None);
                                            ctx.clear_hover();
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

                if let Some(annotations) = children {
                    {annotations}
                }
            }

            WorldMapA11yTable { scene, table_id: a11y_table_id }
        }
    }
}
