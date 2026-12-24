//! Compiled [`ProjectedWorldScene`] builder, choropleth normalization, route projection,
//! and collision-avoiding callout layout.

use std::collections::HashMap;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::world_map::COUNTRIES;
use crate::world_map::geodesy::{
    MapRoute, RouteMode, compass_direction, distance_km, estimated_transit_hours, great_circle_arc,
    initial_bearing_deg,
};
use crate::world_map::meta::{
    Continent, country_geom_index, country_meta_by_geom_index, infer_continent,
};
use crate::world_map::projection::{
    MapCamera, MapProjection, ProjectedPoint, ProjectionFrame, RingScratch, project_point,
};

/// Choropleth color normalization scale mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ChoroplethScale {
    /// Linear ratio against the maximum positive country value (default).
    #[default]
    Linear,
    /// Logarithmic scaling (`ln`) for heavily skewed distributions (guards `<= 0.0`, `NaN`, `inf`).
    Log,
    /// Rank/quantile scaling mapping countries evenly across percentile bands (handles ties cleanly).
    Quantile,
}

impl ChoroplethScale {
    /// Stable kebab-case identifier for `data-*` attributes.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Log => "log",
            Self::Quantile => "quantile",
        }
    }

    /// Human-readable display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Log => "Log",
            Self::Quantile => "Quantile",
        }
    }
}

/// Optional status classification for [`MapMarker`] bubbles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum MarkerStatus {
    /// Generic neutral marker (default).
    #[default]
    Normal,
    /// Operational / healthy status indicator.
    Healthy,
    /// Warning / degraded status indicator.
    Degraded,
    /// Critical / outage status indicator.
    Outage,
}

impl MarkerStatus {
    /// Stable kebab-case status attribute value.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Healthy => "healthy",
            Self::Degraded => "degraded",
            Self::Outage => "outage",
        }
    }

    /// Human-readable label for tooltips and accessibility tables.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Healthy => "Healthy",
            Self::Degraded => "Degraded",
            Self::Outage => "Outage",
        }
    }

    /// Default semantic fill color when a marker omits an explicit `color`.
    pub const fn default_color(self) -> &'static str {
        match self {
            Self::Normal => "#6366f1",
            Self::Healthy => "#22c55e",
            Self::Degraded => "#f59e0b",
            Self::Outage => "#ef4444",
        }
    }
}

/// Arbitrary geographic point marker / proportional bubble rendered on the map.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MapMarker {
    pub id: String,
    pub label: String,
    pub lon: f64,
    pub lat: f64,
    /// Optional numeric metric used to scale marker bubble radius proportionally.
    #[cfg_attr(feature = "serde", serde(default))]
    pub value: Option<f64>,
    /// Optional explicit CSS fill color overriding status/default color.
    #[cfg_attr(feature = "serde", serde(default))]
    pub color: Option<String>,
    /// Optional semantic status indicator.
    #[cfg_attr(feature = "serde", serde(default))]
    pub status: Option<MarkerStatus>,
    /// Enables a subtle pulsing ring animation (respects `prefers-reduced-motion`).
    #[cfg_attr(feature = "serde", serde(default))]
    pub pulse: bool,
}

impl MapMarker {
    /// Creates a new geographic marker at `(lon, lat)` in WGS84 degrees.
    pub fn new(id: impl Into<String>, label: impl Into<String>, lon: f64, lat: f64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            lon,
            lat,
            value: None,
            color: None,
            status: None,
            pulse: false,
        }
    }

    /// Attaches a positive metric value for proportional radius scaling.
    #[must_use]
    pub const fn with_value(mut self, value: f64) -> Self {
        self.value = Some(value);
        self
    }

    /// Sets an explicit CSS color for this marker.
    #[must_use]
    pub fn with_color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Sets an optional semantic [`MarkerStatus`].
    #[must_use]
    pub const fn with_status(mut self, status: MarkerStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// Enables or disables the pulsing ring indicator.
    #[must_use]
    pub const fn with_pulse(mut self, pulse: bool) -> Self {
        self.pulse = pulse;
        self
    }
}

/// Zoom thresholds and cap controlling progressive on-map country labels.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct CountryLabelConfig {
    /// Minimum zoom level at which major countries (`area_km2 >= 1_200_000`) appear.
    pub major_min_zoom: f64,
    /// Minimum zoom level at which medium countries (`area_km2 >= 250_000`) appear.
    pub medium_min_zoom: f64,
    /// Minimum zoom level at which smaller countries appear.
    pub small_min_zoom: f64,
    /// Maximum number of non-overlapping country labels rendered simultaneously.
    pub max_labels: usize,
}

impl Default for CountryLabelConfig {
    fn default() -> Self {
        Self {
            major_min_zoom: 0.9,
            medium_min_zoom: 1.6,
            small_min_zoom: 2.6,
            max_labels: 48,
        }
    }
}

impl CountryLabelConfig {
    /// Returns a panic-safe copy with finite monotonic thresholds.
    #[must_use]
    pub fn sanitized(self) -> Self {
        let major = if self.major_min_zoom.is_finite() {
            self.major_min_zoom.clamp(0.5, 12.0)
        } else {
            0.9
        };
        let medium = if self.medium_min_zoom.is_finite() {
            self.medium_min_zoom.clamp(major, 12.0)
        } else {
            major.max(1.6)
        };
        let small = if self.small_min_zoom.is_finite() {
            self.small_min_zoom.clamp(medium, 12.0)
        } else {
            medium.max(2.6)
        };
        Self {
            major_min_zoom: major,
            medium_min_zoom: medium,
            small_min_zoom: small,
            max_labels: self.max_labels.min(177),
        }
    }
}

/// Configuration options controlling [`build_world_map_scene_with_config`] and [`build_world_map_scene_full`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct WorldMapConfig {
    /// Minimum clamped scene width in SVG user units.
    pub min_width: f64,
    /// Minimum clamped scene height in SVG user units.
    pub min_height: f64,
    /// Maximum clamped scene width/height in SVG user units.
    pub max_dimension: f64,
    /// Fallback width when the caller provides a non-finite value.
    pub fallback_width: f64,
    /// Fallback height when the caller provides a non-finite value.
    pub fallback_height: f64,
    /// Number of spherical interpolation segments per great-circle route.
    pub route_steps: usize,
    /// Normalization scale used for choropleth country intensities.
    #[cfg_attr(feature = "serde", serde(default))]
    pub choropleth_scale: ChoroplethScale,
    /// Whether zoom-aware progressive country labels are laid out into the scene.
    #[cfg_attr(feature = "serde", serde(default))]
    pub show_country_labels: bool,
    /// Zoom gating and collision cap for progressive country labels.
    #[cfg_attr(feature = "serde", serde(default))]
    pub country_label_config: CountryLabelConfig,
}

impl Default for WorldMapConfig {
    fn default() -> Self {
        Self {
            min_width: 60.0,
            min_height: 60.0,
            max_dimension: 16_384.0,
            fallback_width: 880.0,
            fallback_height: 410.0,
            route_steps: 36,
            choropleth_scale: ChoroplethScale::Linear,
            show_country_labels: false,
            country_label_config: CountryLabelConfig::default(),
        }
    }
}

impl WorldMapConfig {
    /// Sets the minimum clamped viewport dimensions.
    #[must_use]
    pub const fn with_min_size(mut self, min_width: f64, min_height: f64) -> Self {
        self.min_width = min_width;
        self.min_height = min_height;
        self
    }

    /// Sets the maximum clamped viewport dimension.
    #[must_use]
    pub const fn with_max_dimension(mut self, max_dimension: f64) -> Self {
        self.max_dimension = max_dimension;
        self
    }

    /// Sets fallback viewport dimensions used when callers pass non-finite values.
    #[must_use]
    pub const fn with_fallback_size(mut self, width: f64, height: f64) -> Self {
        self.fallback_width = width;
        self.fallback_height = height;
        self
    }

    /// Sets the number of spherical interpolation segments per great-circle route.
    #[must_use]
    pub const fn with_route_steps(mut self, steps: usize) -> Self {
        self.route_steps = steps;
        self
    }

    /// Sets the choropleth normalization scale (`Linear`, `Log`, or `Quantile`).
    #[must_use]
    pub const fn with_choropleth_scale(mut self, scale: ChoroplethScale) -> Self {
        self.choropleth_scale = scale;
        self
    }

    /// Enables or disables zoom-aware progressive country labels.
    #[must_use]
    pub const fn with_country_labels(mut self, show: bool) -> Self {
        self.show_country_labels = show;
        self
    }

    /// Sets zoom gating and collision caps for progressive country labels.
    #[must_use]
    pub const fn with_country_label_config(mut self, config: CountryLabelConfig) -> Self {
        self.country_label_config = config;
        self
    }

    /// Returns a panic-safe copy with finite positive bounds, `max_dimension >= min_*`,
    /// clamped fallbacks, and `route_steps >= 1`.
    #[must_use]
    pub fn sanitized(self) -> Self {
        let min_w = if self.min_width.is_finite() && self.min_width > 0.0 {
            self.min_width
        } else {
            60.0
        };
        let min_h = if self.min_height.is_finite() && self.min_height > 0.0 {
            self.min_height
        } else {
            60.0
        };
        let req_max = if self.max_dimension.is_finite() && self.max_dimension > 0.0 {
            self.max_dimension
        } else {
            16_384.0
        };
        let max_dim = req_max.max(min_w).max(min_h);
        let fb_w = if self.fallback_width.is_finite() {
            self.fallback_width.clamp(min_w, max_dim)
        } else {
            880.0_f64.clamp(min_w, max_dim)
        };
        let fb_h = if self.fallback_height.is_finite() {
            self.fallback_height.clamp(min_h, max_dim)
        } else {
            410.0_f64.clamp(min_h, max_dim)
        };
        Self {
            min_width: min_w,
            min_height: min_h,
            max_dimension: max_dim,
            fallback_width: fb_w,
            fallback_height: fb_h,
            route_steps: self.route_steps.max(1),
            choropleth_scale: self.choropleth_scale,
            show_country_labels: self.show_country_labels,
            country_label_config: self.country_label_config.sanitized(),
        }
    }
}

/// Data-driven country callout pinned by user search/filter (e.g. Malaysia, Pakistan, India, US).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PinnedCountryCallout {
    pub name: String,
    pub code: String,
    pub lon: f64,
    pub lat: f64,
    pub primary_metric: String,
    pub secondary_metric: Option<String>,
    pub color: Option<String>,
}

/// Compiled SVG path, static region/ISO tags, and choropleth metadata for one Natural Earth country.
///
/// Only derives `Serialize` (not `Deserialize`) under the `serde` feature because `name` and
/// `iso2` borrow static slices.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct ProjectedCountry {
    pub index: usize,
    pub name: &'static str,
    pub iso2: &'static str,
    pub continent: Continent,
    pub d: String,
    pub centroid_x: f64,
    pub centroid_y: f64,
    pub centroid_visible: bool,
    pub value: Option<f64>,
    /// Normalized choropleth intensity in `[0.0, 1.0]` when `value.is_some()`.
    pub intensity: f64,
}

/// Compiled great-circle SVG arc and geodesic metrics for one [`MapRoute`].
///
/// Only derives `Serialize` (not `Deserialize`) under the `serde` feature because `compass`
/// borrows a static string slice.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct ProjectedRoute {
    pub id: String,
    pub label: String,
    pub d: String,
    pub start: ProjectedPoint,
    pub end: ProjectedPoint,
    pub color: String,
    pub mode: RouteMode,
    pub distance_km: f64,
    pub bearing_deg: f64,
    pub compass: &'static str,
    pub transit_hours: f64,
    /// Optional raw positive weight supplied on the source [`MapRoute`].
    pub weight: Option<f64>,
    /// Computed SVG stroke width clamped to `[1.2, 5.0]` (defaults to `1.8` when unweighted).
    pub stroke_width: f64,
    /// Whether directional arc dash animation is enabled.
    pub animated: bool,
}

/// Projected 2D marker bubble ready for delegated `<svg>` rendering and hit-testing.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ProjectedMarker {
    pub id: String,
    pub label: String,
    pub lon: f64,
    pub lat: f64,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub value: Option<f64>,
    pub color: String,
    pub status: Option<MarkerStatus>,
    pub pulse: bool,
}

/// Collision-resolved, zoom-gated country label placed directly on the map canvas.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct PlacedCountryLabel {
    pub name: &'static str,
    pub display_name: &'static str,
    pub iso2: &'static str,
    pub x: f64,
    pub y: f64,
    pub tier: u8,
}

/// Collision-resolved leader-line callout geometry.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PlacedCallout {
    pub code: String,
    pub name: String,
    pub primary_metric: String,
    pub secondary_metric: Option<String>,
    pub color: String,
    pub px: f64,
    pub py: f64,
    pub bx: f64,
    pub by: f64,
    pub tx: f64,
    pub ty: f64,
    pub box_w: f64,
    pub box_h: f64,
}

/// Complete compiled WorldMap scene cached in `Memo<Rc<ProjectedWorldScene>>` so pointer
/// hovering never re-projects any of the 177 Natural Earth countries.
///
/// Only derives `Serialize` (not `Deserialize`) under the `serde` feature because contained
/// [`ProjectedCountry`] and [`ProjectedRoute`] items borrow static string slices.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct ProjectedWorldScene {
    pub width: f64,
    pub height: f64,
    pub projection: MapProjection,
    pub globe_radius: f64,
    pub graticule: Vec<String>,
    pub countries: Vec<ProjectedCountry>,
    pub routes: Vec<ProjectedRoute>,
    pub markers: Vec<ProjectedMarker>,
    pub callouts: Vec<PlacedCallout>,
    pub country_labels: Vec<PlacedCountryLabel>,
    pub choropleth_scale: ChoroplethScale,
    /// Representative scale band stops (up to 5 sorted values) for legend rendering.
    pub choropleth_breaks: Vec<f64>,
}

/// Computes collision-avoiding leader-line callout placement for pinned countries.
pub fn layout_callouts(
    pinned: &[PinnedCountryCallout],
    proj: MapProjection,
    cam: MapCamera,
    w: f64,
    h: f64,
) -> Vec<PlacedCallout> {
    if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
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

/// Compiles the full 177-country Natural Earth scene, graticule, SLERP routes, choropleth
/// intensities, and collision-free callouts into a single cacheable [`ProjectedWorldScene`].
#[must_use]
pub fn build_world_map_scene(
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
    country_values: &HashMap<String, f64>,
    routes: &[MapRoute],
    pinned_callouts: &[PinnedCountryCallout],
) -> ProjectedWorldScene {
    build_world_map_scene_with_config(
        projection,
        cam,
        width,
        height,
        country_values,
        routes,
        pinned_callouts,
        WorldMapConfig::default(),
    )
}

/// Compact display name for on-map country labels so long official titles stay readable.
fn short_country_label(name: &'static str) -> &'static str {
    match name {
        "United States of America" => "United States",
        "United Kingdom" => "UK",
        "United Arab Emirates" => "UAE",
        "Dem. Rep. Congo" => "DR Congo",
        "Central African Republic" => "CAR",
        "Bosnia and Herzegovina" => "Bosnia",
        "Dominican Republic" => "Dominican Rep.",
        "Papua New Guinea" => "Papua NG",
        "South Africa" => "South Africa",
        "Saudi Arabia" => "Saudi Arabia",
        "New Zealand" => "New Zealand",
        _ => name,
    }
}

/// Computes normalized choropleth intensities in `[0.0, 1.0]` and up to 5 representative legend
/// break values for [`ChoroplethScale::Linear`], [`ChoroplethScale::Log`], or [`ChoroplethScale::Quantile`].
fn compute_choropleth_scale(
    country_val_by_idx: &[Option<f64>],
    scale: ChoroplethScale,
) -> (Vec<f64>, Vec<f64>) {
    let mut intensities = vec![0.0_f64; country_val_by_idx.len()];
    let mut pos_vals: Vec<f64> = country_val_by_idx
        .iter()
        .copied()
        .flatten()
        .filter(|&v| v.is_finite() && v > 0.0)
        .collect();
    if pos_vals.is_empty() {
        return (intensities, Vec::new());
    }
    pos_vals.sort_by(f64::total_cmp);
    let min_pos = pos_vals[0];
    let max_pos = pos_vals[pos_vals.len() - 1];

    match scale {
        ChoroplethScale::Linear => {
            if max_pos > 1e-9 {
                for (slot, val_opt) in intensities.iter_mut().zip(country_val_by_idx.iter()) {
                    if let Some(v) = val_opt.filter(|v| v.is_finite() && *v > 0.0) {
                        *slot = (v / max_pos).clamp(0.12, 1.0);
                    }
                }
            }
            let breaks = if (max_pos - min_pos).abs() <= 1e-9 {
                vec![max_pos]
            } else {
                (0..5)
                    .map(|i| min_pos + (max_pos - min_pos) * (i as f64 / 4.0))
                    .collect()
            };
            (intensities, breaks)
        }
        ChoroplethScale::Log => {
            let uniform = (max_pos - min_pos).abs() <= 1e-12;
            let lo = min_pos.ln();
            let hi = max_pos.ln();
            let span = hi - lo;
            for (slot, val_opt) in intensities.iter_mut().zip(country_val_by_idx.iter()) {
                if let Some(v) = val_opt.filter(|v| v.is_finite() && *v > 0.0) {
                    if uniform || !span.is_finite() || span.abs() <= 1e-12 {
                        *slot = 1.0;
                    } else {
                        let t = ((v.ln() - lo) / span).clamp(0.0, 1.0);
                        *slot = 0.12 + t * 0.88;
                    }
                }
            }
            let breaks = if uniform {
                vec![max_pos]
            } else {
                let ratio = max_pos / min_pos;
                (0..5)
                    .map(|i| min_pos * ratio.powf(i as f64 / 4.0))
                    .collect()
            };
            (intensities, breaks)
        }
        ChoroplethScale::Quantile => {
            let n = pos_vals.len();
            let uniform = (max_pos - min_pos).abs() <= 1e-12;
            for (slot, val_opt) in intensities.iter_mut().zip(country_val_by_idx.iter()) {
                if let Some(v) = val_opt.filter(|v| v.is_finite() && *v > 0.0) {
                    if uniform || n <= 1 {
                        *slot = 1.0;
                    } else {
                        let first = pos_vals.partition_point(|&x| x < v);
                        let after = pos_vals.partition_point(|&x| x <= v);
                        let avg_rank = (first + after.saturating_sub(1)) as f64 * 0.5;
                        let t = (avg_rank / (n - 1) as f64).clamp(0.0, 1.0);
                        *slot = 0.12 + t * 0.88;
                    }
                }
            }
            let breaks = if uniform {
                vec![max_pos]
            } else {
                (0..5)
                    .map(|i| {
                        let idx = ((n - 1) * i) / 4;
                        pos_vals[idx]
                    })
                    .collect()
            };
            (intensities, breaks)
        }
    }
}

/// Projects and lays out zoom-aware, collision-free country labels for visible countries.
fn layout_country_labels(
    countries: &[ProjectedCountry],
    callouts: &[PlacedCallout],
    frame: &ProjectionFrame,
    config: CountryLabelConfig,
) -> Vec<PlacedCountryLabel> {
    if config.max_labels == 0 || !frame.valid {
        return Vec::new();
    }
    let zoom = frame.zoom;
    let w = frame.width;
    let h = frame.height;
    let limb_r2 = (frame.r * 0.90).powi(2);

    // Gather eligible candidates with area priority so major countries win collisions.
    let mut candidates: Vec<(&ProjectedCountry, u32, u8)> = Vec::new();
    for c in countries {
        if !c.centroid_visible {
            continue;
        }
        if c.centroid_x < 18.0
            || c.centroid_x > w - 18.0
            || c.centroid_y < 14.0
            || c.centroid_y > h - 14.0
        {
            continue;
        }
        if frame.projection == MapProjection::Globe {
            let dx = c.centroid_x - frame.cx;
            let dy = c.centroid_y - frame.cy;
            if dx * dx + dy * dy > limb_r2 {
                continue;
            }
        }
        let area = country_meta_by_geom_index(c.index)
            .map(|m| m.area_km2)
            .unwrap_or(0);
        let tier = if area >= 1_200_000 {
            1
        } else if area >= 250_000 {
            2
        } else {
            3
        };
        let min_zoom = match tier {
            1 => config.major_min_zoom,
            2 => config.medium_min_zoom,
            _ => config.small_min_zoom,
        };
        if zoom + 1e-6 < min_zoom {
            continue;
        }
        candidates.push((c, area, tier));
    }

    candidates.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.name.cmp(b.0.name)));

    // Seed occupied AABBs with pinned callout boxes so country labels never collide with them.
    let mut occupied: Vec<(f64, f64, f64, f64)> = callouts
        .iter()
        .map(|co| {
            (
                co.tx - 4.0,
                co.ty - 4.0,
                co.tx + co.box_w + 4.0,
                co.ty + co.box_h + 4.0,
            )
        })
        .collect();
    let mut placed = Vec::with_capacity(config.max_labels.min(candidates.len()));

    for (c, _, tier) in candidates {
        if placed.len() >= config.max_labels {
            break;
        }
        let display = short_country_label(c.name);
        let half_w = (display.chars().count() as f64 * 5.6 + 8.0) * 0.5;
        let half_h = 7.0;
        let x0 = c.centroid_x - half_w;
        let y0 = c.centroid_y - half_h;
        let x1 = c.centroid_x + half_w;
        let y1 = c.centroid_y + half_h;
        if x0 < 4.0 || x1 > w - 4.0 || y0 < 4.0 || y1 > h - 4.0 {
            continue;
        }
        let overlaps = occupied
            .iter()
            .any(|&(ox0, oy0, ox1, oy1)| x0 < ox1 && x1 > ox0 && y0 < oy1 && y1 > oy0);
        if overlaps {
            continue;
        }
        occupied.push((x0, y0, x1, y1));
        placed.push(PlacedCountryLabel {
            name: c.name,
            display_name: display,
            iso2: c.iso2,
            x: c.centroid_x,
            y: c.centroid_y,
            tier,
        });
    }

    placed
}

/// Compiles the full 177-country Natural Earth scene using explicit [`WorldMapConfig`] bounds.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn build_world_map_scene_with_config(
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
    country_values: &HashMap<String, f64>,
    routes: &[MapRoute],
    pinned_callouts: &[PinnedCountryCallout],
    config: WorldMapConfig,
) -> ProjectedWorldScene {
    build_world_map_scene_full(
        projection,
        cam,
        width,
        height,
        country_values,
        routes,
        &[],
        pinned_callouts,
        config,
    )
}

/// Compiles the full 177-country Natural Earth scene including proportional [`MapMarker`] bubbles,
/// choropleth scaling, weighted/animated SLERP routes, collision-free callouts, and optional
/// zoom-aware progressive country labels.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn build_world_map_scene_full(
    projection: MapProjection,
    cam: MapCamera,
    width: f64,
    height: f64,
    country_values: &HashMap<String, f64>,
    routes: &[MapRoute],
    markers: &[MapMarker],
    pinned_callouts: &[PinnedCountryCallout],
    config: WorldMapConfig,
) -> ProjectedWorldScene {
    let config = config.sanitized();
    let w = if width.is_finite() {
        width.clamp(config.min_width, config.max_dimension)
    } else {
        config.fallback_width
    };
    let h = if height.is_finite() {
        height.clamp(config.min_height, config.max_dimension)
    } else {
        config.fallback_height
    };
    let cam = MapCamera {
        lon: if cam.lon.is_finite() { cam.lon } else { 0.0 },
        lat: if cam.lat.is_finite() { cam.lat } else { 0.0 },
        zoom: if cam.zoom.is_finite() {
            cam.zoom.clamp(0.5, 12.0)
        } else {
            1.0
        },
    };
    let frame = ProjectionFrame::new(projection, cam, w, h);
    let globe_radius = frame.r;

    let mut graticule = Vec::with_capacity(10);
    let mut grat_pts = Vec::with_capacity(37);
    for lat in [-60.0_f64, -30.0, 0.0, 30.0, 60.0] {
        grat_pts.clear();
        for lon in (-180..=180).step_by(10) {
            grat_pts.push((lon as f64, lat));
        }
        let d = frame.project_polyline(&grat_pts);
        if !d.is_empty() {
            graticule.push(d);
        }
    }
    for lon in [-120.0_f64, -60.0, 0.0, 60.0, 120.0] {
        grat_pts.clear();
        for lat in (-80..=80).step_by(10) {
            grat_pts.push((lon, lat as f64));
        }
        let d = frame.project_polyline(&grat_pts);
        if !d.is_empty() {
            graticule.push(d);
        }
    }

    // Resolve `country_values` keys once via the O(1) case-insensitive alias index.
    // Exact Natural Earth geometry name matches take precedence over alias/case-folded keys.
    let mut country_val_by_idx: Vec<Option<f64>> = vec![None; COUNTRIES.len()];
    let mut exact_match: Vec<bool> = vec![false; COUNTRIES.len()];
    for (key, &val) in country_values {
        if !val.is_finite() {
            continue;
        }
        if let Some(idx) = country_geom_index(key) {
            let is_exact = COUNTRIES[idx].name == key.as_str();
            if is_exact || !exact_match[idx] {
                country_val_by_idx[idx] = Some(val);
                if is_exact {
                    exact_match[idx] = true;
                }
            }
        }
    }

    let (intensities, choropleth_breaks) =
        compute_choropleth_scale(&country_val_by_idx, config.choropleth_scale);

    let mut countries = Vec::with_capacity(COUNTRIES.len());
    let mut clip_scratch = RingScratch::with_capacity(256);
    for (index, country) in COUNTRIES.iter().enumerate() {
        // Defer heap allocation until the first visible ring segment is emitted (~85 back-facing
        // countries are culled in Globe mode without allocating a single byte).
        let mut d = String::new();
        for ring in country.rings {
            frame.append_ring(&mut d, ring, &mut clip_scratch);
        }
        if d.is_empty() {
            continue;
        }
        let c_pt = frame.project(country.centroid_lon, country.centroid_lat);
        let meta_opt = country_meta_by_geom_index(index);
        let iso2 = meta_opt.map(|m| m.iso2).unwrap_or("");
        let continent = meta_opt
            .map(|m| m.continent)
            .unwrap_or_else(|| infer_continent(country.centroid_lon, country.centroid_lat));
        let value = country_val_by_idx[index].filter(|v| v.is_finite());
        let intensity = intensities[index];
        countries.push(ProjectedCountry {
            index,
            name: country.name,
            iso2,
            continent,
            d,
            centroid_x: c_pt.x,
            centroid_y: c_pt.y,
            centroid_visible: c_pt.visible,
            value,
            intensity,
        });
    }

    let route_steps = config.route_steps.max(1);
    let max_route_weight = routes
        .iter()
        .filter_map(|r| r.weight)
        .filter(|&w| w.is_finite() && w > 0.0)
        .fold(0.0_f64, f64::max);

    let mut projected_routes = Vec::with_capacity(routes.len());
    for route in routes {
        if !route.from.is_valid() || !route.to.is_valid() {
            continue;
        }
        let arc = great_circle_arc(
            route.from.lon,
            route.from.lat,
            route.to.lon,
            route.to.lat,
            route_steps,
        );
        let d = frame.project_polyline(&arc);
        if d.is_empty() {
            continue;
        }
        let start = frame.project(route.from.lon, route.from.lat);
        let end = frame.project(route.to.lon, route.to.lat);
        let dist = distance_km(route.from.lon, route.from.lat, route.to.lon, route.to.lat);
        let bearing =
            initial_bearing_deg(route.from.lon, route.from.lat, route.to.lon, route.to.lat);
        let default_color = match route.mode {
            RouteMode::Sea => "#38bdf8",
            RouteMode::Air => "#818cf8",
            RouteMode::Express => "#f59e0b",
        };
        let clean_weight = route.weight.filter(|&wt| wt.is_finite() && wt > 0.0);
        let stroke_width = match clean_weight {
            Some(wt) if max_route_weight > 1e-9 => {
                (1.2 + (wt / max_route_weight).clamp(0.0, 1.0).sqrt() * 3.8).clamp(1.2, 5.0)
            }
            _ => 1.8,
        };
        projected_routes.push(ProjectedRoute {
            id: route.id.clone(),
            label: route
                .label
                .clone()
                .unwrap_or_else(|| format!("{} → {}", route.from.name, route.to.name)),
            d,
            start,
            end,
            color: route
                .color
                .clone()
                .unwrap_or_else(|| default_color.to_string()),
            mode: route.mode,
            distance_km: dist,
            bearing_deg: bearing,
            compass: compass_direction(bearing),
            transit_hours: estimated_transit_hours(dist, route.mode),
            weight: clean_weight,
            stroke_width,
            animated: route.animated,
        });
    }

    let max_marker_val = markers
        .iter()
        .filter_map(|m| m.value)
        .filter(|&v| v.is_finite() && v > 0.0)
        .fold(0.0_f64, f64::max);
    let mut projected_markers = Vec::with_capacity(markers.len());
    for marker in markers {
        if !marker.lon.is_finite()
            || !marker.lat.is_finite()
            || !(-180.0..=180.0).contains(&marker.lon)
            || !(-90.0..=90.0).contains(&marker.lat)
        {
            continue;
        }
        let p = frame.project(marker.lon, marker.lat);
        if !p.visible {
            continue;
        }
        let clean_val = marker.value.filter(|&v| v.is_finite() && v > 0.0);
        let radius = match clean_val {
            Some(v) if max_marker_val > 1e-9 => {
                (4.0 + (v / max_marker_val).clamp(0.0, 1.0).sqrt() * 10.0).clamp(4.0, 14.0)
            }
            _ => 5.5,
        };
        let color = marker.color.clone().unwrap_or_else(|| {
            marker
                .status
                .unwrap_or_default()
                .default_color()
                .to_string()
        });
        projected_markers.push(ProjectedMarker {
            id: marker.id.clone(),
            label: marker.label.clone(),
            lon: marker.lon,
            lat: marker.lat,
            x: p.x,
            y: p.y,
            radius,
            value: clean_val,
            color,
            status: marker.status,
            pulse: marker.pulse,
        });
    }

    let callouts = layout_callouts(pinned_callouts, projection, cam, w, h);
    let country_labels = if config.show_country_labels {
        layout_country_labels(&countries, &callouts, &frame, config.country_label_config)
    } else {
        Vec::new()
    };

    ProjectedWorldScene {
        width: w,
        height: h,
        projection,
        globe_radius,
        graticule,
        countries,
        routes: projected_routes,
        markers: projected_markers,
        callouts,
        country_labels,
        choropleth_scale: config.choropleth_scale,
        choropleth_breaks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_map::geodesy::{
        GeoLocation, distance_miles, distance_nautical_miles, nearest_country,
    };
    use crate::world_map::meta::{
        country_center, country_meta, country_names, port_presets, resolve_country_info,
    };
    use crate::world_map::projection::unproject_point;

    /// Parses each `M`/`L` vertex in an SVG path split by `Z` subpaths and asserts every
    /// subpath is explicitly closed with `Z` and has no horizontal jump exceeding `max_jump`.
    fn assert_closed_subpaths_no_jump(path: &str, max_jump: f64, label: &str) {
        assert!(!path.contains("NaN") && !path.contains("inf"), "{label}");
        assert!(path.contains('Z'), "{label}: missing closing Z");

        let mut cur_x: Option<f64> = None;
        let mut subpath_has_move = false;
        let tokens: Vec<&str> = path.split_whitespace().collect();
        let mut i = 0;
        while i < tokens.len() {
            let tok = tokens[i];
            if let Some(rest) = tok.strip_prefix('M') {
                let x: f64 = rest
                    .parse()
                    .unwrap_or_else(|_| panic!("{label}: bad M x '{tok}'"));
                cur_x = Some(x);
                subpath_has_move = true;
                i += 2; // skip y
            } else if let Some(rest) = tok.strip_prefix('L') {
                let x: f64 = rest
                    .parse()
                    .unwrap_or_else(|_| panic!("{label}: bad L x '{tok}'"));
                if let Some(prev) = cur_x {
                    assert!(
                        (x - prev).abs() <= max_jump,
                        "{label}: horizontal jump {} -> {} exceeds {max_jump}",
                        prev,
                        x
                    );
                }
                cur_x = Some(x);
                i += 2; // skip y
            } else if tok == "Z" {
                assert!(subpath_has_move, "{label}: Z without M");
                cur_x = None;
                subpath_has_move = false;
                i += 1;
            } else {
                i += 1;
            }
        }
        assert!(
            !subpath_has_move,
            "{label}: unclosed subpath missing trailing Z"
        );
    }

    #[test]
    fn project_and_unproject_round_trip() {
        let cam = MapCamera {
            lon: 68.0,
            lat: 20.0,
            zoom: 1.0,
        };
        for proj in [MapProjection::Flat, MapProjection::Globe] {
            let p = project_point(101.6869, 3.139, proj, cam, 880.0, 410.0);
            assert!(p.visible);
            let (lon, lat) = unproject_point(p.x, p.y, proj, cam, 880.0, 410.0).unwrap();
            assert!((lon - 101.6869).abs() < 1e-4, "{proj:?} lon={lon}");
            assert!((lat - 3.139).abs() < 1e-4, "{proj:?} lat={lat}");
        }
        assert!(unproject_point(2.0, 2.0, MapProjection::Globe, cam, 880.0, 410.0).is_none());
    }

    #[test]
    fn unproject_point_rejects_nan_and_inf_camera() {
        for bad_cam in [
            MapCamera {
                lon: f64::NAN,
                lat: 20.0,
                zoom: 1.0,
            },
            MapCamera {
                lon: 68.0,
                lat: f64::INFINITY,
                zoom: 1.0,
            },
            MapCamera {
                lon: 68.0,
                lat: 20.0,
                zoom: f64::NAN,
            },
            MapCamera {
                lon: 68.0,
                lat: 20.0,
                zoom: f64::INFINITY,
            },
        ] {
            for proj in [MapProjection::Flat, MapProjection::Globe] {
                assert!(unproject_point(440.0, 205.0, proj, bad_cam, 880.0, 410.0).is_none());
            }
        }
        let cam = MapCamera::default();
        assert!(
            unproject_point(440.0, 205.0, MapProjection::Flat, cam, f64::INFINITY, 410.0).is_none()
        );
        assert!(
            unproject_point(440.0, 205.0, MapProjection::Globe, cam, 880.0, f64::NAN).is_none()
        );
    }

    #[test]
    fn case_insensitive_alias_lookup_and_dataset_contract() {
        assert_eq!(COUNTRIES.len(), 177);
        assert!(country_center("Malaysia").is_some());
        assert!(country_center("Pakistan").is_some());
        assert!(country_center("India").is_some());
        assert!(country_center("United States of America").is_some());
        assert!(country_center("united states").is_some());
        assert_eq!(country_names().len(), 177);
        assert!(!port_presets().is_empty());

        let m = country_meta("united states").expect("case-insensitive alias");
        assert_eq!(m.iso2, "US");
        let info = resolve_country_info("United States", Some(10.0), Vec::new())
            .expect("resolve_country_info must accept alias");
        assert_eq!(info.iso2, "US");
        assert_eq!(info.name, "United States of America");
    }

    #[test]
    fn nearest_country_matches_interior_points_of_large_countries() {
        let (us, us_km) = nearest_country(-98.5, 39.8).expect("US interior");
        assert_eq!(us, "United States of America");
        assert_eq!(us_km, 0.0);

        let (au, au_km) = nearest_country(134.0, -25.0).expect("Australia interior");
        assert_eq!(au, "Australia");
        assert_eq!(au_km, 0.0);

        let (br, br_km) = nearest_country(-51.9, -10.5).expect("Brazil interior");
        assert_eq!(br, "Brazil");
        assert_eq!(br_km, 0.0);

        assert!(nearest_country(f64::NAN, 0.0).is_none());
        assert!(nearest_country(0.0, f64::INFINITY).is_none());
    }

    #[test]
    fn flat_default_camera_splits_antimeridian_without_open_or_torn_paths() {
        let cam = MapCamera {
            lon: 68.0,
            lat: 20.0,
            zoom: 1.0,
        };
        let w = 880.0;
        let h = 410.0;
        let scene =
            build_world_map_scene(MapProjection::Flat, cam, w, h, &HashMap::new(), &[], &[]);
        let max_jump = w * 0.6;
        for name in ["United States of America", "Canada", "Mexico"] {
            let country = scene
                .countries
                .iter()
                .find(|c| c.name == name)
                .unwrap_or_else(|| panic!("missing {name}"));
            assert_closed_subpaths_no_jump(&country.d, max_jump, name);
        }
    }

    #[test]
    fn globe_projection_emits_finite_closed_paths_and_horizon_arcs() {
        let cam = MapCamera {
            lon: 68.0,
            lat: 20.0,
            zoom: 1.0,
        };
        let scene = build_world_map_scene(
            MapProjection::Globe,
            cam,
            880.0,
            410.0,
            &HashMap::new(),
            &[],
            &[],
        );
        assert!(scene.countries.len() > 60);
        let mut saw_horizon_arc = false;
        for c in &scene.countries {
            assert!(!c.d.contains("NaN") && !c.d.contains("inf"));
            assert!(c.d.contains('Z'));
            if c.d.contains('A') {
                saw_horizon_arc = true;
            }
        }
        assert!(
            saw_horizon_arc,
            "expected at least one limb-clipped country to emit a circular SVG arc"
        );
    }

    #[test]
    fn geodesy_haversine_bearing_compass_and_transit() {
        let km = distance_km(101.3928, 3.0005, -0.1276, 51.5072);
        assert!(km > 10_000.0 && km < 11_000.0);
        let nm = distance_nautical_miles(101.3928, 3.0005, -0.1276, 51.5072);
        let mi = distance_miles(101.3928, 3.0005, -0.1276, 51.5072);
        assert!((nm - km / 1.852).abs() < 1e-6);
        assert!((mi - km / 1.609344).abs() < 1e-6);

        let north = initial_bearing_deg(0.0, 0.0, 0.0, 45.0);
        assert!((north - 0.0).abs() < 1e-6);
        assert_eq!(compass_direction(north), "N");

        let east = initial_bearing_deg(0.0, 0.0, 45.0, 0.0);
        assert!((east - 90.0).abs() < 1e-6);
        assert_eq!(compass_direction(east), "E");

        let sea = estimated_transit_hours(km, RouteMode::Sea);
        let air = estimated_transit_hours(km, RouteMode::Air);
        let exp = estimated_transit_hours(km, RouteMode::Express);
        assert!(sea > air && air > exp && exp > 0.0);

        assert!(great_circle_arc(f64::NAN, 0.0, 10.0, 10.0, 10).is_empty());
        assert!(great_circle_arc(0.0, 0.0, 10.0, f64::INFINITY, 10).is_empty());
        assert_eq!(estimated_transit_hours(f64::NAN, RouteMode::Air), 0.0);
        assert!(distance_km(f64::NAN, 0.0, 1.0, 1.0).is_nan());
        assert!(initial_bearing_deg(0.0, f64::INFINITY, 1.0, 1.0).is_nan());
    }

    #[test]
    fn hemisphere_backface_culling_and_zoom_clamp() {
        let cam = MapCamera {
            lon: 101.9,
            lat: 4.2,
            zoom: -5.0,
        };
        let kl = project_point(101.9, 4.2, MapProjection::Globe, cam, 800.0, 400.0);
        let antipode = project_point(-78.1, -4.2, MapProjection::Globe, cam, 800.0, 400.0);
        assert!(kl.visible);
        assert!(!antipode.visible);
    }

    #[test]
    fn flat_antimeridian_wrap_and_nan_guards() {
        let cam = MapCamera {
            lon: 170.0,
            lat: 0.0,
            zoom: 1.0,
        };
        let a = project_point(179.0, 0.0, MapProjection::Flat, cam, 720.0, 360.0);
        let b = project_point(-179.0, 0.0, MapProjection::Flat, cam, 720.0, 360.0);
        assert!(a.visible && b.visible);
        assert!((b.x - a.x - 4.0).abs() < 0.01);
        let bad = project_point(f64::NAN, 0.0, MapProjection::Globe, cam, f64::NAN, 360.0);
        assert!(!bad.visible && bad.x.is_finite() && bad.y.is_finite());
    }

    #[test]
    fn antipodal_slerp_stays_on_unit_sphere() {
        let arc = great_circle_arc(0.0, 0.0, 180.0, 0.0, 4);
        assert_eq!(arc.len(), 5);
        for &(lon, lat) in &arc {
            assert!(lon.is_finite() && lat.is_finite());
        }
        assert!(great_circle_arc(0.0, 0.0, 10.0, 10.0, 0).is_empty());
    }

    #[test]
    fn build_world_map_scene_choropleth_routes_and_callouts() {
        let mut values = HashMap::new();
        values.insert("Malaysia".to_string(), 482_000.0);
        values.insert("United States".to_string(), 1_240_000.0);

        let routes = vec![
            MapRoute::new(
                "kl-rtm",
                GeoLocation::new("Port Klang", 101.3928, 3.0005),
                GeoLocation::new("Rotterdam", 4.4777, 51.9244),
            )
            .with_mode(RouteMode::Sea)
            .with_label("KL → Rotterdam"),
        ];
        let pinned = vec![PinnedCountryCallout {
            name: "United States".into(),
            code: "US".into(),
            lon: -95.7129,
            lat: 37.0902,
            primary_metric: "$1.24M".into(),
            secondary_metric: Some("+11.7%".into()),
            color: Some("#38bdf8".into()),
        }];

        let cam = MapCamera {
            lon: 5.0,
            lat: 12.0,
            zoom: 1.0,
        };
        let scene = build_world_map_scene(
            MapProjection::Flat,
            cam,
            880.0,
            410.0,
            &values,
            &routes,
            &pinned,
        );
        assert_eq!(scene.countries.len(), 177);
        let us = scene
            .countries
            .iter()
            .find(|c| c.name == "United States of America")
            .unwrap();
        assert_eq!(us.iso2, "US");
        assert_eq!(us.continent, Continent::NorthAmerica);
        assert!((us.intensity - 1.0).abs() < 1e-6);
        let my = scene
            .countries
            .iter()
            .find(|c| c.name == "Malaysia")
            .unwrap();
        assert_eq!(my.iso2, "MY");
        assert!(my.intensity > 0.3 && my.intensity < 0.5);
        assert_eq!(scene.routes.len(), 1);
        assert!(scene.routes[0].distance_km > 9_500.0);
        assert_eq!(scene.callouts.len(), 1);
        let c = &scene.callouts[0];
        assert!(c.tx >= 8.0);
        assert!(c.tx + c.box_w <= c.px - 40.0 || c.tx >= c.px + 40.0);

        // Non-finite dimensions clamp cleanly to configured fallbacks.
        let sanitized = build_world_map_scene(
            MapProjection::Flat,
            cam,
            f64::NAN,
            f64::INFINITY,
            &HashMap::new(),
            &[],
            &[],
        );
        assert_eq!(sanitized.width, 880.0);
        assert_eq!(sanitized.height, 410.0);
    }

    #[test]
    fn markers_project_scale_and_cull_back_hemisphere_and_nan() {
        let markers = vec![
            MapMarker::new("kl", "Kuala Lumpur", 101.6869, 3.139)
                .with_value(100.0)
                .with_status(MarkerStatus::Healthy)
                .with_pulse(true),
            MapMarker::new("nyc", "New York", -74.006, 40.7128)
                .with_value(400.0)
                .with_status(MarkerStatus::Outage),
            MapMarker::new("bad-nan", "Broken", f64::NAN, 10.0).with_value(50.0),
            MapMarker::new("bad-lat", "OutOfRange", 10.0, 95.0).with_value(50.0),
            MapMarker::new("sg", "Singapore", 103.8198, 1.3521).with_value(f64::NAN),
        ];

        // Flat: all 3 valid markers visible; NYC (400) has larger radius than KL (100); SG falls back to 5.5.
        let flat_cam = MapCamera {
            lon: 5.0,
            lat: 12.0,
            zoom: 1.0,
        };
        let flat = build_world_map_scene_full(
            MapProjection::Flat,
            flat_cam,
            880.0,
            410.0,
            &HashMap::new(),
            &[],
            &markers,
            &[],
            WorldMapConfig::default(),
        );
        assert_eq!(flat.markers.len(), 3);
        let kl = flat.markers.iter().find(|m| m.id == "kl").unwrap();
        let nyc = flat.markers.iter().find(|m| m.id == "nyc").unwrap();
        let sg = flat.markers.iter().find(|m| m.id == "sg").unwrap();
        assert!(nyc.radius > kl.radius);
        assert!((nyc.radius - 14.0).abs() < 1e-6);
        assert!((sg.radius - 5.5).abs() < 1e-6);
        assert!(kl.pulse);
        assert_eq!(nyc.status, Some(MarkerStatus::Outage));

        // Globe centered on Asia: KL & SG visible, NYC culled on back hemisphere.
        let globe_cam = MapCamera {
            lon: 100.0,
            lat: 5.0,
            zoom: 1.0,
        };
        let globe = build_world_map_scene_full(
            MapProjection::Globe,
            globe_cam,
            880.0,
            410.0,
            &HashMap::new(),
            &[],
            &markers,
            &[],
            WorldMapConfig::default(),
        );
        assert!(globe.markers.iter().any(|m| m.id == "kl"));
        assert!(globe.markers.iter().any(|m| m.id == "sg"));
        assert!(!globe.markers.iter().any(|m| m.id == "nyc"));
    }

    #[test]
    fn choropleth_log_and_quantile_handle_skew_ties_zero_and_nan() {
        let mut values = HashMap::new();
        values.insert("United States".to_string(), 50_000.0);
        values.insert("Malaysia".to_string(), 200.0);
        values.insert("Germany".to_string(), 2_000.0);
        values.insert("Brazil".to_string(), 200.0); // tie with Malaysia
        values.insert("France".to_string(), 0.0); // non-positive
        values.insert("Japan".to_string(), -15.0); // negative
        values.insert("India".to_string(), f64::NAN); // NaN

        let cam = MapCamera {
            lon: 5.0,
            lat: 12.0,
            zoom: 1.0,
        };
        let linear = build_world_map_scene_with_config(
            MapProjection::Flat,
            cam,
            880.0,
            410.0,
            &values,
            &[],
            &[],
            WorldMapConfig::default().with_choropleth_scale(ChoroplethScale::Linear),
        );
        let log_sc = build_world_map_scene_with_config(
            MapProjection::Flat,
            cam,
            880.0,
            410.0,
            &values,
            &[],
            &[],
            WorldMapConfig::default().with_choropleth_scale(ChoroplethScale::Log),
        );
        let quant = build_world_map_scene_with_config(
            MapProjection::Flat,
            cam,
            880.0,
            410.0,
            &values,
            &[],
            &[],
            WorldMapConfig::default().with_choropleth_scale(ChoroplethScale::Quantile),
        );

        let get_i = |sc: &ProjectedWorldScene, name: &str| {
            sc.countries
                .iter()
                .find(|c| c.name == name)
                .unwrap()
                .intensity
        };
        // Log gives mid-tier Germany much higher visibility than Linear (2000/50000 = 0.04 -> clamped 0.12).
        assert!(get_i(&log_sc, "Germany") > get_i(&linear, "Germany") + 0.25);
        // Non-positive and NaN always yield 0.0.
        assert_eq!(get_i(&log_sc, "France"), 0.0);
        assert_eq!(get_i(&log_sc, "Japan"), 0.0);
        assert_eq!(get_i(&log_sc, "India"), 0.0);
        // Quantile assigns equal intensity to tied values (Malaysia == Brazil) and preserves order.
        assert!((get_i(&quant, "Malaysia") - get_i(&quant, "Brazil")).abs() < 1e-6);
        assert!(get_i(&quant, "Germany") > get_i(&quant, "Malaysia"));
        assert!(get_i(&quant, "United States of America") > get_i(&quant, "Germany"));
        assert_eq!(log_sc.choropleth_breaks.len(), 5);
        assert_eq!(quant.choropleth_breaks.len(), 5);

        // Uniform single-value dataset must not divide by zero.
        let mut uniform = HashMap::new();
        uniform.insert("Malaysia".to_string(), 500.0);
        uniform.insert("Germany".to_string(), 500.0);
        for mode in [
            ChoroplethScale::Linear,
            ChoroplethScale::Log,
            ChoroplethScale::Quantile,
        ] {
            let sc = build_world_map_scene_with_config(
                MapProjection::Flat,
                cam,
                880.0,
                410.0,
                &uniform,
                &[],
                &[],
                WorldMapConfig::default().with_choropleth_scale(mode),
            );
            assert!((get_i(&sc, "Malaysia") - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn fit_bounds_antimeridian_regions_and_camera_interpolation() {
        use crate::world_map::projection::{MapRegion, fit_bounds, interpolate_camera};

        // Antimeridian Pacific box: 150°E to -140°W spans 70° centered at -175° (185° wrapped).
        let pac = fit_bounds(
            150.0,
            -140.0,
            -25.0,
            25.0,
            MapProjection::Flat,
            880.0,
            410.0,
        );
        assert!((pac.lon - (-175.0)).abs() < 1e-6, "pac.lon={}", pac.lon);
        assert!(pac.lat.abs() < 1e-6);
        assert!(pac.zoom >= 0.6 && pac.zoom <= 5.0);

        // Non-finite guard returns default camera.
        let bad = fit_bounds(
            f64::NAN,
            10.0,
            0.0,
            10.0,
            MapProjection::Globe,
            880.0,
            410.0,
        );
        assert_eq!(bad, MapCamera::default());

        // All MapRegion presets produce valid finite cameras on both projections.
        for &region in MapRegion::ALL {
            for proj in [MapProjection::Flat, MapProjection::Globe] {
                let cam = region.camera(proj, 880.0, 410.0);
                assert!(cam.lon.is_finite() && cam.lat.is_finite() && cam.zoom.is_finite());
                assert!(cam.zoom >= 0.6 && cam.zoom <= 5.0);
            }
        }

        // Shortest-arc longitude interpolation across ±180°.
        let a = MapCamera {
            lon: 170.0,
            lat: 10.0,
            zoom: 1.0,
        };
        let b = MapCamera {
            lon: -170.0,
            lat: 20.0,
            zoom: 2.0,
        };
        let mid = interpolate_camera(a, b, 0.5);
        assert!(
            mid.lon.abs() > 170.0,
            "expected antimeridian path, got {}",
            mid.lon
        );
        assert_eq!(interpolate_camera(a, b, 1.0), b);
    }

    #[test]
    fn progressive_country_labels_gate_by_zoom_and_avoid_overlap() {
        let cam_low = MapCamera {
            lon: 100.0,
            lat: 15.0,
            zoom: 1.0,
        };
        let cam_high = MapCamera {
            lon: 100.0,
            lat: 15.0,
            zoom: 3.0,
        };
        let cfg = WorldMapConfig::default().with_country_labels(true);

        let low_scene = build_world_map_scene_with_config(
            MapProjection::Flat,
            cam_low,
            880.0,
            410.0,
            &HashMap::new(),
            &[],
            &[],
            cfg,
        );
        let high_scene = build_world_map_scene_with_config(
            MapProjection::Flat,
            cam_high,
            880.0,
            410.0,
            &HashMap::new(),
            &[],
            &[],
            cfg,
        );

        assert!(!low_scene.country_labels.is_empty());
        assert!(low_scene.country_labels.iter().all(|l| l.tier == 1));
        assert!(high_scene.country_labels.iter().any(|l| l.tier >= 2));

        // Verify zero label overlap in high_scene.
        for (i, a) in high_scene.country_labels.iter().enumerate() {
            let aw = (a.display_name.chars().count() as f64 * 5.6 + 8.0) * 0.5;
            for b in &high_scene.country_labels[i + 1..] {
                let bw = (b.display_name.chars().count() as f64 * 5.6 + 8.0) * 0.5;
                let overlap_x = (a.x - b.x).abs() < aw + bw - 0.1;
                let overlap_y = (a.y - b.y).abs() < 13.9;
                assert!(
                    !(overlap_x && overlap_y),
                    "labels overlapped: {} and {}",
                    a.name,
                    b.name
                );
            }
        }
    }

    #[test]
    fn weighted_and_animated_routes_clamp_stroke_width() {
        let routes = vec![
            MapRoute::new(
                "heavy",
                GeoLocation::new("Singapore", 103.8198, 1.3521),
                GeoLocation::new("Rotterdam", 4.4777, 51.9244),
            )
            .with_weight(10_000.0)
            .with_animated(true),
            MapRoute::new(
                "light",
                GeoLocation::new("Tokyo", 139.6917, 35.6895),
                GeoLocation::new("Los Angeles", -118.2437, 33.7405),
            )
            .with_weight(100.0),
            MapRoute::new(
                "unweighted",
                GeoLocation::new("London", -0.1276, 51.5072),
                GeoLocation::new("New York", -74.006, 40.7128),
            )
            .with_weight(f64::NAN),
        ];
        let scene = build_world_map_scene(
            MapProjection::Flat,
            MapCamera {
                lon: 5.0,
                lat: 12.0,
                zoom: 1.0,
            },
            880.0,
            410.0,
            &HashMap::new(),
            &routes,
            &[],
        );
        assert_eq!(scene.routes.len(), 3);
        let heavy = scene.routes.iter().find(|r| r.id == "heavy").unwrap();
        let light = scene.routes.iter().find(|r| r.id == "light").unwrap();
        let unwt = scene.routes.iter().find(|r| r.id == "unweighted").unwrap();
        assert!(heavy.animated);
        assert!((heavy.stroke_width - 5.0).abs() < 1e-6);
        assert!(light.stroke_width >= 1.2 && light.stroke_width < heavy.stroke_width);
        assert!((unwt.stroke_width - 1.8).abs() < 1e-6);
    }
}
