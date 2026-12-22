//! Headless composable `world_map::*` primitives (`Root`, `Canvas`, `CountryCard`, `Controls`,
//! `Legend`, `Tooltip`) powered by the 177-country Natural Earth 1:110m dataset:
//! - `Memo<Rc<ProjectedWorldScene>>` so hovering countries never re-projects any geometry
//! - Isolated `WorldMapSelectionOverlay` with pin-style selection callout on clicked countries
//! - Floating cursor-following hover `world_map::Tooltip` (`TooltipMode::Cursor | Inline | Off`)
//! - Apple Maps–inspired colorful palettes (`MapTheme::AppleDark`, `AppleLight`, `Political`, `Atlas`, `Monochrome`)
//! - Click-anywhere support: country clicks resolve full static [`CountryInfo`] (flag, ISO-2/3,
//!   capital, continent/subregion, currency, dial code, UTC offset, area km², coordinates +
//!   extensible `custom_metadata`); ocean clicks unproject `(lon, lat)` + nearest country
//! - Respects `prefers-reduced-motion: reduce` on 3D Globe auto-rotation.

use std::collections::HashMap;
use std::rc::Rc;

use adoreka_charts_core::world_map::{
    Continent, CountryInfo, MapCamera, MapProjection, MapRoute, MapTheme, PinnedCountryCallout,
    ProjectedWorldScene, build_world_map_scene, iso2_to_flag, nearest_country, project_point,
    resolve_country_info, unproject_point,
};
use adoreka_charts_core::{TooltipMode, format_number};
use dioxus::prelude::*;

/// Event payload emitted when a user clicks any of the 177 countries on `world_map::Canvas`.
#[derive(Debug, Clone, PartialEq)]
pub struct CountryClickEvent {
    pub info: CountryInfo,
    pub client_x: f64,
    pub client_y: f64,
}

/// Event payload emitted when a user clicks anywhere on the map surface (land or ocean).
#[derive(Debug, Clone, PartialEq)]
pub struct MapClickEvent {
    pub lon: f64,
    pub lat: f64,
    pub country: Option<CountryInfo>,
    pub nearest_country: Option<(String, f64)>,
}

/// Placement mode for the headless `world_map::CountryCard` inspector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InspectorPlacement {
    /// Floating card anchored top-right inside the map container.
    #[default]
    TopRight,
    /// Floating card anchored bottom-left inside the map container.
    BottomLeft,
    /// Inline block rendered in normal document flow wherever the user places it.
    Inline,
    /// Zero inline positioning styles — 100% controlled by consumer CSS.
    Unstyled,
}

impl InspectorPlacement {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TopRight => "top-right",
            Self::BottomLeft => "bottom-left",
            Self::Inline => "inline",
            Self::Unstyled => "unstyled",
        }
    }
}

/// Reactive state shared across `world_map::Root`, `Canvas`, `CountryCard`, `Controls`,
/// `Legend`, `Tooltip`, and custom user components via [`use_world_map`].
#[derive(Clone, Copy)]
pub struct WorldMapContext {
    /// Active map projection (`MapProjection::Globe` or `MapProjection::Flat`).
    pub projection: Signal<MapProjection>,
    /// Active visual color theme (`MapTheme::AppleDark`, `AppleLight`, `Political`, `Atlas`, `Monochrome`).
    pub theme: Signal<MapTheme>,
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
    /// Extensible user-defined key-value metadata keyed by Natural Earth country name.
    pub custom_metadata: ReadSignal<HashMap<String, Vec<(String, String)>>>,
    /// Great-circle SLERP routes rendered on the map.
    pub routes: ReadSignal<Vec<MapRoute>>,
    /// Currently selected Natural Earth country name.
    pub selected_country: Signal<Option<String>>,
    /// Last clicked map coordinate & nearest country (works on ocean clicks too).
    pub last_map_click: Signal<Option<MapClickEvent>>,
    /// Currently hovered or keyboard-selected country/region summary.
    pub hovered_region: Signal<Option<String>>,
    /// Viewport client coordinates `(x, y)` for cursor-following hover tooltips (`None` on keyboard focus).
    pub hover_client: Signal<Option<(f64, f64)>>,
    /// Optional callback fired when a user clicks a country polygon.
    pub on_country_click: Option<EventHandler<CountryClickEvent>>,
    /// Optional callback fired when a user clicks anywhere on the map (land or ocean).
    pub on_map_click: Option<EventHandler<MapClickEvent>>,
    /// Memoized, reference-counted projected world scene (`O(1)` clone on hot paths).
    pub scene: Memo<Rc<ProjectedWorldScene>>,
    /// Logical SVG viewport width.
    pub width: ReadSignal<f64>,
    /// Logical SVG viewport height.
    pub height: ReadSignal<f64>,
}

impl WorldMapContext {
    /// Resolves full static + extensible [`CountryInfo`] for any Natural Earth country name.
    pub fn country_info(&self, name: &str) -> Option<CountryInfo> {
        let metric = self.country_values.read().get(name).copied();
        let custom = self
            .custom_metadata
            .read()
            .get(name)
            .cloned()
            .unwrap_or_default();
        resolve_country_info(name, metric, custom)
    }

    /// Returns the full [`CountryInfo`] for the currently selected country, if any.
    pub fn selected_info(&self) -> Option<CountryInfo> {
        let name = self.selected_country.read().clone()?;
        self.country_info(&name)
    }

    /// Programmatically selects a country by Natural Earth name.
    pub fn select_country(&mut self, name: impl Into<String>) {
        self.selected_country.set(Some(name.into()));
    }

    /// Clears the active country selection and last click point.
    pub fn clear_selection(&mut self) {
        self.selected_country.set(None);
        self.last_map_click.set(None);
    }

    /// Cycles through the built-in [`MapTheme`] presets (`AppleDark -> AppleLight -> Political -> Atlas -> Monochrome`).
    pub fn cycle_theme(&mut self) {
        let next = self.theme.peek().next();
        self.theme.set(next);
    }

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

/// Headless composable Country Inspector card.
#[component]
pub fn CountryCard(
    #[props(default)] placement: InspectorPlacement,
    #[props(default = true)] show_flag: bool,
    #[props(default = true)] show_iso: bool,
    #[props(default = true)] show_capital: bool,
    #[props(default = true)] show_region: bool,
    #[props(default = true)] show_currency: bool,
    #[props(default = true)] show_dial_code: bool,
    #[props(default = true)] show_timezone: bool,
    #[props(default = true)] show_area: bool,
    #[props(default = true)] show_coordinates: bool,
    #[props(default = true)] show_metric: bool,
    #[props(default = true)] show_custom_fields: bool,
    #[props(default)] class: String,
    #[props(default)] children: Option<Element>,
) -> Element {
    let mut ctx = use_world_map();
    let selected = ctx.selected_info();
    let last_click = ctx.last_map_click.read().clone();

    if selected.is_none() && last_click.is_none() {
        return rsx! {};
    }

    let pos_style = match placement {
        InspectorPlacement::TopRight => "position:absolute;top:12px;right:12px;z-index:20;",
        InspectorPlacement::BottomLeft => "position:absolute;bottom:12px;left:12px;z-index:20;",
        InspectorPlacement::Inline | InspectorPlacement::Unstyled => "",
    };

    if let Some(custom_children) = children {
        return rsx! {
            aside {
                "data-world-map-card": "",
                "data-placement": placement.as_str(),
                style: "{pos_style}",
                class: "{class}",
                {custom_children}
            }
        };
    }

    rsx! {
        aside {
            "data-world-map-card": "",
            "data-placement": placement.as_str(),
            role: "region",
            "aria-label": "Selected location details",
            style: "{pos_style}",
            class: "{class}",
            if let Some(info) = selected {
                div { "data-card-header": "",
                    div { "data-card-title-group": "",
                        if show_flag {
                            span { "data-card-flag": "", "aria-hidden": "true", "{info.flag}" }
                        }
                        div {
                            strong { "data-card-name": "", "{info.name}" }
                            if show_iso && info.iso2 != "—" {
                                span { "data-card-iso": "", "{info.iso2} · {info.iso3}" }
                            }
                        }
                    }
                    button {
                        r#type: "button",
                        "data-card-close": "",
                        "aria-label": "Close country details",
                        onclick: move |_| ctx.clear_selection(),
                        "×"
                    }
                }
                dl { "data-card-facts": "",
                    if show_capital {
                        div { "data-card-row": "",
                            dt { "Capital" }
                            dd { "{info.capital}" }
                        }
                    }
                    if show_region {
                        div { "data-card-row": "",
                            dt { "Region" }
                            dd { "{info.continent.as_str()} · {info.subregion}" }
                        }
                    }
                    if show_currency {
                        div { "data-card-row": "",
                            dt { "Currency" }
                            dd { "{info.currency_code} ({info.currency_symbol})" }
                        }
                    }
                    if show_dial_code {
                        div { "data-card-row": "",
                            dt { "Dial Code" }
                            dd { "{info.dial_code}" }
                        }
                    }
                    if show_timezone {
                        div { "data-card-row": "",
                            dt { "Timezone" }
                            dd { "{info.utc_offset}" }
                        }
                    }
                    if let Some(area) = info.area_km2.filter(|_| show_area) {
                        div { "data-card-row": "",
                            dt { "Area" }
                            dd { "{format_number(area as f64)} km²" }
                        }
                    }
                    if show_coordinates {
                        div { "data-card-row": "",
                            dt { "Coords" }
                            dd { "{info.centroid_lat:.2}°, {info.centroid_lon:.2}°" }
                        }
                    }
                    if let Some(val) = info.metric_value.filter(|_| show_metric) {
                        div { "data-card-row": "",
                            dt { "Metric" }
                            dd { "{format_number(val)}" }
                        }
                    }
                    if show_custom_fields {
                        for (k, v) in info.custom_fields.iter() {
                            div { key: "cf-{k}", "data-card-row": "",
                                dt { "{k}" }
                                dd { "{v}" }
                            }
                        }
                    }
                }
            } else if let Some(click) = last_click {
                div { "data-card-header": "",
                    strong { "data-card-name": "", "🌊 Open Water" }
                    button {
                        r#type: "button",
                        "data-card-close": "",
                        "aria-label": "Close location details",
                        onclick: move |_| ctx.clear_selection(),
                        "×"
                    }
                }
                dl { "data-card-facts": "",
                    div { "data-card-row": "",
                        dt { "Coordinates" }
                        dd { "{click.lat:.2}°, {click.lon:.2}°" }
                    }
                    if let Some((near_name, near_km)) = click.nearest_country {
                        div { "data-card-row": "",
                            dt { "Nearest" }
                            dd { "{near_name} ({format_number(near_km)} km)" }
                        }
                    }
                }
            }
        }
    }
}

/// Headless composable map controls toolbar (`projection`, `theme`, `zoom`, `auto-rotate`, `reset`).
#[component]
pub fn Controls(
    #[props(default = true)] show_projection: bool,
    #[props(default = true)] show_theme: bool,
    #[props(default = true)] show_zoom: bool,
    #[props(default = true)] show_rotate: bool,
    #[props(default = true)] show_reset: bool,
    #[props(default)] class: String,
) -> Element {
    let mut ctx = use_world_map();
    let is_flat = *ctx.projection.read() == MapProjection::Flat;
    let active_theme = *ctx.theme.read();
    let is_rot = *ctx.auto_rotate.read();

    rsx! {
        div {
            "data-world-map-controls": "",
            role: "toolbar",
            "aria-label": "World map controls",
            class: "{class}",
            if show_projection {
                button {
                    r#type: "button",
                    "data-map-control": "projection",
                    "aria-pressed": if !is_flat { "true" } else { "false" },
                    onclick: move |_| {
                        if *ctx.projection.peek() == MapProjection::Globe {
                            ctx.projection.set(MapProjection::Flat);
                            ctx.camera.set(resolve_initial_camera(
                                MapProjection::Flat,
                                MapCamera::default(),
                            ));
                        } else {
                            ctx.projection.set(MapProjection::Globe);
                            ctx.camera.set(resolve_initial_camera(
                                MapProjection::Globe,
                                MapCamera::default(),
                            ));
                        }
                    },
                    if is_flat { "3D Globe" } else { "Flat Map" }
                }
            }
            if show_theme {
                button {
                    r#type: "button",
                    "data-map-control": "theme",
                    onclick: move |_| ctx.cycle_theme(),
                    "Theme: {active_theme.label()}"
                }
            }
            if show_rotate {
                button {
                    r#type: "button",
                    "data-map-control": "auto-rotate",
                    "aria-pressed": if is_rot { "true" } else { "false" },
                    onclick: move |_| {
                        let next = !*ctx.auto_rotate.peek();
                        if next && *ctx.projection.peek() == MapProjection::Flat {
                            ctx.projection.set(MapProjection::Globe);
                            ctx.camera.set(resolve_initial_camera(
                                MapProjection::Globe,
                                MapCamera::default(),
                            ));
                        }
                        ctx.auto_rotate.set(next);
                    },
                    "Auto-rotate"
                }
            }
            if show_zoom {
                button {
                    r#type: "button",
                    "data-map-control": "zoom-in",
                    "aria-label": "Zoom in",
                    onclick: move |_| ctx.zoom_by(1.22),
                    "+"
                }
                button {
                    r#type: "button",
                    "data-map-control": "zoom-out",
                    "aria-label": "Zoom out",
                    onclick: move |_| ctx.zoom_by(0.82),
                    "−"
                }
            }
            if show_reset {
                button {
                    r#type: "button",
                    "data-map-control": "reset",
                    onclick: move |_| {
                        ctx.auto_rotate.set(false);
                        ctx.reset_view();
                    },
                    "Reset"
                }
            }
        }
    }
}

/// Headless legend displaying active continent theme swatches.
#[component]
pub fn Legend(#[props(default)] class: String) -> Element {
    let ctx = use_world_map();
    let theme = *ctx.theme.read();
    let continents = [
        Continent::NorthAmerica,
        Continent::SouthAmerica,
        Continent::Europe,
        Continent::Africa,
        Continent::Asia,
        Continent::Oceania,
    ];

    rsx! {
        div {
            "data-world-map-legend": "",
            role: "group",
            "aria-label": "Map theme legend",
            class: "{class}",
            for (idx, cont) in continents.iter().enumerate() {
                span { key: "leg-{cont.slug()}", "data-map-legend-item": "{cont.slug()}",
                    span {
                        "data-map-legend-swatch": "",
                        "aria-hidden": "true",
                        style: "background:{theme.country_fill(*cont, idx)};"
                    }
                    "{cont.as_str()}"
                }
            }
        }
    }
}

/// Accessible `role="status"` live-region tooltip displaying the hovered or focused country/route.
/// Defaults to `TooltipMode::Cursor` (floats smoothly next to the pointer, falling back to inline
/// display when triggered via keyboard navigation).
#[component]
pub fn Tooltip(#[props(default)] mode: TooltipMode, #[props(default)] class: String) -> Element {
    let ctx = use_world_map();
    if mode == TooltipMode::Off {
        return rsx! {};
    }
    let enabled = *ctx.show_country_on_hover.read();
    let hovered = if enabled {
        ctx.hovered_region.read().clone()
    } else {
        None
    };
    let cursor = *ctx.hover_client.read();

    let is_active = hovered.is_some();
    let style = if !is_active {
        "position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;"
            .to_string()
    } else if mode == TooltipMode::Cursor
        && let Some((cx, cy)) = cursor
    {
        format!(
            "position:fixed;left:clamp(10px, {:.0}px, calc(100vw - 240px));top:clamp(12px, {:.0}px, calc(100vh - 64px));pointer-events:none;z-index:40;",
            cx + 14.0,
            cy - 34.0
        )
    } else {
        String::new()
    };

    rsx! {
        div {
            role: "status",
            "aria-live": "polite",
            "aria-atomic": "true",
            class: "{class}",
            "data-world-map-tooltip": "",
            "data-mode": mode.as_str(),
            "data-active": if is_active { "true" } else { "false" },
            style: "{style}",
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
