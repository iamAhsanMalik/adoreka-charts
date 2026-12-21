//! Headless `world_map::Root`, `world_map::Canvas`, and `world_map::Tooltip`
//! primitives with real projected continents, pointer drag-to-rotate, keyboard
//! A11y navigation, collision-avoiding search-driven `pinned_callouts`, and
//! `show_country_on_hover` toggle.

use adoreka_charts::world_map::{
    MapCamera, MapProjection, PinnedCountryCallout, continent_polygons, project_point,
    project_ring_path,
};
use dioxus::prelude::*;

#[derive(Clone, Copy)]
pub struct WorldMapContext {
    pub projection: Signal<MapProjection>,
    pub camera: Signal<MapCamera>,
    pub show_country_on_hover: Signal<bool>,
    pub auto_rotate: Signal<bool>,
    pub pinned_callouts: ReadSignal<Vec<PinnedCountryCallout>>,
    pub hovered_region: Signal<Option<String>>,
    pub width: Signal<f64>,
    pub height: Signal<f64>,
}

pub fn use_world_map() -> WorldMapContext {
    use_context::<WorldMapContext>()
}

#[component]
pub fn Root(
    #[props(default)] initial_projection: MapProjection,
    #[props(default)] initial_camera: MapCamera,
    #[props(default = true)] show_country_on_hover: bool,
    #[props(default = true)] auto_rotate: bool,
    #[props(default)] pinned_callouts: ReadSignal<Vec<PinnedCountryCallout>>,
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
    let hovered_region = use_signal(|| None::<String>);
    let mut width_sig = use_signal(|| width);
    if (*width_sig.peek() - width).abs() > 1e-6 {
        width_sig.set(width);
    }
    let mut height_sig = use_signal(|| height);
    if (*height_sig.peek() - height).abs() > 1e-6 {
        height_sig.set(height);
    }

    use_context_provider(|| WorldMapContext {
        projection,
        camera,
        show_country_on_hover: hover_enabled,
        auto_rotate: rotate,
        pinned_callouts,
        hovered_region,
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

struct PlacedCallout {
    code: String,
    name: String,
    primary_metric: String,
    secondary_metric: Option<String>,
    color: String,
    px: f64,
    py: f64,
    bx: f64,
    by: f64,
    tx: f64,
    ty: f64,
    box_w: f64,
    box_h: f64,
}

fn layout_callouts(
    pinned: &[PinnedCountryCallout],
    proj: MapProjection,
    cam: MapCamera,
    w: f64,
    h: f64,
) -> Vec<PlacedCallout> {
    let box_w = (w * 0.16).clamp(112.0, 148.0).min((w - 16.0).max(40.0));
    let mut left_side = Vec::new();
    let mut right_side = Vec::new();

    for item in pinned {
        let p = project_point(item.lon, item.lat, proj, cam, w, h);
        if !p.visible {
            continue;
        }
        let box_h = if item.secondary_metric.is_some() {
            42.0
        } else {
            30.0
        };
        let prefer_right = p.x >= w * 0.5;
        let can_right = p.x + 42.0 + box_w <= w - 8.0;
        let can_left = p.x - 42.0 - box_w >= 8.0;
        let on_right = if prefer_right {
            can_right || !can_left
        } else {
            !can_left && can_right
        };
        let bx = if on_right {
            (p.x + 56.0).min((w - box_w - 8.0).max(8.0))
        } else {
            (p.x - 56.0).max(box_w + 8.0)
        };
        let tx = if on_right { bx } else { (bx - box_w).max(8.0) };
        let max_y = (h - box_h * 0.5 - 8.0).max(box_h * 0.5 + 8.0);
        let by = p.y.clamp(box_h * 0.5 + 8.0, max_y);
        let placed = PlacedCallout {
            code: item.code.clone(),
            name: item.name.clone(),
            primary_metric: item.primary_metric.clone(),
            secondary_metric: item.secondary_metric.clone(),
            color: item.color.clone().unwrap_or_else(|| "#818cf8".to_string()),
            px: p.x,
            py: p.y,
            bx,
            by,
            tx,
            ty: by - box_h * 0.5,
            box_w,
            box_h,
        };
        if on_right {
            right_side.push(placed);
        } else {
            left_side.push(placed);
        }
    }

    // Vertical relaxation pass per side so nearby countries (e.g. Pakistan & India) never overlap
    let relax = |side: &mut Vec<PlacedCallout>| {
        side.sort_by(|a, b| a.by.total_cmp(&b.by));
        let gap = 6.0;
        for i in 1..side.len() {
            let min_by = side[i - 1].by + (side[i - 1].box_h + side[i].box_h) * 0.5 + gap;
            if side[i].by < min_by {
                side[i].by = min_by;
            }
        }
        if let Some(last) = side.last() {
            let max_bottom = h - 8.0;
            let overflow = (last.by + last.box_h * 0.5) - max_bottom;
            if overflow > 0.0 {
                for item in side.iter_mut() {
                    item.by -= overflow;
                }
                let mut cur_min = 8.0_f64;
                for item in side.iter_mut() {
                    let floor = cur_min + item.box_h * 0.5;
                    if item.by < floor {
                        item.by = floor;
                    }
                    cur_min = item.by + item.box_h * 0.5 + gap;
                }
            }
        }
        for item in side.iter_mut() {
            item.ty = item.by - item.box_h * 0.5;
        }
    };

    relax(&mut left_side);
    relax(&mut right_side);
    left_side.extend(right_side);
    left_side
}

/// Renders the projected globe/flat map surface with continents, drag rotation,
/// keyboard navigation, and collision-free leader-line callout arrows.
#[component]
pub fn Canvas(#[props(default)] class: String) -> Element {
    let mut ctx = use_world_map();
    let proj = *ctx.projection.read();
    let cam = *ctx.camera.read();
    let pinned = ctx.pinned_callouts.read().clone();
    let w = *ctx.width.read();
    let h = *ctx.height.read();
    let zoom = if cam.zoom.is_finite() {
        cam.zoom.clamp(0.5, 12.0)
    } else {
        1.0
    };
    let r = (w.min(h) * 0.44) * zoom;
    let view_box = format!("0 0 {w} {h}");
    let mut drag_anchor = use_signal(|| None::<(f64, f64, f64, f64)>);
    let mut active_pin_idx = use_signal(|| None::<usize>);

    let placed_callouts = layout_callouts(&pinned, proj, cam, w, h);

    let on_key_down = move |evt: KeyboardEvent| {
        let list = ctx.pinned_callouts.read().clone();
        if list.is_empty() {
            return;
        }
        let cur = *active_pin_idx.read();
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
                if ctx.hovered_region.read().is_some() {
                    evt.prevent_default();
                    active_pin_idx.set(None);
                    ctx.hovered_region.set(None);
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
    };

    rsx! {
        div { "data-world-map-canvas-wrap": "", class: "{class}",
            svg {
                "data-world-map-canvas": "",
                tabindex: "0",
                role: "img",
                "aria-roledescription": "interactive world map",
                "aria-label": "Interactive geospatial world map. Drag to rotate or use arrow keys to inspect pinned countries.",
                view_box: "{view_box}",
                onkeydown: on_key_down,
                onpointerdown: move |evt| {
                    let pt = evt.client_coordinates();
                    let c = *ctx.camera.read();
                    drag_anchor.set(Some((pt.x, pt.y, c.lon, c.lat)));
                },
                onpointermove: move |evt| {
                    if let Some((sx, sy, start_lon, start_lat)) = *drag_anchor.read() {
                        let pt = evt.client_coordinates();
                        let dx = pt.x - sx;
                        let dy = pt.y - sy;
                        let mut c = *ctx.camera.read();
                        c.lon = (start_lon - dx * 0.35 + 180.0).rem_euclid(360.0) - 180.0;
                        c.lat = (start_lat + dy * 0.25).clamp(-75.0, 75.0);
                        ctx.camera.set(c);
                    }
                },
                onpointerup: move |_| drag_anchor.set(None),
                onpointercancel: move |_| drag_anchor.set(None),
                onpointerleave: move |_| {
                    drag_anchor.set(None);
                    ctx.hovered_region.set(None);
                },

                if proj == MapProjection::Globe {
                    circle {
                        cx: "{w * 0.5}",
                        cy: "{h * 0.5}",
                        r: "{r}",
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

                // Graticule parallels (equator & ±30°, ±60°)
                g { "data-world-map-graticule": "", "aria-hidden": "true",
                    for lat in [-60.0_f64, -30.0, 0.0, 30.0, 60.0] {
                        {
                            let ring: Vec<(f64, f64)> = (-180..=180).step_by(15).map(|lon| (lon as f64, lat)).collect();
                            let d = project_ring_path(&ring, proj, cam, w, h);
                            rsx! {
                                if !d.is_empty() {
                                    path {
                                        key: "grat-{lat}",
                                        d: "{d}",
                                        fill: "none",
                                        stroke: "var(--dx-map-border, #3f3f46)",
                                        stroke_width: "0.6",
                                        stroke_opacity: "0.38",
                                    }
                                }
                            }
                        }
                    }
                }

                // Built-in projected continents (zero external fetch required)
                g { "data-world-map-land": "",
                    for poly in continent_polygons() {
                        {
                            let d = project_ring_path(poly.points, proj, cam, w, h);
                            let region_name = poly.name;
                            if d.is_empty() {
                                rsx! {}
                            } else {
                                rsx! {
                                    path {
                                        key: "land-{region_name}",
                                        d: "{d}",
                                        fill: "var(--dx-map-land, #1e293b)",
                                        stroke: "var(--dx-map-land-stroke, #475569)",
                                        stroke_width: "0.9",
                                        onpointerenter: move |_| {
                                            ctx.hovered_region.set(Some(region_name.to_string()));
                                        },
                                    }
                                }
                            }
                        }
                    }
                }

                // Data-driven Pinned Country Callout Arrows (with collision avoidance)
                g { "data-world-map-callouts": "",
                    for item in placed_callouts.iter() {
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
        }
    }
}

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

    #[test]
    fn test_us_callout_clearance_on_flat_map() {
        let cam = resolve_initial_camera(MapProjection::Flat, MapCamera::default());
        let us = PinnedCountryCallout {
            name: "United States".into(),
            code: "US".into(),
            lon: -95.7129,
            lat: 37.0902,
            primary_metric: "$1.24M · 38.6k orders".into(),
            secondary_metric: Some("+11.7% MoM".into()),
            color: Some("#38bdf8".into()),
        };
        let placed = layout_callouts(&[us], MapProjection::Flat, cam, 880.0, 410.0);
        assert_eq!(placed.len(), 1);
        let c = &placed[0];
        assert!(c.tx >= 8.0);
        assert!(c.tx + c.box_w <= c.px - 40.0 || c.tx >= c.px + 40.0);
    }
}
