//! Reactive `WorldMapContext`, structured `HoveredMapTarget`, click event payloads,
//! `InspectorPlacement`, camera helpers, and `use_world_map()` hook.

use std::collections::HashMap;
use std::rc::Rc;

use adoreka_charts_core::world_map::{
    CountryInfo, MapCamera, MapProjection, MapRoute, MapTheme, PinnedCountryCallout,
    ProjectedWorldScene, resolve_country_info,
};
use dioxus::prelude::*;

/// Structured target describing what the user is currently hovering or focusing on the map.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum HoveredMapTarget {
    /// A Natural Earth country polygon.
    Country {
        name: String,
        iso2: String,
        value: Option<f64>,
    },
    /// A great-circle SLERP route.
    Route {
        id: String,
        label: String,
        distance_km: f64,
    },
    /// A pinned country callout marker.
    Callout {
        name: String,
        code: String,
        primary_metric: String,
    },
}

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
    /// Deterministic instance ID used to scope SVG `<defs>` gradient IDs and ARIA links.
    pub surface_id: ReadSignal<String>,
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
    /// Whether plain mouse-wheel scrolling zooms the map (when `false`, requires Ctrl/Cmd + wheel).
    pub wheel_zoom: ReadSignal<bool>,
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
    /// Structured hovered or keyboard-focused map target.
    pub hovered_target: Signal<Option<HoveredMapTarget>>,
    /// Currently hovered or keyboard-selected country/region summary.
    pub hovered_region: Signal<Option<String>>,
    /// Viewport client coordinates `(x, y)` for cursor-following hover tooltips (`None` on keyboard focus).
    pub hover_client: Signal<Option<(f64, f64)>>,
    /// Optional callback fired when hover target changes.
    pub on_hover: Option<EventHandler<Option<HoveredMapTarget>>>,
    /// Optional callback fired when camera changes via user interaction or controls.
    pub on_camera_change: Option<EventHandler<MapCamera>>,
    /// Optional callback fired when projection toggles.
    pub on_projection_change: Option<EventHandler<MapProjection>>,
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
    /// Updates `camera` and notifies `on_camera_change`.
    pub fn set_camera(&mut self, cam: MapCamera) {
        self.camera.set(cam);
        if let Some(cb) = self.on_camera_change {
            cb.call(cam);
        }
    }

    /// Updates `projection` (with default camera framing) and notifies `on_projection_change`.
    pub fn set_projection(&mut self, proj: MapProjection) {
        self.projection.set(proj);
        let cam = resolve_initial_camera(proj, MapCamera::default());
        self.set_camera(cam);
        if let Some(cb) = self.on_projection_change {
            cb.call(proj);
        }
    }

    /// Updates both formatted `hovered_region` and structured `hovered_target`, notifying `on_hover`.
    pub fn set_hovered(
        &mut self,
        target: Option<HoveredMapTarget>,
        label: Option<String>,
        client: Option<(f64, f64)>,
    ) {
        let target_changed = *self.hovered_target.peek() != target;
        if target_changed {
            self.hovered_target.set(target.clone());
            self.hovered_region.set(label);
            if let Some(cb) = self.on_hover {
                cb.call(target);
            }
        }
        if *self.hover_client.peek() != client {
            self.hover_client.set(client);
        }
    }

    /// Clears hover state when active.
    pub fn clear_hover(&mut self) {
        if self.hovered_target.peek().is_some()
            || self.hovered_region.peek().is_some()
            || self.hover_client.peek().is_some()
        {
            self.set_hovered(None, None, None);
        }
    }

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

    /// Cycles through the built-in [`MapTheme`] presets.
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
        self.set_camera(cam);
    }

    /// Adjusts camera zoom by a multiplicative factor, clamped safely to `[0.6, 5.0]`.
    pub fn zoom_by(&mut self, factor: f64) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let mut cam = *self.camera.peek();
        let cur = if cam.zoom.is_finite() { cam.zoom } else { 1.0 };
        cam.zoom = (cur * factor).clamp(0.6, 5.0);
        self.set_camera(cam);
    }

    /// Resets the camera to the default framing for the active projection.
    pub fn reset_view(&mut self) {
        let proj = *self.projection.peek();
        self.set_camera(resolve_initial_camera(proj, MapCamera::default()));
    }
}

/// Escape-hatch hook to read or control the nearest ancestor `world_map::Root`.
pub fn use_world_map() -> WorldMapContext {
    use_context::<WorldMapContext>()
}

pub(crate) fn resolve_initial_camera(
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
